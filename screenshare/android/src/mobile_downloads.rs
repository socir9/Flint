use crate::{native, AppWindow};
use slint::{ComponentHandle, Model};
pub struct Runtime;
fn save(app: &AppWindow, id: i32, index: Option<i32>) {
    let Some(message) = app.get_chat_messages().iter().find(|m| m.id == id) else {
        return;
    };
    let (path, name) = if let Some(index) = index.filter(|index| *index != 0) {
        let Some(file) = message.extra_attachments.iter().find(|a| a.index == index) else {
            return;
        };
        (file.path, file.name)
    } else {
        (message.attachment_path, message.attachment)
    };
    if path.is_empty() {
        app.invoke_chat_save_attachment_requested(id, index.unwrap_or(0));
        app.invoke_chat_fetch_attachment_at(id, index.unwrap_or(0));
        return;
    }
    let payload = serde_json::json!({"path":path.as_str(),"name":name.as_str()}).to_string();
    let conversation = app.get_chat_active_id();
    let weak = app.as_weak();
    app.set_chat_status("Choose where to save the attachment…".into());
    std::thread::spawn(move || {
        let result = native::wait("save", &payload);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                if app.get_chat_active_id() == conversation {
                    app.set_chat_status(match result {
                        Ok(Some(_)) => "Attachment saved.".into(),
                        Ok(None) => "Save cancelled.".into(),
                        Err(error) => error.into(),
                    });
                }
            }
        });
    });
}
pub fn setup(app: &AppWindow) -> Runtime {
    let weak = app.as_weak();
    app.on_chat_download_attachment(move |id| {
        if let Some(app) = weak.upgrade() {
            save(&app, id, None);
        }
    });
    let weak = app.as_weak();
    app.on_chat_download_attachment_at(move |id, index| {
        if let Some(app) = weak.upgrade() {
            save(&app, id, Some(index));
        }
    });
    Runtime
}
