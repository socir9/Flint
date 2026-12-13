use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle,
};
use std::rc::Rc;

slint::slint! {
    import { MediaSlider } from "../ui/media.slint";
    export component SliderHarness inherits Window {
        in-out property <float> volume: 20;
        in-out property <float> position: 20;
        out property <float> requested-position;
        out property <float> slider-position: seek.value;
        in-out property <int> volume-events;
        in-out property <int> seek-events;
        MediaSlider { x: 20px; y: 20px; width: 300px; live-update: true;
            value <=> root.volume; edited(value) => { root.volume-events += 1; }
        }
        seek := MediaSlider { x: 20px; y: 80px; width: 300px;
            value: root.position;
            edited(value) => { root.requested-position = value; root.seek-events += 1; }
        }
    }
}

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

#[test]
fn volume_changes_before_release_while_seeking_commits_once(
) -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = SliderHarness::new()?;
    window.set_size(slint::LogicalSize::new(340.0, 140.0));
    app.show()?;
    let point = |fraction: f32, y| slint::LogicalPosition::new(27.0 + 286.0 * fraction, y);
    let press = |position| {
        app.window().dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        })
    };
    let move_to = |position| {
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position })
    };
    let release = |position| {
        app.window().dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        })
    };

    press(point(0.25, 34.0));
    assert!((app.get_volume() - 25.0).abs() < 0.01);
    move_to(point(0.75, 34.0));
    assert!(
        (app.get_volume() - 75.0).abs() < 0.01,
        "drag must publish before release"
    );
    assert_eq!(app.get_volume_events(), 2);
    move_to(point(0.75, 34.0));
    assert_eq!(
        app.get_volume_events(),
        2,
        "stationary values must not republish"
    );
    move_to(point(1.1, 34.0));
    assert_eq!(app.get_volume(), 100.0, "drag clamps at maximum");
    release(point(1.1, 34.0));
    assert_eq!(
        app.get_volume_events(),
        3,
        "release must not duplicate the edit"
    );

    press(point(0.25, 94.0));
    move_to(point(0.75, 94.0));
    assert_eq!(app.get_position(), 20.0);
    assert_eq!(
        app.get_seek_events(),
        0,
        "seeking must not restart playback on every move"
    );
    release(point(0.75, 94.0));
    assert!((app.get_requested_position() - 75.0).abs() < 0.01);
    assert_eq!(app.get_slider_position(), 20.0);
    // Playback owns position and can report a different decoded timestamp.
    app.set_position(74.0);
    assert_eq!(app.get_slider_position(), 74.0);
    assert_eq!(app.get_seek_events(), 1);
    Ok(())
}
