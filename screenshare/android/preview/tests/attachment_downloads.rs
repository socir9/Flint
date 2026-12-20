//! Production Android save callbacks, compiled headlessly with a fake SAF boundary.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ModelRc, VecModel,
};
use std::{cell::RefCell, rc::Rc};
use flint_mobile_layout_check::ui::*;
#[path = "../../src/mobile_downloads.rs"]
mod mobile_downloads;

mod native {
    pub fn wait(_: &str, _: &str) -> Result<Option<String>, String> {
        panic!("Unverified attachments must never reach Android's save boundary");
    }
}
struct Headless;
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

#[test]
fn uncached_opaque_files_request_authenticated_download_with_the_selected_index() {
    slint::platform::set_platform(Box::new(Headless)).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_chat_active_id("owned-conversation".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(vec![ChatMessage {
        id: 7,
        attachment: "document.pdf".into(),
        attachment_kind: "file".into(),
        extra_attachments: ModelRc::new(VecModel::from(vec![ChatAttachment {
            index: 3,
            name: "archive.zip".into(),
            kind: "file".into(),
            ..Default::default()
        }])),
        ..Default::default()
    }])));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let observed = requests.clone();
    app.on_chat_fetch_attachment_at(move |id, index| observed.borrow_mut().push((id, index)));
    let _downloads = mobile_downloads::setup(&app);
    app.invoke_chat_download_attachment(7);
    app.invoke_chat_download_attachment_at(7, 3);
    app.invoke_chat_download_attachment_at(7, -1);
    app.invoke_chat_download_attachment_at(7, 9);
    app.invoke_chat_download_attachment_at(999, 0);
    assert_eq!(*requests.borrow(), vec![(7, 0), (7, 3)]);
}
