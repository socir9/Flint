//! Render with the shipped Qt backend, without touching the host desktop.
#![cfg(target_os = "linux")]
use slint::ComponentHandle;

slint::slint! {
    import "../ui/fonts/FlintUI-Regular.ttf";
    import "../ui/fonts/FlintUI-Medium.ttf";
    import "../ui/fonts/FlintUI-SemiBold.ttf";
    export component FontHarness inherits Window {
        width: 520px; height: 200px; background: #121417;
        default-font-family: "Flint UI"; default-font-size: 16px;
        default-font-weight: 400;
        Text { x: 20px; y: 10px; width: 480px; height: 36px;
            text: "Messages: dragon city gyp 012345"; color: #d8deea;
            vertical-alignment: center; }
        TextInput { x: 20px; y: 50px; width: 480px; height: 36px;
            text: "Messages: dragon city gyp 012345"; color: #d8deea;
            read-only: true; single-line: true; vertical-alignment: center; }
        Text { x: 20px; y: 90px; width: 480px; height: 36px;
            text: "Messages: dragon city gyp 012345"; color: #d8deea;
            font-weight: 500; vertical-alignment: center; }
        Text { x: 20px; y: 130px; width: 480px; height: 36px;
            text: "Messages: dragon city gyp 012345"; color: #d8deea;
            font-weight: 600; vertical-alignment: center; }
    }
}

#[test]
#[ignore = "requires QT_QPA_PLATFORM=offscreen and the Qt backend"]
fn native_regular_text_and_selectable_messages_have_consistent_weight() {
    assert_eq!(std::env::var("QT_QPA_PLATFORM").as_deref(), Ok("offscreen"));
    slint::BackendSelector::new().backend_name("qt".into()).select().unwrap();
    let app = FontHarness::new().unwrap();
    app.show().unwrap();
    let frame = app.window().take_snapshot().unwrap();
    let width = frame.width() as usize;
    let pixels = frame.as_slice();
    let ink = |y: usize| -> u64 {
        (y..y+36).flat_map(|row| &pixels[row*width+20..row*width+500])
            .map(|p| p.r.saturating_sub(18) as u64).sum()
    };
    let regular = ink(10);
    let selectable = ink(50);
    let medium = ink(90);
    let semibold = ink(130);
    eprintln!("Qt ink: regular={regular}, selectable={selectable}, medium={medium}, semibold={semibold}");
    assert!(regular > 100_000, "regular text must have readable strokes");
    assert!((selectable as f64 / regular as f64 - 1.0).abs() < 0.08,
        "selectable messages must not look thinner than labels");
    assert!(medium > regular && semibold > medium,
        "font weights must increase monotonically");
    if let Ok(path) = std::env::var("FLINT_FONT_PREVIEW") {
        image::save_buffer(path, frame.as_bytes(), frame.width(), frame.height(), image::ColorType::Rgba8).unwrap();
    }
    app.hide().unwrap();
}
