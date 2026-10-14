//! Bounded headless acceptance: point anchoring, drag, fit and aspect ratio.
use slint::{platform::{software_renderer::{MinimalSoftwareWindow, RepaintBufferType}, Platform, WindowAdapter, WindowEvent, PointerEventButton}, ComponentHandle};
use std::rc::Rc;
slint::slint! {
    import { ZoomImage } from "../ui/zoom-image.slint";
    import { MediaViewer } from "../ui/media.slint";
    import { CallingScreen } from "../ui/calling.slint";
    export component ZoomCheck inherits Window {
        width: 400px; height: 300px;
        in property <image> picture;
        in-out property <bool> movie-mode;
        in-out property <bool> stream-mode;
        in-out property <float> zoom: 1;
        MediaViewer { visible: root.movie-mode && !root.stream-mode; width: parent.width; height: parent.height; frame: root.picture; kind: "video"; fullscreen: true; }
        CallingScreen { visible: root.stream-mode; width: parent.width; height: parent.height; remote-frame: root.picture; remote-sharing: true; fullscreen: true; }
        ZoomImage { visible: !root.movie-mode && !root.stream-mode; width: parent.width; height: parent.height; source: root.picture; zoom <=> root.zoom; }
    }
}
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> { Ok(self.0.clone()) }
}
fn render(w: &MinimalSoftwareWindow) -> Vec<slint::Rgb8Pixel> {
    let mut p = vec![slint::Rgb8Pixel::default(); 400 * 300];
    w.window().request_redraw();
    w.draw_if_needed(|r| { r.render(&mut p, 400); }); p
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(w.clone())))?;
    let app = ZoomCheck::new()?;
    let mut image = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(1600, 900);
    for (i, p) in image.make_mut_slice().iter_mut().enumerate() {
        *p = slint::Rgba8Pixel { r: ((i % 1600) / 8) as u8, g: ((i / 1600) / 4) as u8, b: 50, a: 255 };
    }
    app.set_picture(slint::Image::from_rgba8(image)); app.window().set_size(slint::PhysicalSize::new(400,300)); app.show()?;
    let before = render(&w); assert!(before.iter().any(|p| p.b == 50), "Original must actually render");
    let a = slint::LogicalPosition::new(300., 130.);
    app.window().dispatch_event(WindowEvent::PointerMoved { position: a });
    app.window().dispatch_event(WindowEvent::PointerPressed { position: a, button: PointerEventButton::Left });
    app.window().dispatch_event(WindowEvent::PointerReleased { position: a, button: PointerEventButton::Left });
    assert_eq!(app.get_zoom(), 2.);
    let after = render(&w);
    let (x,y) = (300,130);
    assert!((before[y*400+x].r as i16-after[y*400+x].r as i16).abs() <= 1);
    assert!((before[y*400+x].g as i16-after[y*400+x].g as i16).abs() <= 1);
    let a = slint::LogicalPosition::new(200.,150.);
    let b = slint::LogicalPosition::new(250.,180.);
    app.window().dispatch_event(WindowEvent::PointerPressed { position:a, button:PointerEventButton::Left });
    app.window().dispatch_event(WindowEvent::PointerMoved { position:b });
    app.window().dispatch_event(WindowEvent::PointerReleased { position:b, button:PointerEventButton::Left });
    assert_eq!(app.get_zoom(), 2., "Dragging must not also zoom");
    assert_ne!(render(&w)[150*400+200], after[150*400+200]);
    app.set_zoom(1.);
    assert!(render(&w) == before, "Fit must reset the visible image including after pan");
    let mut small = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(160,90);
    for p in small.make_mut_slice() { *p=slint::Rgba8Pixel { r:240,g:20,b:50,a:255 }; }
    app.set_picture(slint::Image::from_rgba8(small));app.set_movie_mode(true);
    let video=render(&w);
    assert!(video[100*400+60].r>200,"Fullscreen video must extend beyond its native 160px box");
    assert!(video[100*400+340].r>200,"Fullscreen video must fill the available aspect-preserving viewport");
    app.set_stream_mode(true);
    let screen=render(&w);
    for y in 94..142 { for x in 176..224 { assert!(screen[y*400+x].r>220,"Monitor placeholder must not overlay a real stream"); } }
    println!("PASS: zoom, video fit, stream has no placeholder overlay");
    Ok(())
}
