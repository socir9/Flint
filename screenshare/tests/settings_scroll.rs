use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
    },
    ComponentHandle,
};
use std::{cell::Cell, rc::Rc, time::Duration};
slint::include_modules!();
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

struct FrameClock {
    window: Rc<MinimalSoftwareWindow>,
    elapsed: Rc<Cell<Duration>>,
}
impl Platform for FrameClock {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.elapsed.get()
    }
}

#[test]
fn stream_errors_expire_after_five_seconds_without_refreshing_from_snapshots() -> Result<(), Box<dyn std::error::Error>> {
    let elapsed = Rc::new(Cell::new(Duration::from_secs(1)));
    slint::platform::set_platform(Box::new(FrameClock {
        window: MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer),
        elapsed: elapsed.clone(),
    }))?;
    let app = AppWindow::new()?;
    let tick = |millis| {
        elapsed.set(Duration::from_millis(millis));
        for _ in 0..3 {
            slint::platform::update_timers_and_animations();
        }
    };
    tick(1000);
    app.set_call_screen_error("first".into());
    tick(1000);
    assert_eq!(app.get_visible_screen_error().as_str(), "first");
    tick(5000);
    app.set_call_screen_error("second".into());
    tick(5000);
    tick(6001);
    assert_eq!(app.get_visible_screen_error().as_str(), "second");
    app.set_call_screen_error("second".into());
    tick(9999);
    assert_eq!(app.get_visible_screen_error().as_str(), "second");
    tick(10001);
    assert!(app.get_visible_screen_error().is_empty());
    app.set_call_screen_error("second".into());
    tick(10100);
    assert!(app.get_visible_screen_error().is_empty());
    app.set_call_screen_error("".into());
    tick(10200);
    app.set_call_screen_error("second".into());
    tick(10300);
    assert_eq!(app.get_visible_screen_error().as_str(), "second");
    Ok(())
}

#[test]
fn wheel_animation_advances_on_a_144_hz_clock() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let elapsed = Rc::new(Cell::new(Duration::from_secs(1)));
    slint::platform::set_platform(Box::new(FrameClock {
        window: window.clone(),
        elapsed: elapsed.clone(),
    }))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(2);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let draw = || {
        slint::platform::update_timers_and_animations();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
        window.window().request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 1000);
        });
        slint::platform::update_timers_and_animations();
        app.get_settings_visual_scroll_position()
    };
    draw();
    elapsed.set(Duration::from_millis(1020));
    draw();
    let start = Duration::from_millis(1250);
    elapsed.set(start);
    let initial = draw();
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(950.0, 400.0),
        delta_x: 0.0,
        delta_y: -10.0,
    });
    assert_eq!(app.get_settings_scroll_position(), -100.0);
    let mut previous = draw();
    let mut changes = 0;
    for frame in 1..=13 {
        elapsed.set(start + Duration::from_secs_f64(frame as f64 / 144.0));
        let next = draw();
        changes += usize::from(next != previous);
        previous = next;
    }
    assert!(changes >= 8, "expected intermediate frames, saw {changes}");
    assert_ne!(previous, initial);
    assert!((previous + 100.0).abs() < 0.1, "scroll settled at {previous}");
    elapsed.set(start + Duration::from_millis(150));
    assert_eq!(draw(), previous, "scroll position should stay settled");

    let theme = app.global::<Theme>();
    let dark = theme.get_background();
    theme.set_light(true);
    draw();
    elapsed.set(start + Duration::from_millis(220));
    draw();
    let halfway = theme.get_background();
    assert_ne!(halfway, dark, "the palette must interpolate");
    assert_ne!(halfway, theme.get_target_background(), "the palette must not jump to its target");
    theme.set_light(false);
    draw();
    elapsed.set(start + Duration::from_millis(420));
    draw();
    assert_eq!(theme.get_background(), dark, "reversing a theme change must settle at the latest palette");
    Ok(())
}

#[test]
fn settings_wheel_speed_is_consistent_through_capture() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_page(2);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    app.set_settings_scroll_position(-200.0);
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(950.0, 400.0),
        delta_x: 0.0,
        delta_y: -120.0,
    });
    assert_eq!(app.get_settings_scroll_position(), -320.0, "wheel notch must stay bounded");
    let mut wheel_step = None;
    for (name, offset, x, y) in [
        ("Appearance blank", 0.0, 950.0, 400.0),
        ("Appearance theme button", 0.0, 500.0, 400.0),
        ("Capture blank", -900.0, 950.0, 400.0),
        ("Capture card heading", -900.0, 500.0, 390.0),
        ("Capture resolution dropdown", -900.0, 500.0, 460.0),
        ("Capture frame rate dropdown", -1000.0, 500.0, 550.0),
        ("Capture audio toggle", -1000.0, 845.0, 650.0),
        ("Developer toggle", -1700.0, 845.0, 400.0),
        ("Audio bitrate dropdown", -2000.0, 500.0, 450.0),
        ("Input volume slider", -3350.0, 500.0, 410.0),
        ("Output volume slider", -3494.0, 500.0, 410.0),
        ("App volume slider", -3638.0, 500.0, 410.0),
        ("Microphone check button", -2644.0, 815.0, 410.0),
        ("Camera dropdown", -2794.0, 500.0, 540.0),
        ("Notification sound button", -3604.0, 380.0, 468.0),
        ("Ringtone sound button", -3654.0, 380.0, 562.0),
        ("Busy sound button", -3704.0, 380.0, 656.0),
    ] {
        app.set_settings_scroll_position(offset);
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: -10.0,
            });
        let actual = app.get_settings_scroll_position();
        let step = actual - offset;
        let expected_step = *wheel_step.get_or_insert(step);
        assert_eq!(
            step, -100.0,
            "{name}: Settings wheel movement must match the current shared speed"
        );
        assert!(
            step < 0.0,
            "{name}: wheel must move immediately (offset={offset}, actual={actual}, range={})",
            app.get_settings_scroll_range()
        );
        assert_eq!(step, expected_step, "{name}: inconsistent wheel movement");
    }
    // Exercise both directions around the old 60px discontinuity. Larger
    // input must never move less, and native wheel notches remain bounded.
    for sign in [-1.0, 1.0] {
        let mut previous = 0.0;
        for (delta, expected) in [(0.0, 0.0), (1.0, 10.0), (10.0, 100.0),
            (12.0, 120.0), (59.0, 120.0), (60.0, 120.0), (61.0, 120.0),
            (120.0, 120.0), (121.0, 121.0)] {
            app.set_settings_scroll_position(-1000.0);
            app.window().dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(950.0, 400.0),
                delta_x: 0.0, delta_y: sign * delta,
            });
            let movement = (app.get_settings_scroll_position() + 1000.0) * sign;
            assert_eq!(movement, expected, "delta={delta}, sign={sign}");
            assert!(movement >= previous);
            previous = movement;
        }
    }
    // Hit-test the current audio sliders after the animated viewport settles.
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
    for (index, offset) in [-3350.0, -3494.0, -3638.0].into_iter().enumerate() {
        app.set_settings_scroll_position(offset);
        window.window().request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
        std::thread::sleep(std::time::Duration::from_millis(110));
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
        let position = slint::LogicalPosition::new(500.0, 410.0);
        for event in [WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button: PointerEventButton::Left },
            WindowEvent::PointerReleased { position, button: PointerEventButton::Left }] {
            app.window().dispatch_event(event);
        }
        let values = [app.get_audio_input_volume(), app.get_audio_output_volume(), app.get_app_volume()];
        assert!(values[index] < 100.0, "pointer must hit slider {index}");
        let volumes = (app.get_audio_input_volume(), app.get_audio_output_volume(), app.get_app_volume());
        app.window().dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0, delta_y: -10.0,
        });
        assert_eq!(app.get_settings_scroll_position(), offset - 100.0, "slider at {offset}");
        assert_eq!((app.get_audio_input_volume(), app.get_audio_output_volume(), app.get_app_volume()), volumes);
    }
    // Repeat with a stationary pointer as content moves under it.
    app.set_settings_scroll_position(0.0);
    for step in 1..=30 {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(950.0, 400.0),
                delta_x: 0.0,
                delta_y: -10.0,
            });
        assert_eq!(
            app.get_settings_scroll_position(),
            wheel_step.unwrap() * step as f32
        );
    }
    // Changing a setting must not change the wheel path or its speed.
    app.set_settings_scroll_position(-200.0);
    // Resolve animated layout before advancing time, then hit-test settled controls.
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    std::thread::sleep(std::time::Duration::from_millis(110));
    slint::platform::update_timers_and_animations();
    window.window().request_redraw();
    window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    let toggle = slint::LogicalPosition::new(903.0, 631.0);
    for event in [
        WindowEvent::PointerMoved { position: toggle },
        WindowEvent::PointerPressed { position: toggle, button: PointerEventButton::Left },
        WindowEvent::PointerReleased { position: toggle, button: PointerEventButton::Left },
    ] {
        app.window().dispatch_event(event);
    }
    assert!(app.global::<CustomTheme>().get_borderless_messages(), "the setting must be clickable");
    for (name, position) in [
        ("blank after change", slint::LogicalPosition::new(950.0, 400.0)),
        ("control after change", toggle),
    ] {
        app.set_settings_scroll_position(-200.0);
        app.window().dispatch_event(WindowEvent::PointerScrolled {
            position, delta_x: 0.0, delta_y: -10.0,
        });
        assert_eq!(app.get_settings_scroll_position(), -300.0, "{name}");
    }
    app.set_settings_scroll_position(-400.0);
    // Resolve animated layout before advancing time, then hit-test settled controls.
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
    window.window().request_redraw();
    window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    std::thread::sleep(std::time::Duration::from_millis(110));
    slint::platform::update_timers_and_animations();
    window.window().request_redraw();
    window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    let alignment = slint::LogicalPosition::new(900.0, 555.0);
    for event in [
        WindowEvent::PointerMoved { position: alignment },
        WindowEvent::PointerPressed { position: alignment, button: PointerEventButton::Left },
        WindowEvent::PointerReleased { position: alignment, button: PointerEventButton::Left },
    ] {
        app.window().dispatch_event(event);
    }
    assert_eq!(app.global::<CustomTheme>().get_message_alignment(), 2);
    for position in [slint::LogicalPosition::new(950.0, 400.0), alignment] {
        app.set_settings_scroll_position(-400.0);
        app.window().dispatch_event(WindowEvent::PointerScrolled {
            position, delta_x: 0.0, delta_y: -10.0,
        });
        assert_eq!(app.get_settings_scroll_position(), -500.0);
    }
    Ok(())
}

#[test]
fn call_output_test_button_is_reachable_without_playing_audio() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    app.set_login_visible(false);
    app.set_page(2);
    app.set_call_active(true);
    app.set_call_connected(true);
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.show()?;
    let previous = app.get_settings_scroll_range();
    app.set_output_supported(true);
    assert_eq!(app.get_settings_scroll_range(), previous + 174.0);
    let pressed = Rc::new(Cell::new(false));
    let flag = pressed.clone();
    app.on_output_test(move || flag.set(true));
    app.set_settings_scroll_position(-2000.0);
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
    for delay in [0, 160] {
        std::thread::sleep(Duration::from_millis(delay));
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    }
    let position = slint::LogicalPosition::new(450.0, 386.0);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button: PointerEventButton::Left },
        WindowEvent::PointerReleased { position, button: PointerEventButton::Left },
    ] {
        app.window().dispatch_event(event);
    }
    assert!(pressed.get(), "the test sound button must be clickable");
    Ok(())
}

#[test]
fn preview_buttons_dismiss_only_the_preview_while_connected() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))?;
    let app = AppWindow::new()?;
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_login_visible(false);
    app.set_page(2);
    app.set_call_active(true);
    app.set_call_connected(true);
    app.set_call_muted(true);
    app.show()?;
    app.set_settings_scroll_position(-800.0);
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button: PointerEventButton::Left },
            WindowEvent::PointerReleased { position, button: PointerEventButton::Left },
        ] { app.window().dispatch_event(event); }
    };
    let mut pixels = vec![slint::Rgb8Pixel::default(); 1000 * 740];
    let mut draw = || {
        slint::platform::update_timers_and_animations();
        window.window().request_redraw();
        window.draw_if_needed(|renderer| { renderer.render(&mut pixels, 1000); });
    };
    draw();
    for x in [435.0, 565.0] {
        std::thread::sleep(Duration::from_millis(180));
        draw();
        click(460.0, 385.0);
        assert!(app.get_incoming_preview());
        draw();
        click(x, 430.0);
        assert!(!app.get_incoming_preview());
        assert!(app.get_call_active() && app.get_call_connected() && app.get_call_muted());
    }
    Ok(())
}
