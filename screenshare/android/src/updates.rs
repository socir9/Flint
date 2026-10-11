//! HTTPS update check; Android independently verifies installed package/signer.
use crate::{native, AppWindow};
use slint::ComponentHandle;
pub struct Runtime {
    _timer: slint::Timer,
}
pub fn setup(app: &AppWindow) -> Runtime {
    let (sender, receiver) = std::sync::mpsc::channel();
    let weak = app.as_weak();
    let tx = sender.clone();
    app.on_updates_scan(move || {
        let Some(app) = weak.upgrade() else { return };
        if app.get_updates_scanning() {
            return;
        }
        app.set_updates_scanning(true);
        app.set_updates_ready(false);
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(native::request("updateCheck", ""));
        });
    });
    let weak = app.as_weak();
    app.on_updates_install(move || {
        if let Some(app) = weak.upgrade() {
            app.set_updates_ready(false);
            app.set_updates_scanning(true);
            let tx = sender.clone();
            std::thread::spawn(move || {
                let _ = tx.send(native::request("updateInstall", ""));
            });
        }
    });
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            let Some(app) = weak.upgrade() else { return };
            for result in receiver.try_iter() {
                app.set_updates_scanning(false);
                match result {
                    Ok(data) => match serde_json::from_str::<serde_json::Value>(&data) {
                        Ok(v) => {
                            app.set_updates_ready(v["available"].as_bool().unwrap_or(false));
                            app.set_updates_status(
                                v["status"]
                                    .as_str()
                                    .unwrap_or("Update check complete.")
                                    .into(),
                            );
                        }
                        Err(_) => app.set_updates_status("Invalid update response.".into()),
                    },
                    Err(_) => app.set_updates_status(
                        "Could not check or install the Android update. Retry when online.".into(),
                    ),
                }
            }
        },
    );
    Runtime { _timer: timer }
}
