//! The screens as the compositor lists them, for a sandbox that has no X server to ask.

use knightsight_desk::geometry::Rect;
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};

#[derive(Default)]
struct Outputs {
    screens: Vec<(wl_output::WlOutput, Rect)>,
    manager: Option<ZxdgOutputManagerV1>,
}

/// The screens in the compositor's order, in logical units where it tells them, which is where
/// the ScreenCast portal places a screen too. Empty without a Wayland compositor.
pub fn screens() -> Vec<Rect> {
    let Ok(conn) = Connection::connect_to_env() else { return Vec::new() };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut outputs = Outputs::default();
    if queue.roundtrip(&mut outputs).is_err() {
        return Vec::new();
    }
    if let Some(manager) = outputs.manager.clone() {
        for (index, (output, _)) in outputs.screens.iter().enumerate() {
            manager.get_xdg_output(output, &qh, index);
        }
    }
    if queue.roundtrip(&mut outputs).is_err() {
        return Vec::new();
    }
    outputs.screens.into_iter().map(|(_, rect)| rect).collect()
}

impl Dispatch<wl_registry::WlRegistry, ()> for Outputs {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        let wl_registry::Event::Global { name, interface, version } = event else { return };
        match interface.as_str() {
            "wl_output" => {
                let output = registry.bind(name, version.min(2), qh, state.screens.len());
                state.screens.push((output, Rect::default()));
            }
            "zxdg_output_manager_v1" => state.manager = Some(registry.bind(name, version.min(2), qh, ())),
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, usize> for Outputs {
    fn event(state: &mut Self, _: &wl_output::WlOutput, event: wl_output::Event, index: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some((_, rect)) = state.screens.get_mut(*index) else { return };
        match event {
            wl_output::Event::Geometry { x, y, .. } => (rect.x, rect.y) = (x, y),
            wl_output::Event::Mode { flags: WEnum::Value(flags), width, height, .. } if flags.contains(wl_output::Mode::Current) => (rect.width, rect.height) = (width, height),
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for Outputs {
    fn event(_: &mut Self, _: &ZxdgOutputManagerV1, _: <ZxdgOutputManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZxdgOutputV1, usize> for Outputs {
    fn event(state: &mut Self, _: &ZxdgOutputV1, event: zxdg_output_v1::Event, index: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some((_, rect)) = state.screens.get_mut(*index) else { return };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => (rect.x, rect.y) = (x, y),
            zxdg_output_v1::Event::LogicalSize { width, height } => (rect.width, rect.height) = (width, height),
            _ => {}
        }
    }
}
