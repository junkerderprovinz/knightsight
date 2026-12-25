//! Reads the controls of a window through UI Automation. The walk runs on a thread of its own,
//! so a program that answers slowly holds up a look for the budget at most.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData};
use windows::Win32::System::Variant::{VARIANT, VT_ARRAY, VT_I4, VariantClear};
use windows::Win32::UI::Accessibility::*;
use windows::core::HRESULT;

use super::window;
use crate::geometry::{Found, Rect};
use crate::marking::Part;

const LONGEST_NAME: usize = 80;
const MOST_PARTS: usize = 4000;
const BUDGET: Duration = Duration::from_millis(1500);
const ELEMENT_NOT_AVAILABLE: HRESULT = HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32);

/// The closed set of roles a look reports. A provider may report a control type of its own
/// that has no role here.
#[allow(non_upper_case_globals)]
pub(crate) fn role(control_type: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    Some(match control_type {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => "button",
        UIA_HyperlinkControlTypeId => "link",
        UIA_EditControlTypeId => "edit",
        UIA_CheckBoxControlTypeId => "checkbox",
        UIA_RadioButtonControlTypeId => "radio",
        UIA_ComboBoxControlTypeId => "combobox",
        UIA_MenuItemControlTypeId => "menuitem",
        UIA_TabItemControlTypeId => "tab",
        UIA_ListItemControlTypeId | UIA_DataItemControlTypeId => "listitem",
        UIA_TreeItemControlTypeId => "treeitem",
        UIA_SliderControlTypeId => "slider",
        UIA_TextControlTypeId => "text",
        _ => return None,
    })
}

/// `None` for what a look leaves out. Only the name is read, never the value, and a password
/// field gives away nothing but its role.
pub(crate) fn pick(control_type: UIA_CONTROLTYPE_ID, name: &str, bounds: Rect, offscreen: bool, enabled: bool, password: bool) -> Option<Found> {
    let role = role(control_type)?;
    if offscreen || bounds.is_empty() {
        return None;
    }
    let name = clean(name, password);
    if name.is_empty() && (!enabled || role == "text") {
        return None;
    }
    Some(Found { role: role.to_owned(), name, bounds })
}

/// The control type in English words, such as "menu item", whatever language Windows speaks.
pub(crate) fn type_name(control_type: UIA_CONTROLTYPE_ID) -> String {
    let index = usize::try_from(control_type.0 - UIA_ButtonControlTypeId.0).ok();
    let Some(name) = index.and_then(|i| TYPE_NAMES.get(i)) else {
        return "element".to_owned();
    };
    let mut words = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    words
}

/// The control types by their ids, which run on from the button's without a gap.
const TYPE_NAMES: [&str; 41] = [
    "Button", "Calendar", "CheckBox", "ComboBox", "Edit", "Hyperlink", "Image", "ListItem", "List", "Menu", "MenuBar", "MenuItem", "ProgressBar", "RadioButton",
    "ScrollBar", "Slider", "Spinner", "StatusBar", "Tab", "TabItem", "Text", "ToolBar", "ToolTip", "Tree", "TreeItem", "Custom", "Group", "Thumb", "DataGrid",
    "DataItem", "Document", "SplitButton", "Window", "Pane", "Header", "HeaderItem", "Table", "TitleBar", "Separator", "SemanticZoom", "AppBar",
];

/// Chromium leaves the cards and sections of a page out of the control view, though they are
/// what a person points at. Text outside it is the words on a link or button.
pub(crate) fn markable(control: bool, control_type: UIA_CONTROLTYPE_ID) -> bool {
    control || control_type != UIA_TextControlTypeId
}

fn clean(name: &str, password: bool) -> String {
    if password {
        return String::new();
    }
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect()
}

struct Walk<T> {
    found: Vec<T>,
    broke: bool,
}

type Walker<T> = fn(&IUIAutomation, &[HWND], &Mutex<Walk<T>>, Instant) -> windows::core::Result<()>;

/// The controls of the windows in screen pixels, `None` when the walk broke. Whatever goes
/// wrong inside another program's accessibility support costs the controls alone, never the
/// look.
pub(crate) fn read(windows: Vec<HWND>) -> Option<Vec<Found>> {
    budgeted(windows, walk_controls)
}

/// Every element of the windows for the pinboard, containers included, `None` when the walk
/// broke. Each window is a layer, counted in the order given.
pub(crate) fn parts(windows: Vec<HWND>) -> Option<Vec<Part>> {
    budgeted(windows, gather_parts)
}

// Hands back what the walk found within the budget, also when it is still going.
fn budgeted<T: Clone + Send + 'static>(windows: Vec<HWND>, walker: Walker<T>) -> Option<Vec<T>> {
    let windows: Vec<isize> = windows.into_iter().map(|h| h.0 as isize).collect();
    let walk = Arc::new(Mutex::new(Walk { found: Vec::new(), broke: false }));
    let (done, finished) = mpsc::channel();
    let shared = Arc::clone(&walk);
    thread::spawn(move || {
        let clock = Instant::now();
        let windows: Vec<HWND> = windows.into_iter().map(|h| HWND(h as _)).collect();
        if within_com(|automation| walker(automation, &windows, &shared, clock)).is_err() {
            shared.lock().unwrap_or_else(PoisonError::into_inner).broke = true;
        }
        let _ = done.send(());
    });
    let _ = finished.recv_timeout(BUDGET + Duration::from_millis(200));
    let walk = walk.lock().unwrap_or_else(PoisonError::into_inner);
    (!walk.broke).then(|| walk.found.clone())
}

fn within_com(work: impl FnOnce(&IUIAutomation) -> windows::core::Result<()>) -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let result = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.and_then(|automation| work(&automation));
    unsafe { CoUninitialize() };
    result
}

fn cache_of(automation: &IUIAutomation, properties: &[UIA_PROPERTY_ID]) -> windows::core::Result<IUIAutomationCacheRequest> {
    let cache = unsafe { automation.CreateCacheRequest()? };
    for &property in properties {
        unsafe { cache.AddProperty(property)? };
    }
    Ok(cache)
}

// Breadth first, so a walk cut short by the budget has covered the whole window at the outer
// levels rather than one corner of it in depth.
fn walk_controls(automation: &IUIAutomation, windows: &[HWND], walk: &Mutex<Walk<Found>>, clock: Instant) -> windows::core::Result<()> {
    let cache = cache_of(
        automation,
        &[
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsPasswordPropertyId,
            UIA_RuntimeIdPropertyId,
        ],
    )?;
    let tree = unsafe { automation.ControlViewWalker()? };
    let mut pending = VecDeque::new();
    let mut met = HashSet::new();
    for &window in windows {
        for top in std::iter::once(window).chain(window::pages(window)) {
            match unsafe { automation.ElementFromHandleBuildCache(top, &cache) } {
                Ok(element) if first_meeting(&mut met, &element) => pending.push_back(element),
                Ok(_) => {}
                Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => {}
                Err(e) => return Err(e),
            }
        }
    }
    while let Some(next) = pending.pop_front() {
        if clock.elapsed() >= BUDGET {
            break;
        }
        let mut child = match child_or_none(unsafe { tree.GetFirstChildElementBuildCache(&next, &cache) }) {
            Ok(child) => child,
            Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => continue,
            Err(e) => return Err(e),
        };
        while let Some(element) = child {
            if clock.elapsed() >= BUDGET {
                break;
            }
            if first_meeting(&mut met, &element) {
                if let Some(found) = cached(&element)? {
                    walk.lock().unwrap_or_else(PoisonError::into_inner).found.push(found);
                }
                pending.push_back(element.clone());
            }
            child = match child_or_none(unsafe { tree.GetNextSiblingElementBuildCache(&element, &cache) }) {
                Ok(sibling) => sibling,
                Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => None,
                Err(e) => return Err(e),
            };
        }
    }
    Ok(())
}

// Like the walk for a look, in the raw view and with the containers, each element remembering
// the one it hangs from: its own parent, or the nearest one above that was kept.
fn gather_parts(automation: &IUIAutomation, windows: &[HWND], walk: &Mutex<Walk<Part>>, clock: Instant) -> windows::core::Result<()> {
    let cache = cache_of(
        automation,
        &[
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_LocalizedControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
            UIA_IsControlElementPropertyId,
            UIA_RuntimeIdPropertyId,
        ],
    )?;
    let tree = unsafe { automation.RawViewWalker()? };
    let mut pending = VecDeque::new();
    let mut met = HashSet::new();
    for (layer, &window) in windows.iter().enumerate() {
        let top = match unsafe { automation.ElementFromHandleBuildCache(window, &cache) } {
            Ok(top) => top,
            Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => continue,
            Err(e) => return Err(e),
        };
        first_meeting(&mut met, &top);
        let own = add_part(walk, &top, None, layer)?;
        pending.push_back((top, own, layer));
        for page in window::pages(window) {
            match unsafe { automation.ElementFromHandleBuildCache(page, &cache) } {
                Ok(element) if first_meeting(&mut met, &element) => pending.push_back((element, own, layer)),
                Ok(_) => {}
                Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => {}
                Err(e) => return Err(e),
            }
        }
    }
    let room = || clock.elapsed() < BUDGET && walk.lock().unwrap_or_else(PoisonError::into_inner).found.len() < MOST_PARTS;
    while let Some((next, parent, layer)) = pending.pop_front() {
        if !room() {
            break;
        }
        let mut child = match child_or_none(unsafe { tree.GetFirstChildElementBuildCache(&next, &cache) }) {
            Ok(child) => child,
            Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => continue,
            Err(e) => return Err(e),
        };
        while let Some(element) = child {
            if !room() {
                break;
            }
            if first_meeting(&mut met, &element) {
                let own = add_part(walk, &element, parent, layer)?;
                pending.push_back((element.clone(), own.or(parent), layer));
            }
            child = match child_or_none(unsafe { tree.GetNextSiblingElementBuildCache(&element, &cache) }) {
                Ok(sibling) => sibling,
                Err(e) if e.code() == ELEMENT_NOT_AVAILABLE => None,
                Err(e) => return Err(e),
            };
        }
    }
    Ok(())
}

// The index the element got in the list, `None` when it was left out.
fn add_part(walk: &Mutex<Walk<Part>>, element: &IUIAutomationElement, parent: Option<usize>, layer: usize) -> windows::core::Result<Option<usize>> {
    let part = unsafe {
        let r = element.CachedBoundingRectangle()?;
        let bounds = Rect::from_edges(r.left, r.top, r.right, r.bottom);
        let control_type = element.CachedControlType()?;
        if bounds.is_empty() || element.CachedIsOffscreen()?.as_bool() || !markable(element.CachedIsControlElement()?.as_bool(), control_type) {
            return Ok(None);
        }
        Part {
            kind: type_name(control_type),
            local: element.CachedLocalizedControlType()?.to_string(),
            name: clean(&element.CachedName()?.to_string(), element.CachedIsPassword()?.as_bool()),
            bounds,
            parent,
            layer,
        }
    };
    let mut walk = walk.lock().unwrap_or_else(PoisonError::into_inner);
    walk.found.push(part);
    Ok(Some(walk.found.len() - 1))
}

// A walker hands back no element at all for the end of a level.
fn child_or_none(result: windows::core::Result<IUIAutomationElement>) -> windows::core::Result<Option<IUIAutomationElement>> {
    match result {
        Ok(element) => Ok(Some(element)),
        Err(e) if e.code().is_ok() => Ok(None),
        Err(e) => Err(e),
    }
}

fn cached(element: &IUIAutomationElement) -> windows::core::Result<Option<Found>> {
    unsafe {
        let r = element.CachedBoundingRectangle()?;
        Ok(pick(
            element.CachedControlType()?,
            &element.CachedName()?.to_string(),
            Rect::from_edges(r.left, r.top, r.right, r.bottom),
            element.CachedIsOffscreen()?.as_bool(),
            element.CachedIsEnabled()?.as_bool(),
            element.CachedIsPassword()?.as_bool(),
        ))
    }
}

// True the first time an element turns up. A Chromium page is reached from its window and from
// its own window as well, and the second time it is passed over with everything below it.
fn first_meeting(met: &mut HashSet<Vec<i32>>, element: &IUIAutomationElement) -> bool {
    match runtime_id(element) {
        Some(id) => met.insert(id),
        None => true,
    }
}

fn runtime_id(element: &IUIAutomationElement) -> Option<Vec<i32>> {
    let mut value: VARIANT = unsafe { element.GetCachedPropertyValue(UIA_RuntimeIdPropertyId).ok()? };
    let id = unsafe {
        let inner = &value.Anonymous.Anonymous;
        if inner.vt == VT_ARRAY | VT_I4 { ints(inner.Anonymous.parray) } else { None }
    };
    unsafe {
        let _ = VariantClear(&mut value);
    }
    id
}

unsafe fn ints(array: *const SAFEARRAY) -> Option<Vec<i32>> {
    unsafe {
        let count = usize::try_from(SafeArrayGetUBound(array, 1).ok()? - SafeArrayGetLBound(array, 1).ok()? + 1).ok()?;
        let mut data = std::ptr::null_mut();
        SafeArrayAccessData(array, &mut data).ok()?;
        let ints = std::slice::from_raw_parts(data as *const i32, count).to_vec();
        let _ = SafeArrayUnaccessData(array);
        Some(ints)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(found: Option<Found>) -> Option<String> {
        found.map(|f| f.name)
    }

    #[test]
    fn control_types_map_onto_the_closed_set_of_roles() {
        let roles = [
            (UIA_ButtonControlTypeId, "button"),
            (UIA_SplitButtonControlTypeId, "button"),
            (UIA_HyperlinkControlTypeId, "link"),
            (UIA_EditControlTypeId, "edit"),
            (UIA_CheckBoxControlTypeId, "checkbox"),
            (UIA_RadioButtonControlTypeId, "radio"),
            (UIA_ComboBoxControlTypeId, "combobox"),
            (UIA_MenuItemControlTypeId, "menuitem"),
            (UIA_TabItemControlTypeId, "tab"),
            (UIA_ListItemControlTypeId, "listitem"),
            (UIA_DataItemControlTypeId, "listitem"),
            (UIA_TreeItemControlTypeId, "treeitem"),
            (UIA_SliderControlTypeId, "slider"),
            (UIA_TextControlTypeId, "text"),
        ];
        for (control_type, expected) in roles {
            assert_eq!(role(control_type), Some(expected));
        }
    }

    #[test]
    fn containers_and_pictures_have_no_role() {
        for control_type in [UIA_PaneControlTypeId, UIA_GroupControlTypeId, UIA_DocumentControlTypeId, UIA_WindowControlTypeId, UIA_ImageControlTypeId, UIA_CONTROLTYPE_ID(0)] {
            assert_eq!(role(control_type), None);
        }
    }

    #[test]
    fn hidden_empty_and_disabled_nameless_controls_are_left_out() {
        let bounds = Rect::new(10, 10, 50, 20);
        assert_eq!(pick(UIA_ButtonControlTypeId, "Save", bounds, true, true, false), None, "offscreen");
        assert_eq!(pick(UIA_ButtonControlTypeId, "Save", Rect::new(10, 10, 0, 20), false, true, false), None, "zero width");
        assert_eq!(pick(UIA_ButtonControlTypeId, "", bounds, false, false, false), None, "disabled without a name");
        assert_eq!(pick(UIA_TextControlTypeId, " ", bounds, false, true, false), None, "text without a name");
        assert_eq!(pick(UIA_PaneControlTypeId, "Main", bounds, false, true, false), None, "a pane");
        assert_eq!(named(pick(UIA_ButtonControlTypeId, "Save", bounds, false, false, false)), Some("Save".into()));
        assert_eq!(named(pick(UIA_ButtonControlTypeId, "", bounds, false, true, false)), Some("".into()));
    }

    #[test]
    fn names_are_trimmed_to_one_short_line() {
        let bounds = Rect::new(0, 0, 5, 5);
        assert_eq!(named(pick(UIA_ButtonControlTypeId, "  Save as\r\n  file ", bounds, false, true, false)), Some("Save as file".into()));
        assert_eq!(pick(UIA_TextControlTypeId, &"x".repeat(200), bounds, false, true, false).unwrap().name.len(), 80);
    }

    #[test]
    fn a_password_field_shows_only_its_role() {
        let field = pick(UIA_EditControlTypeId, "hunter2", Rect::new(0, 0, 100, 20), false, true, true).unwrap();
        assert_eq!((field.role.as_str(), field.name.as_str()), ("edit", ""));
    }

    #[test]
    fn control_types_read_as_words() {
        assert_eq!(type_name(UIA_MenuItemControlTypeId), "menu item");
        assert_eq!(type_name(UIA_ButtonControlTypeId), "button");
        assert_eq!(type_name(UIA_SplitButtonControlTypeId), "split button");
        assert_eq!(type_name(UIA_AppBarControlTypeId), "app bar");
        assert_eq!(type_name(UIA_CONTROLTYPE_ID(0)), "element");
    }

    #[test]
    fn cards_left_out_of_the_control_view_can_be_marked() {
        assert!(markable(false, UIA_GroupControlTypeId));
        assert!(markable(true, UIA_ButtonControlTypeId));
        assert!(markable(true, UIA_TextControlTypeId));
    }

    #[test]
    fn a_label_inside_a_control_is_left_to_the_control() {
        assert!(!markable(false, UIA_TextControlTypeId));
    }

    #[test]
    fn a_control_keeps_its_screen_box() {
        let found = pick(UIA_ButtonControlTypeId, "OK", Rect::new(-300, 40, 60, 20), false, true, false).unwrap();
        assert_eq!(found.bounds, Rect::new(-300, 40, 60, 20));
    }
}
