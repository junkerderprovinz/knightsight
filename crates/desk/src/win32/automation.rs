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

const LONGEST_NAME: usize = 80;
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

fn clean(name: &str, password: bool) -> String {
    if password {
        return String::new();
    }
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect()
}

#[derive(Default)]
struct Walk {
    found: Vec<Found>,
    broke: bool,
}

/// The controls of the windows in screen pixels, `None` when the walk broke. Whatever goes
/// wrong inside another program's accessibility support costs the controls alone, never the
/// look.
pub(crate) fn read(windows: Vec<HWND>) -> Option<Vec<Found>> {
    let windows: Vec<isize> = windows.into_iter().map(|h| h.0 as isize).collect();
    let walk = Arc::new(Mutex::new(Walk::default()));
    let (done, finished) = mpsc::channel();
    let shared = Arc::clone(&walk);
    thread::spawn(move || {
        let clock = Instant::now();
        let windows: Vec<HWND> = windows.into_iter().map(|h| HWND(h as _)).collect();
        if within_com(|| walk_controls(&windows, &shared, clock)).is_err() {
            shared.lock().unwrap_or_else(PoisonError::into_inner).broke = true;
        }
        let _ = done.send(());
    });
    let _ = finished.recv_timeout(BUDGET + Duration::from_millis(200));
    let walk = walk.lock().unwrap_or_else(PoisonError::into_inner);
    (!walk.broke).then(|| walk.found.clone())
}

fn within_com<T>(work: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let result = work();
    unsafe { CoUninitialize() };
    result
}

// Breadth first, so a walk cut short by the budget has covered the whole window at the outer
// levels rather than one corner of it in depth.
fn walk_controls(windows: &[HWND], walk: &Mutex<Walk>, clock: Instant) -> windows::core::Result<()> {
    let automation: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
    let cache = unsafe { automation.CreateCacheRequest()? };
    for property in [
        UIA_NamePropertyId,
        UIA_ControlTypePropertyId,
        UIA_BoundingRectanglePropertyId,
        UIA_IsOffscreenPropertyId,
        UIA_IsEnabledPropertyId,
        UIA_IsPasswordPropertyId,
        UIA_RuntimeIdPropertyId,
    ] {
        unsafe { cache.AddProperty(property)? };
    }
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
    fn a_control_keeps_its_screen_box() {
        let found = pick(UIA_ButtonControlTypeId, "OK", Rect::new(-300, 40, 60, 20), false, true, false).unwrap();
        assert_eq!(found.bounds, Rect::new(-300, 40, 60, 20));
    }
}
