use crate::AppWindow;
use slint::ComponentHandle;
use std::rc::Rc;

/// Keep both attachment controls connected to the same indexed download path.
pub fn setup(app: &AppWindow, download: impl Fn(&str, i32, i32) -> Result<(), String> + 'static) {
    let download = Rc::new(download);
    let weak = app.as_weak();
    let primary = download.clone();
    app.on_chat_fetch_attachment(move |id| {
        if let Some(app) = weak.upgrade() {
            let result = primary(app.get_chat_active_id().as_str(), id, 0);
            app.set_chat_status(
                result
                    .err()
                    .unwrap_or_else(|| "Downloading attachment…".into())
                    .into(),
            );
        }
    });
    let weak = app.as_weak();
    app.on_chat_fetch_attachment_at(move |id, index| {
        if let Some(app) = weak.upgrade() {
            let result = download(app.get_chat_active_id().as_str(), id, index);
            app.set_chat_status(
                result
                    .err()
                    .unwrap_or_else(|| "Downloading attachment…".into())
                    .into(),
            );
        }
    });
}
