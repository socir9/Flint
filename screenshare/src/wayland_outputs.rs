//! Named outputs for direct Wayland capture and fallback discovery.
//! List only named outputs usable by the direct screen recorder, never XWayland.
use super::{Rect, Source};
use std::collections::BTreeMap;
use wayland_client::{
    protocol::{wl_output, wl_registry},
    Connection, Dispatch, QueueHandle, WEnum,
};

#[path = "wayland_dma.rs"]
mod dma;
#[path = "wayland_paced.rs"]
pub(crate) mod paced;

#[derive(Default)]
struct Output {
    proxy: Option<wl_output::WlOutput>,
    normal: bool,
    name: String,
    x: i32,
    y: i32,
    rotated: bool,
    mode: Option<(u32, u32)>,
}

impl Output {
    fn source(self) -> Option<Source> {
        let (mut width, mut height) = self.mode?;
        if self.name.is_empty() || width == 0 || height == 0 {
            return None;
        }
        if self.rotated {
            std::mem::swap(&mut width, &mut height);
        }
        Some(Source {
            id: format!("monitor:{}", self.name),
            name: format!("{} ({width} × {height})", self.name),
            rect: Rect {
                x: self.x,
                y: self.y,
                width,
                height,
            },
        })
    }
}

#[derive(Default)]
struct Displays {
    screencopy: Option<u32>,
    shm: Option<u32>,
    capture_version: u32,
    dma: dma::Import,
    frame: paced::Frame,
    outputs: BTreeMap<u32, Output>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Displays {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use wl_registry::Event::*;
        match event {
            Global {
                name,
                interface,
                version,
            } if interface == "wl_output" && version >= 4 => {
                let proxy = registry.bind::<wl_output::WlOutput, _, _>(name, 4, qh, name);
                state.outputs.insert(
                    name,
                    Output {
                        proxy: Some(proxy),
                        ..Default::default()
                    },
                );
            }
            Global {
                name, interface, ..
            } if interface == "wl_shm" => state.shm = Some(name),
            Global {
                name,
                interface,
                version,
            } if interface == "zwp_linux_dmabuf_v1" && version >= 3 => {
                state.dma.global = Some(name)
            }
            Global {
                name,
                interface,
                version,
            } if interface == "zwlr_screencopy_manager_v1" => {
                state.capture_version = version.min(3);
                state.screencopy = Some(name);
            }
            GlobalRemove { name } => {
                state.outputs.remove(&name);
                if state.dma.global == Some(name) {
                    state.dma.global = None;
                }
                if state.shm == Some(name) {
                    state.shm = None;
                }
                if state.screencopy == Some(name) {
                    state.screencopy = None;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for Displays {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = state.outputs.get_mut(id) else {
            return;
        };
        use wl_output::{Event::*, Transform::*};
        match event {
            Name { name } => output.name = name,
            Geometry {
                x, y, transform, ..
            } => {
                output.x = x;
                output.y = y;
                output.normal = matches!(transform, WEnum::Value(Normal));
                output.rotated =
                    matches!(transform, WEnum::Value(_90 | _270 | Flipped90 | Flipped270));
            }
            Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                ..
            } if flags.contains(wl_output::Mode::Current) => {
                output.mode = width.try_into().ok().zip(height.try_into().ok());
            }
            _ => {}
        }
    }
}

fn connect() -> Option<(
    wayland_client::EventQueue<Displays>,
    Displays,
    wl_registry::WlRegistry,
)> {
    let connection = Connection::connect_to_env().ok()?;
    let mut queue = connection.new_event_queue::<Displays>();
    let mut displays = Displays::default();
    let registry = connection.display().get_registry(&queue.handle(), ());
    // One round trip for globals, then one for the newly bound outputs.
    queue.roundtrip(&mut displays).ok()?;
    displays.screencopy?;
    queue.roundtrip(&mut displays).ok()?;
    displays.screencopy?;
    Some((queue, displays, registry))
}

pub(super) fn discover() -> Vec<Source> {
    let Some((_, displays, _)) = connect() else {
        return vec![];
    };
    displays
        .outputs
        .into_values()
        .filter_map(Output::source)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_named_outputs_are_selectable_and_rotation_swaps_pixel_axes() {
        let mut output = Output::default();
        output.mode = Some((1920, 1080));
        assert!(output.source().is_none());
        let output = Output {
            name: "DP-4".into(),
            ..Default::default()
        };
        assert!(output.source().is_none());
        let output = Output {
            name: "DP-4".into(),
            mode: Some((2560, 1440)),
            rotated: true,
            x: -1440,
            y: 0,
            ..Default::default()
        };
        let source = output.source().unwrap();
        assert_eq!(source.id, "monitor:DP-4");
        assert_eq!(
            source.rect,
            Rect {
                x: -1440,
                y: 0,
                width: 1440,
                height: 2560
            }
        );
    }
}
