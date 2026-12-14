//! One Back event dismisses one visible layer, in the phone UI's stacking order.
use crate::{native, AppWindow, ChatAudio};
use slint::ComponentHandle;
pub fn setup(app: &AppWindow) {
    let weak = app.as_weak();
    app.on_mobile_back(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_login_visible() {
            if app.get_register_visible() {
                app.invoke_register_back();
            } else {
                let _ = native::request("background", "");
            }
        } else if !app.get_incoming_call_id().is_empty() || app.get_incoming_preview() {
            // A real invitation is answered only by its explicit controls.
            app.set_incoming_preview(false);
        } else if app.get_media_open()
            && (app.get_media_kind() == "image" || app.get_media_fullscreen())
        {
            if app.get_media_fullscreen() {
                app.invoke_media_fullscreen_toggled(app.global::<ChatAudio>().get_path());
            } else {
                app.invoke_media_dismissed();
            }
        } else if app.global::<crate::CustomTheme>().get_opened() {
            app.global::<crate::CustomTheme>().invoke_dismissed();
        } else if !app.get_profile_account_dialog().is_empty() {
            app.set_profile_account_dialog("".into());
        } else if app.get_profile_color_dialog() {
            app.set_profile_color_dialog(false);
        } else if app.get_peer_profile_open() {
            app.set_peer_profile_open(false);
        } else if app.get_chat_friend_open() {
            app.set_chat_friend_open(false);
        } else if app.get_chat_requests_open() {
            app.set_chat_requests_open(false);
        } else if app.get_call_open() {
            app.set_call_open(false);
        } else if app.get_call_fullscreen() {
            app.invoke_call_fullscreen_toggled();
        } else if app.get_mobile_drawer_open() {
            app.set_mobile_drawer_open(false);
        } else if app.get_mobile_emoji_open() {
            app.set_mobile_emoji_open(false);
        } else if app.get_media_open() {
            app.invoke_media_dismissed();
        } else if !app.get_chat_reply_label().is_empty() {
            app.invoke_chat_cancel_reply();
        } else if app.get_page() != 0 {
            app.set_page(0);
        } else {
            let _ = native::request("background", "");
        }
    });
}
