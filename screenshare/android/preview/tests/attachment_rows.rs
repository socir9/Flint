//! Measure the production mobile message list, not a copy of its layout.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{cell::RefCell, rc::Rc};
use flint_mobile_layout_check::ui::*;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn draw(window: &MinimalSoftwareWindow) {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let size = window.window().size();
    let mut pixels = vec![slint::Rgb8Pixel::default(); (size.width * size.height) as usize];
    window.draw_if_needed(|r| {
        r.render(&mut pixels, size.width as usize);
    });
}
fn click(app: &AppWindow, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(100.0, y);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    ] {
        app.window().dispatch_event(event);
    }
}
#[test]
fn zero_one_and_ten_attachments_have_distinct_scrollable_layouts() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(390.0, 360.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.show().unwrap();
    let mut ranges = Vec::new();
    for count in [0, 1, 10] {
        app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
            id: 7,
            body: "Owned synthetic files".into(),
            attachment: if count > 0 {
                "document.pdf".into()
            } else {
                "".into()
            },
            attachment_kind: if count > 0 { "file".into() } else { "".into() },
            extra_attachments: ModelRc::new(VecModel::from(
                (1..count)
                    .map(|index| ChatAttachment {
                        index,
                        name: format!("archive-{index}.zip").into(),
                        kind: "file".into(),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>(),
            )),
            ..Default::default()
        }])));
        draw(&window);
        ranges.push(app.get_chat_scroll_range());
    }
    assert!(
        ranges[2] > ranges[1] + 9.0 * 44.0,
        "All ten files need reachable touch targets: scroll ranges {ranges:?}"
    );

    // A tall headless viewport exposes every card. Touch the real Android UI,
    // including forwarding through MessageRow -> ChatPanel -> AppWindow.
    window.set_size(slint::LogicalSize::new(390.0, 1600.0));
    app.set_chat_scroll_position(0.0);
    let downloads = Rc::new(RefCell::new(Vec::new()));
    let observed = downloads.clone();
    app.on_chat_download_attachment(move |id| observed.borrow_mut().push((id, 0)));
    let observed = downloads.clone();
    app.on_chat_download_attachment_at(move |id, index| observed.borrow_mut().push((id, index)));
    draw(&window);
    // Caption height 18px adds to the file row's otherwise fixed geometry.
    click(&app, 172.0);
    for index in 1..10 {
        click(&app, 266.0 + (index - 1) as f32 * 66.0);
    }
    assert_eq!(
        *downloads.borrow(),
        (0..10).map(|i| (7, i)).collect::<Vec<_>>()
    );

    let previews = Rc::new(RefCell::new(Vec::new()));
    let observed = previews.clone();
    app.on_chat_preview_attachment_at(move |id, index| observed.borrow_mut().push((id, index)));
    let mut message = app.get_chat_messages().row_data(0).unwrap();
    message.extra_attachments = ModelRc::new(VecModel::from(
        ["image", "video", "audio"]
            .iter()
            .enumerate()
            .map(|(i, kind)| ChatAttachment {
                index: (i + 1) as i32,
                name: format!("media-{i}").into(),
                kind: (*kind).into(),
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    ));
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![message.clone()])));
    downloads.borrow_mut().clear();
    draw(&window);
    for index in 0..3 {
        click(&app, 258.0 + index as f32 * 94.0);
        click(&app, 302.0 + index as f32 * 94.0);
    }
    assert_eq!(*previews.borrow(), vec![(7, 1), (7, 2), (7, 3)]);
    assert_eq!(*downloads.borrow(), vec![(7, 1), (7, 2), (7, 3)]);

    let opened = Rc::new(RefCell::new(Vec::new()));
    let observed = opened.clone();
    app.on_chat_open_media(move |path| observed.borrow_mut().push(path));
    message.extra_attachments = ModelRc::new(VecModel::from(vec![ChatAttachment {
        index: 1,
        name: "photo.png".into(),
        kind: "image".into(),
        path: "verified-image".into(),
        preview: slint::Image::from_rgb8(slint::SharedPixelBuffer::new(2, 1)),
        ..Default::default()
    }]));
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![message])));
    draw(&window);
    click(&app, 270.0);
    assert_eq!(
        *opened.borrow(),
        vec![slint::SharedString::from("verified-image")]
    );
}
