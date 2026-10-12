//! Phone-only visual fixture. No production Hub, tokens or real account data.
use crate::{native, AppWindow};
use slint::ComponentHandle;
use std::time::Duration;

pub fn run() -> Result<(), slint::PlatformError> {
    if native::request("package", "").as_deref() != Ok("dev.flint.preview") {
        return Err(slint::PlatformError::from(
            "Visual fixture requires the separate preview package",
        ));
    }
    let app = AppWindow::new()?;
    crate::profile::setup_at(&app, crate::config_dir().join("preview-profile.json"));
    let mut picture = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(160, 80);
    for (index, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        *pixel = slint::Rgba8Pixel {
            r: if index % 160 < 40 { 255 } else { 40 },
            g: 145,
            b: 215,
            a: 255,
        };
    }
    app.set_profile_picture(slint::Image::from_rgba8(picture));
    app.set_profile_has_picture(true);
    let _chat = crate::chat::setup(&app);
    let _login = crate::login::setup(&app, crate::config_dir().join("preview-login.json"));
    app.set_login_identifier("preview".into());
    app.set_login_password("visual-fixture".into());
    app.set_login_visible(false);
    app.set_page(1);
    let events = _chat.events.clone();
    slint::Timer::single_shot(Duration::from_millis(600), move || {
        let _ = events.send(crate::chat::ChatEvent::IncomingCall {
            conversation: "alex".into(),
            call_id: "phone-issue167-fixture".into(),
            caller: "UI test friend".into(),
            expires_at: chrono::Utc::now() + chrono::Duration::seconds(90),
        });
    });
    let weak = app.as_weak();
    app.on_mobile_back(move || {
        if let Some(app) = weak.upgrade() {
            if app.get_mobile_drawer_open() {
                app.set_mobile_drawer_open(false);
            } else if app.get_profile_color_dialog() {
                app.set_profile_color_dialog(false);
            } else if app.get_profile_account_dialog() != "" {
                app.set_profile_account_dialog("".into());
            } else {
                app.set_page(0);
            }
        }
    });
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            if let Some(app) = weak.upgrade() {
                if let Ok(value) = native::request("insets", "").and_then(|value| {
                    serde_json::from_str::<serde_json::Value>(&value)
                        .map_err(|_| "Invalid insets".into())
                }) {
                    app.set_mobile_safe_left(value["left"].as_f64().unwrap_or(0.0).max(0.0) as f32);
                    app.set_mobile_safe_right(
                        value["right"].as_f64().unwrap_or(0.0).max(0.0) as f32
                    );
                    app.set_mobile_safe_top(value["top"].as_f64().unwrap_or(0.0) as f32);
                    app.set_mobile_safe_bottom(value["bottom"].as_f64().unwrap_or(0.0) as f32);
                }
            }
        },
    );
    app.run()
}
