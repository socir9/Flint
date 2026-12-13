use crate::call_sounds::settings;
use slint::ComponentHandle;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;

const SOUND: &[u8] = include_bytes!("../notification-sound.mp3");
// The short notification pop has a much sharper peak than the longer call sounds.
// Keep the user's App volume as the master control, with a gentler notification level.
const NOTIFICATION_GAIN: f32 = 0.45;

type Alert = (String, String, u32);

fn notification_lanes(
    dispatch: impl Fn(Alert) + Clone + Send + 'static,
) -> (mpsc::SyncSender<Alert>, mpsc::SyncSender<Alert>) {
    (notification_worker(dispatch.clone()), notification_worker(dispatch))
}

fn notification_worker(dispatch: impl Fn(Alert) + Send + 'static) -> mpsc::SyncSender<Alert> {
    let (sender, receiver) = mpsc::sync_channel(8);
    std::thread::spawn(move || {
        for alert in receiver {
            dispatch(alert);
        }
    });
    sender
}

fn show_alert((title, body, expires): Alert) {
    if let Err(error) = show_system_notification(&title, &body, expires) {
        eprintln!("Flint system notification unavailable: {error}");
    }
}

pub fn setup(app: &crate::AppWindow, preferences: settings::Preferences) {
    // OS notification processes may block. A burst of messages must never
    // consume the capacity or worker used by incoming calls.
    let (system, incoming) = notification_lanes(show_alert);
    setup_incoming(app, move |caller| {
        if incoming.try_send(("Incoming call".into(), format!("{caller} is calling"), 90)).is_err() {
            eprintln!("Incoming call notification queue unavailable");
        }
    });
    let (sender, receiver) = mpsc::sync_channel::<(Option<PathBuf>, f32)>(1);
    std::thread::spawn(move || {
        let mut reported_error = false;
        while let Ok((path, volume)) = receiver.recv() {
            if let Err(error) = play(path.as_deref(), volume) {
                if !reported_error {
                    eprintln!("Notification sound could not play (ffplay required): {error}");
                    reported_error = true;
                }
            }
            while receiver.try_recv().is_ok() {}
        }
    });
    let weak = app.as_weak();
    app.on_chat_notification(move |author, body| {
        let _ = system.try_send((author.to_string(), body.to_string(), 10));
        if let Some(app) = weak.upgrade() {
            let volume = app.get_app_volume().clamp(0.0, 100.0) * NOTIFICATION_GAIN;
            if volume > 0.0 {
                let _ = sender.try_send((settings::selected(&preferences, 0), volume));
            }
        }
    });
}

// Separate dispatch from OS effects so headless regressions cannot show a toast.
pub(crate) fn setup_incoming(app: &crate::AppWindow, dispatch: impl Fn(String) + 'static) {
    app.on_incoming_call_notification(move |caller| {
        dispatch(
            caller
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect(),
        );
    });
}

fn show_system_notification(title: &str, body: &str, expires: u32) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut command = crate::process::command("powershell");
        // Caller text is data, never interpolated into PowerShell or XML source.
        command.args(["-NoProfile", "-NonInteractive", "-Command", r#"
$ErrorActionPreference='Stop'
$key='HKCU:\Software\Classes\AppUserModelId\Flint'
New-Item -Path $key -Force | Out-Null
New-ItemProperty -Path $key -Name DisplayName -Value 'Flint' -PropertyType String -Force | Out-Null
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType=WindowsRuntime] | Out-Null
$xml=New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text/><text/></binding></visual><audio silent="true"/></toast>')
$xml.GetElementsByTagName('text').Item(0).InnerText=$env:FLINT_NOTIFICATION_TITLE
$xml.GetElementsByTagName('text').Item(1).InnerText=$env:FLINT_NOTIFICATION_BODY
$toast=[Windows.UI.Notifications.ToastNotification]::new($xml)
$toast.ExpirationTime=[DateTimeOffset]::Now.AddSeconds([int]$env:FLINT_NOTIFICATION_EXPIRES)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Flint').Show($toast)
"#]);
        command.env("FLINT_NOTIFICATION_TITLE", title)
            .env("FLINT_NOTIFICATION_BODY", body)
            .env("FLINT_NOTIFICATION_EXPIRES", expires.to_string());
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut command = crate::process::command("notify-send");
        let body = body
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        command.args([
            "--app-name=Flint",
            &format!("--expire-time={}", expires * 1000),
            "--",
            title,
            &body,
        ]);
        command
    };
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("system notification command failed"))
    }
}

fn play(custom: Option<&Path>, volume: f32) -> std::io::Result<()> {
    if let Some(path) = custom.filter(|path| path.is_file()) {
        let status = crate::process::command("ffplay")
            .args(["-volume", &volume.round().to_string()])
            .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-i"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("audio player exited unsuccessfully"))
        };
    }
    let mut player = crate::process::command("ffplay")
        .args(["-volume", &volume.round().to_string()])
        .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-i", "pipe:0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let written = player.stdin.take().unwrap().write_all(SOUND);
    let status = player.wait()?;
    written?;
    if !status.success() {
        return Err(std::io::Error::other("audio player exited unsuccessfully"));
    }
    Ok(())
}

#[cfg(all(test, feature = "synthetic-media-tests"))]
mod issue167_ui_tests {
    use super::*;
    use slint::platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};
    struct Headless(Rc<MinimalSoftwareWindow>);
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }
    fn tick() {
        std::thread::sleep(Duration::from_millis(60));
        slint::platform::update_timers_and_animations();
    }
    #[test]
    fn incoming_notification_and_settings_navigation_keep_call_alive() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = crate::AppWindow::new().unwrap();
        let runtime = crate::chat::setup(&app);
        let observed = Rc::new(RefCell::new(Vec::new()));
        let output = observed.clone();
        setup_incoming(&app, move |name| output.borrow_mut().push(name));
        let invitation = crate::chat::ChatEvent::IncomingCall {
            conversation: "alex".into(),
            call_id: "fixture-call".into(),
            caller: "Fixture".into(),
            expires_at: chrono::Utc::now() + chrono::Duration::seconds(90),
        };
        runtime.events.send(invitation.clone()).unwrap();
        tick();
        assert_eq!(&*observed.borrow(), &["Fixture"]);
        assert_eq!(app.get_incoming_call_id(), "fixture-call");
        runtime.events.send(invitation).unwrap();
        tick();
        assert_eq!(observed.borrow().len(), 1);
        app.invoke_incoming_call_notification("Another fixture".into());
        assert_eq!(&*observed.borrow(), &["Fixture", "Another fixture"]);
        app.invoke_incoming_call_accepted();
        assert!(app.get_incoming_call_id().is_empty());
        assert!(app.get_call_active());
        std::thread::sleep(Duration::from_millis(2050));
        tick();
        assert!(app.get_call_connected());
        app.set_page(2);
        tick();
        assert!(app.get_call_active());
        assert!(app.get_call_connected());
        app.invoke_call_ended();
        assert!(!app.get_call_active());
        runtime
            .events
            .send(crate::chat::ChatEvent::IncomingCall {
                conversation: "alex".into(),
                call_id: "decline-fixture".into(),
                caller: "Fixture".into(),
                expires_at: chrono::Utc::now() + chrono::Duration::seconds(90),
            })
            .unwrap();
        tick();
        app.invoke_incoming_call_declined();
        assert!(app.get_incoming_call_id().is_empty());
        assert!(!app.get_call_active());
    }
}

#[test]
fn notification_lanes_accept_calls_during_a_message_burst() {
    use std::time::Duration;
    let (release, blocked) = mpsc::channel::<()>();
    let blocked = std::sync::Arc::new(std::sync::Mutex::new(blocked));
    let (done, delivered) = mpsc::channel();
    let (messages, calls) = notification_lanes(move |alert| {
        let message = alert.0 == "Message";
        let _ = done.send(alert.0);
        if message {
            let _ = blocked.lock().unwrap().recv();
        }
    });
    let next = || delivered.recv_timeout(Duration::from_secs(2)).unwrap();
    messages.try_send(("Message".into(), String::new(), 10)).unwrap();
    assert_eq!(next(), "Message");
    for _ in 0..8 {
        messages.try_send(("Message".into(), String::new(), 10)).unwrap();
    }
    assert!(matches!(
        messages.try_send(("Message".into(), String::new(), 10)),
        Err(mpsc::TrySendError::Full(_))
    ));
    calls.try_send(("Call".into(), String::new(), 90)).unwrap();
    assert_eq!(next(), "Call");
    drop(release);
}
