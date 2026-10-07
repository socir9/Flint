//! Native Slint tray controls. Headless verification uses the same window callback
//! route without constructing a native tray or accessing the host shell.
use crate::{OrbitChat, OrbitTray};
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
use std::rc::Rc;

fn show(app: &OrbitChat) {
    app.window().set_minimized(false);
    let _ = app.show();
    app.window()
        .with_winit_window(|window| window.focus_window());
}
fn sync(app: &OrbitChat, tray: &OrbitTray) {
    tray.set_authenticated(app.get_authenticated());
    tray.set_dnd(app.get_do_not_disturb());
    tray.set_call_connected(app.get_call_status() == "connected");
    tray.set_microphone_on(app.get_microphone_on());
}
pub fn bind(
    app: &OrbitChat,
    native_icon: bool,
    quit: Rc<dyn Fn()>,
) -> Result<Option<OrbitTray>, Box<dyn std::error::Error>> {
    let tray = if native_icon {
        Some(OrbitTray::new()?)
    } else {
        None
    };
    let weak = app.as_weak();
    let close = quit.clone();
    app.window().on_close_requested(move || {
        if let Some(app) = weak.upgrade() {
            if !app.get_close_to_tray() {
                close();
            } else if app.get_recording()
                || app.get_uploading()
                || app.get_sharing_screen()
                || app.get_mic_test_active()
            {
                app.set_error(
                    "Finish or cancel the capture or upload before hiding OrbitChat.".into(),
                );
                return slint::CloseRequestResponse::KeepWindowShown;
            }
        }
        slint::CloseRequestResponse::HideWindow
    });
    let weak = app.as_weak();
    app.on_tray_action(move |action| {
        let Some(app) = weak.upgrade() else { return };
        match action.as_str() {
            "open" => show(&app),
            "settings" => {
                show(&app);
                if app.get_dialog_title().is_empty() {
                    app.invoke_preference_open();
                }
            }
            "dnd" => app.invoke_preference_quiet_command("Toggle do not disturb".into()),
            "microphone" if app.get_authenticated() && app.get_call_status() == "connected" => {
                app.invoke_action("toggle-microphone".into())
            }
            "quit" => quit(),
            _ => {}
        }
    });
    if let Some(tray) = &tray {
        let weak = app.as_weak();
        tray.on_action(move |action| {
            if let Some(app) = weak.upgrade() {
                app.invoke_tray_action(action);
            }
        });
        sync(app, tray);
    }
    let weak = app.as_weak();
    let menu = tray.as_ref().map(OrbitTray::as_weak);
    app.on_desktop_state_changed(move || {
        if let (Some(app), Some(tray)) =
            (weak.upgrade(), menu.as_ref().and_then(slint::Weak::upgrade))
        {
            sync(&app, &tray);
        }
    });
    Ok(tray)
}

pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
    let window = crate::headless::test_window()?;
    let app = OrbitChat::new()?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("prefs.json");
    let writer = crate::settings::bind_with_path(&app, path.clone())?;
    crate::headless::seed(&app);
    app.show()?;
    window.set_size(slint::PhysicalSize::new(800, 600));
    let quits = Rc::new(std::cell::Cell::new(0));
    let observed = quits.clone();
    let tray = bind(
        &app,
        false,
        Rc::new(move || observed.set(observed.get() + 1)),
    )?;
    assert!(
        tray.is_none(),
        "headless verification must not construct a host tray"
    );
    app.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert_eq!(quits.get(), 1, "default window close must quit");
    app.invoke_tray_action("open".into());
    assert!(app.window().is_visible());
    app.invoke_preference_command("Toggle close to tray".into());
    app.invoke_close_dialog();
    app.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert_eq!(quits.get(), 1);
    assert!(!app.window().is_visible());
    app.invoke_tray_action("open".into());
    assert!(app.window().is_visible());
    app.set_recording(true);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    assert!(
        app.window().is_visible(),
        "close-to-tray hid an active capture"
    );
    app.set_recording(false);
    app.set_error("".into());
    app.set_dialog_title("Unsent profile edit".into());
    app.set_dialog_kind("profile".into());
    app.invoke_tray_action("dnd".into());
    slint::platform::update_timers_and_animations();
    assert!(app.get_do_not_disturb());
    assert_eq!(
        app.get_dialog_title(),
        "Unsent profile edit",
        "tray DND stole modal focus"
    );
    app.invoke_tray_action("settings".into());
    assert_eq!(app.get_dialog_title(), "Unsent profile edit");
    app.invoke_close_dialog();
    app.invoke_tray_action("settings".into());
    assert_eq!(app.get_dialog_kind(), "settings");
    let toggles = Rc::new(std::cell::Cell::new(0));
    let observed = toggles.clone();
    app.on_action(move |action| {
        if action == "toggle-microphone" {
            observed.set(observed.get() + 1);
        }
    });
    app.set_call_status("idle".into());
    app.invoke_tray_action("microphone".into());
    assert_eq!(toggles.get(), 0);
    app.set_call_status("connected".into());
    app.invoke_tray_action("microphone".into());
    assert_eq!(toggles.get(), 1);
    app.set_authenticated(false);
    app.invoke_tray_action("microphone".into());
    assert_eq!(toggles.get(), 1);
    app.invoke_tray_action("quit".into());
    assert_eq!(quits.get(), 2);
    app.hide()?;
    drop(writer);
    let restored = orbitchat::preferences::Preferences::load(&path)?;
    assert!(restored.close_to_tray && restored.do_not_disturb);
    println!(
        "PASS: actual Slint desktop control callbacks, close/hide/restore/quit, capture guard, quiet persisted DND, modal protection and microphone action gates; host tray NOT constructed"
    );
    Ok(())
}
