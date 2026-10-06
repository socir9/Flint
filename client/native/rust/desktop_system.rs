//! Native tray protocol/window lifecycle on a private Docker D-Bus/Xvfb session.
use slint::ComponentHandle;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

type Peer = Arc<Mutex<Option<(String, String)>>>;
struct Watcher(Peer);
#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let peer = if service.starts_with('/') {
            (
                header
                    .sender()
                    .ok_or_else(|| zbus::fdo::Error::Failed("Missing tray sender".into()))?
                    .to_string(),
                service.to_owned(),
            )
        } else {
            (service.to_owned(), "/StatusNotifierItem".into())
        };
        *self.0.lock().unwrap() = Some(peer);
        Ok(())
    }
    fn register_status_notifier_host(&self, _service: &str) {}
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|(name, path)| format!("{name}{path}"))
            .collect()
    }
}

pub fn verify() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("ORBITCHAT_ISOLATED_DESKTOP").as_deref() != Ok("1")
        || !std::path::Path::new("/.dockerenv").is_file()
        || !std::env::var("DBUS_SESSION_BUS_ADDRESS")
            .unwrap_or_default()
            .starts_with("unix:")
        || !std::env::var("DISPLAY")
            .unwrap_or_default()
            .starts_with(':')
    {
        return Err(
            "Native tray verification requires the owned Docker/private D-Bus/Xvfb fixture".into(),
        );
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let peer: Peer = Default::default();
    let connection = runtime.block_on(async {
        zbus::connection::Builder::session()?
            .name("org.kde.StatusNotifierWatcher")?
            .serve_at("/StatusNotifierWatcher", Watcher(peer.clone()))?
            .build()
            .await
    })?;
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    let app = crate::OrbitChat::new()?;
    let preferences = tempfile::tempdir()?;
    let _writer = crate::settings::bind_with_path(&app, preferences.path().join("prefs.json"))?;
    crate::headless::seed(&app);
    app.set_close_to_tray(true);
    let stopped = Arc::new(AtomicBool::new(false));
    let done = stopped.clone();
    let tray = crate::desktop::bind(
        &app,
        true,
        std::rc::Rc::new(move || {
            done.store(true, Ordering::SeqCst);
            let _ = slint::quit_event_loop();
        }),
    )?;
    let phase = Arc::new(AtomicUsize::new(0));
    let progress = phase.clone();
    let registered = peer.clone();
    let bus = connection.clone();
    let protocol = runtime.spawn(async move {
        let until = tokio::time::Instant::now() + Duration::from_secs(8);
        let (destination, path) = loop {
            if let Some(value) = registered.lock().unwrap().clone() {
                break value;
            }
            if tokio::time::Instant::now() >= until {
                return Err("Native tray did not register".to_owned());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        let item = zbus::Proxy::new(
            &bus,
            destination.as_str(),
            path.as_str(),
            "org.kde.StatusNotifierItem",
        )
        .await
        .map_err(|e| e.to_string())?;
        let title: String = item
            .get_property("Title")
            .await
            .map_err(|e| e.to_string())?;
        let icons: Vec<(i32, i32, Vec<u8>)> = item
            .get_property("IconPixmap")
            .await
            .map_err(|e| e.to_string())?;
        if title != "OrbitChat"
            || icons.is_empty()
            || !icons.iter().all(|(w, h, p)| {
                *w > 0
                    && *h > 0
                    && p.len() == (*w as usize) * (*h as usize) * 4
                    && p.iter().any(|byte| *byte > 0)
            })
        {
            return Err("Native tray did not advertise its real icon/title".into());
        }
        let menu: zbus::zvariant::OwnedObjectPath =
            item.get_property("Menu").await.map_err(|e| e.to_string())?;
        let menu = zbus::Proxy::new(
            &bus,
            destination.as_str(),
            menu.as_str(),
            "com.canonical.dbusmenu",
        )
        .await
        .map_err(|e| e.to_string())?;
        type Layout = (
            u32,
            (
                i32,
                std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
                Vec<zbus::zvariant::OwnedValue>,
            ),
        );
        let layout: Layout = menu
            .call("GetLayout", &(0_i32, -1_i32, Vec::<String>::new()))
            .await
            .map_err(|e| e.to_string())?;
        if layout.1.2.len() < 5 {
            return Err("Native tray menu was not published".into());
        }
        progress.store(1, Ordering::SeqCst);
        while progress.load(Ordering::SeqCst) != 2 {
            if tokio::time::Instant::now() >= until {
                return Err("Window did not hide to tray".into());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let _: () = item
            .call("Activate", &(0_i32, 0_i32))
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>(destination)
    });
    let weak = app.as_weak();
    let progress = phase.clone();
    let started = Instant::now();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let Some(app) = weak.upgrade() else { return };
            if started.elapsed() > Duration::from_secs(10) {
                let _ = slint::quit_event_loop();
                return;
            }
            if progress.load(Ordering::SeqCst) == 1 {
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::CloseRequested);
                if !app.window().is_visible() {
                    progress.store(2, Ordering::SeqCst);
                }
            } else if progress.load(Ordering::SeqCst) == 2 && app.window().is_visible() {
                progress.store(3, Ordering::SeqCst);
                app.invoke_tray_action("quit".into());
            }
        },
    );
    app.run()?;
    timer.stop();
    drop(tray);
    let destination = runtime.block_on(protocol)??;
    if phase.load(Ordering::SeqCst) != 3 || !stopped.load(Ordering::SeqCst) {
        return Err("Native tray hide/activate/quit lifecycle did not complete".into());
    }
    runtime.block_on(async {
        let bus = zbus::Proxy::new(
            &connection,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await?;
        for _ in 0..100 {
            let owned: bool = bus.call("NameHasOwner", &(destination.as_str(),)).await?;
            if !owned {
                return Ok::<_, Box<dyn std::error::Error>>(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Err("Native tray service remained registered after drop".into())
    })?;
    println!(
        "PASS: real native SNI registration, icon/menu properties, close-to-tray keepalive, D-Bus Activate restores the virtual window, quit and deregistration; private Docker desktop only"
    );
    Ok(())
}
