//! Native Wayland file drops for winit 0.30, whose Wayland backend does not emit
//! DroppedFile. Only our objects/queue are managed here; winit owns socket reads.
//! No second connection, host clipboard polling, or X11 fallback is involved.
use crate::OrbitChat;
use orbitchat::diagnostics::{self, Value};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use slint::{
    ComponentHandle, Timer, TimerMode,
    winit_030::{WinitWindowAccessor, winit},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{self, Read},
    os::{fd::AsFd, unix::net::UnixStream},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    backend::{Backend, ObjectId},
    protocol::{
        wl_data_device, wl_data_device_manager, wl_data_offer, wl_registry, wl_seat, wl_surface,
    },
};

const URI_MIME: &str = "text/uri-list";
// These bound untrusted path-list metadata, never the uploaded file's bytes.
const MAX_URI_BYTES: usize = 1024 * 1024;
const MAX_FILES: usize = 256;
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Destination {
    session: String,
    scope: String,
    server: String,
    allowed: bool,
}
impl Destination {
    fn read(app: &OrbitChat) -> Self {
        Self {
            session: app.get_session_key().to_string(),
            scope: app.get_scope_id().to_string(),
            server: app.get_server_id().to_string(),
            allowed: super::drop_allowed(app),
        }
    }
}

struct Offer {
    proxy: wl_data_offer::WlDataOffer,
    uri_list: bool,
    copy: bool,
}
struct Hover {
    id: u32,
    serial: u32,
    destination: Destination,
}
struct Pending {
    offer: Offer,
    input: UnixStream,
    bytes: Vec<u8>,
    destination: Destination,
    started: Instant,
}
struct Seat {
    name: u32,
    proxy: wl_seat::WlSeat,
    device: Option<wl_data_device::WlDataDevice>,
}
#[derive(Default)]
struct State {
    surface: u32,
    manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    seats: Vec<Seat>,
    offers: HashMap<u32, Offer>,
    hover: Option<Hover>,
    pending: Option<Pending>,
    destination: Destination,
    failure: Option<&'static str>,
}

impl State {
    fn devices(&mut self, qh: &QueueHandle<Self>) {
        if let Some(manager) = &self.manager {
            for seat in &mut self.seats {
                if seat.device.is_none() {
                    seat.device = Some(manager.get_data_device(&seat.proxy, qh, ()));
                }
            }
        }
    }
    fn leave(&mut self) {
        if let Some(hover) = self.hover.take()
            && let Some(offer) = self.offers.remove(&hover.id)
        {
            offer.proxy.destroy();
        }
    }
    fn hover_allowed(&self) -> bool {
        self.hover.as_ref().is_some_and(|hover| {
            hover.destination.allowed
                && hover.destination == self.destination
                && self
                    .offers
                    .get(&hover.id)
                    .is_some_and(|offer| offer.uri_list)
        })
    }
    fn negotiate(&self) {
        if let Some(hover) = &self.hover
            && let Some(offer) = self.offers.get(&hover.id)
        {
            let allowed = self.hover_allowed() && self.pending.is_none();
            offer
                .proxy
                .accept(hover.serial, allowed.then(|| URI_MIME.to_owned()));
            if offer.proxy.version() >= 3 {
                let action = if allowed {
                    wl_data_device_manager::DndAction::Copy
                } else {
                    wl_data_device_manager::DndAction::empty()
                };
                offer.proxy.set_actions(action, action);
            }
        }
    }
    fn begin_drop(&mut self) {
        if !self.hover_allowed() || self.pending.is_some() {
            self.leave();
            return;
        }
        let Some(hover) = self.hover.take() else {
            return;
        };
        let Some(offer) = self.offers.remove(&hover.id) else {
            return;
        };
        match UnixStream::pair().and_then(|(input, output)| {
            input.set_nonblocking(true)?;
            Ok((input, output))
        }) {
            Ok((input, output)) => {
                offer.proxy.receive(URI_MIME.into(), output.as_fd());
                self.pending = Some(Pending {
                    offer,
                    input,
                    bytes: Vec::new(),
                    destination: hover.destination,
                    started: Instant::now(),
                });
            }
            Err(_) => {
                offer.proxy.destroy();
                self.failure = Some("drop_pipe_unavailable");
            }
        }
    }
    fn poll(&mut self) -> Option<Result<Vec<PathBuf>, &'static str>> {
        let pending = self.pending.as_mut()?;
        let result = if pending.destination != self.destination || !self.destination.allowed {
            Some(Err("drop_destination_changed"))
        } else if pending.started.elapsed() > TRANSFER_TIMEOUT {
            Some(Err("drop_transfer_timeout"))
        } else {
            let mut buffer = [0_u8; 8192];
            let mut result = None;
            // Bounded per-tick work keeps native events/scrolling responsive.
            for _ in 0..16 {
                match pending.input.read(&mut buffer) {
                    Ok(0) => {
                        result = Some(parse_uri_list(&pending.bytes));
                        break;
                    }
                    Ok(count) if pending.bytes.len() + count <= MAX_URI_BYTES => {
                        pending.bytes.extend_from_slice(&buffer[..count])
                    }
                    Ok(_) => {
                        result = Some(Err("drop_path_list_too_large"));
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => {
                        result = Some(Err("drop_transfer_failed"));
                        break;
                    }
                }
            }
            result
        };
        if let Some(result) = result {
            let pending = self.pending.take().expect("pending transfer exists");
            // finish is illegal without a negotiated action, and for v1/v2.
            if result.is_ok() && pending.offer.copy && pending.offer.proxy.version() >= 3 {
                pending.offer.proxy.finish();
            }
            pending.offer.proxy.destroy();
            Some(result)
        } else {
            None
        }
    }
    fn cleanup(&mut self) {
        self.leave();
        if let Some(pending) = self.pending.take() {
            pending.offer.proxy.destroy();
        }
        for (_, offer) in self.offers.drain() {
            offer.proxy.destroy();
        }
        for seat in self.seats.drain(..) {
            release_seat(seat);
        }
    }
}

fn release_seat(seat: Seat) {
    if let Some(device) = seat.device
        && device.version() >= 2
    {
        device.release();
    }
    if seat.proxy.version() >= 5 {
        seat.proxy.release();
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == "wl_data_device_manager" && state.manager.is_none() => {
                state.manager = Some(registry.bind(name, version.min(3), qh, ()));
                state.devices(qh);
            }
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == "wl_seat" && state.seats.len() < 8 => {
                state.seats.push(Seat {
                    name,
                    proxy: registry.bind(name, version.min(5), qh, ()),
                    device: None,
                });
                state.devices(qh);
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(index) = state.seats.iter().position(|seat| seat.name == name) {
                    release_seat(state.seats.remove(index));
                    state.leave();
                }
            }
            _ => {}
        }
    }
}
impl Dispatch<wl_data_device::WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { id } => {
                if state.offers.len() < 64 {
                    state.offers.insert(
                        id.id().protocol_id(),
                        Offer {
                            proxy: id,
                            uri_list: false,
                            copy: false,
                        },
                    );
                } else {
                    id.destroy();
                }
            }
            wl_data_device::Event::Enter {
                serial,
                surface,
                id,
                ..
            } => {
                state.leave();
                if surface.id().protocol_id() == state.surface {
                    if let Some(offer) = id {
                        state.hover = Some(Hover {
                            id: offer.id().protocol_id(),
                            serial,
                            destination: state.destination.clone(),
                        });
                        state.negotiate();
                    }
                } else if let Some(offer) = id
                    && let Some(offer) = state.offers.remove(&offer.id().protocol_id())
                {
                    offer.proxy.destroy();
                }
            }
            wl_data_device::Event::Motion { .. } => state.negotiate(),
            wl_data_device::Event::Drop => state.begin_drop(),
            wl_data_device::Event::Leave => state.leave(),
            // Clipboard belongs to Slint. Discard our duplicate offer without
            // reading it, accepting it, or changing the selection.
            wl_data_device::Event::Selection { id: Some(id) } => {
                if let Some(offer) = state.offers.remove(&id.id().protocol_id()) {
                    offer.proxy.destroy();
                }
            }
            _ => {}
        }
    }
    wayland_client::event_created_child!(State, wl_data_device::WlDataDevice, [0 => (wl_data_offer::WlDataOffer, ())]);
}
impl Dispatch<wl_data_offer::WlDataOffer, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        let offer = state.offers.get_mut(&id).or_else(|| {
            state
                .pending
                .as_mut()
                .filter(|pending| pending.offer.proxy.id().protocol_id() == id)
                .map(|pending| &mut pending.offer)
        });
        if let Some(offer) = offer {
            match event {
                wl_data_offer::Event::Offer { mime_type } if mime_type == URI_MIME => {
                    offer.uri_list = true
                }
                wl_data_offer::Event::Action { dnd_action } => {
                    offer.copy = matches!(dnd_action, WEnum::Value(action) if action == wl_data_device_manager::DndAction::Copy)
                }
                _ => {}
            }
        }
    }
}
wayland_client::delegate_noop!(State: ignore wl_seat::WlSeat);
wayland_client::delegate_noop!(State: ignore wl_data_device_manager::WlDataDeviceManager);

struct Bridge {
    queue: EventQueue<State>,
    state: State,
    connection: Connection,
    // Must outlive guest backend/queue/proxies above: the raw display belongs
    // to this retained winit window. Rust drops fields in declaration order.
    _window: Arc<winit::window::Window>,
}
impl Bridge {
    fn new(window: Arc<winit::window::Window>) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(surface) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: this is a live libwayland display obtained from winit; _window
        // retains its owner until every guest object/backend is destroyed. We
        // never take ownership of winit objects or read/disconnect its socket.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        // SAFETY: same window's live wl_surface; borrowed only for its object ID.
        let surface = unsafe {
            ObjectId::from_ptr(
                wl_surface::WlSurface::interface(),
                surface.surface.as_ptr().cast(),
            )
        }
        .ok()?;
        let queue = connection.new_event_queue::<State>();
        connection.display().get_registry(&queue.handle(), ());
        connection.flush().ok()?;
        diagnostics::record("wayland_drop_attached", &[]);
        Some(Self {
            queue,
            state: State {
                surface: surface.protocol_id(),
                ..Default::default()
            },
            connection,
            _window: window,
        })
    }
    fn tick(&mut self, app: &OrbitChat) -> Result<(), ()> {
        let destination = Destination::read(app);
        let changed = destination != self.state.destination;
        self.state.destination = destination;
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(|_| ())?;
        if changed {
            self.state.negotiate();
        }
        app.set_drop_hover(self.state.hover_allowed());
        if let Some(result) = self.state.poll() {
            match result {
                Ok(paths) => {
                    diagnostics::record(
                        "wayland_files_dropped",
                        &[("count", Value::Count(paths.len() as u64))],
                    );
                    for path in paths {
                        if let Some(path) = path.to_str() {
                            app.invoke_dropped_file(path.into());
                        }
                    }
                }
                Err("drop_destination_changed") => diagnostics::record(
                    "wayland_drop_cancelled",
                    &[("reason", Value::Code("destination_changed"))],
                ),
                Err(reason) => self.state.failure = Some(reason),
            }
        }
        if let Some(reason) = self.state.failure.take() {
            diagnostics::record("wayland_drop_failed", &[("reason", Value::Code(reason))]);
            app.set_error(
                "The dropped files could not be read. Try again or use Attach file.".into(),
            );
        }
        match self.connection.flush() {
            Ok(()) => Ok(()),
            Err(wayland_client::backend::WaylandError::Io(error))
                if error.kind() == io::ErrorKind::WouldBlock =>
            {
                Ok(())
            }
            Err(_) => Err(()),
        }
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.state.cleanup();
        let _ = self.connection.flush();
    }
}

#[derive(Default)]
struct Inner {
    bridge: Option<Bridge>,
    starting: bool,
    unsupported: bool,
}
pub(super) struct Binding {
    inner: Rc<RefCell<Inner>>,
    _timer: Timer,
}
impl Binding {
    pub(super) fn new(app: &OrbitChat) -> Self {
        let inner = Rc::new(RefCell::new(Inner::default()));
        let timer = Timer::default();
        let state = Rc::downgrade(&inner);
        let weak = app.as_weak();
        timer.start(TimerMode::Repeated, Duration::from_millis(25), move || {
            if let (Some(state), Some(app)) = (state.upgrade(), weak.upgrade()) {
                let mut state = state.borrow_mut();
                if !app.window().is_visible() {
                    state.bridge = None;
                    app.set_drop_hover(false);
                    return;
                }
                if let Some(bridge) = state.bridge.as_mut()
                    && bridge.tick(&app).is_err()
                {
                    diagnostics::record(
                        "wayland_drop_failed",
                        &[("reason", Value::Code("connection_failure"))],
                    );
                    state.bridge = None;
                    state.unsupported = true;
                    app.set_drop_hover(false);
                }
            }
        });
        let result = Self {
            inner,
            _timer: timer,
        };
        result.start(app);
        result
    }
    fn start(&self, app: &OrbitChat) {
        {
            let mut state = self.inner.borrow_mut();
            if state.starting || state.unsupported || state.bridge.is_some() {
                return;
            }
            state.starting = true;
        }
        let inner = Rc::downgrade(&self.inner);
        let weak = app.as_weak();
        let _ = slint::spawn_local(async move {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let window = app.window().winit_window().await;
            if let Some(inner) = inner.upgrade() {
                let mut state = inner.borrow_mut();
                state.starting = false;
                state.bridge = window.ok().and_then(Bridge::new);
                state.unsupported = state.bridge.is_none();
            }
        });
    }
    pub(super) fn window_event(&self, app: &OrbitChat, event: &winit::event::WindowEvent) {
        if matches!(
            event,
            winit::event::WindowEvent::CloseRequested | winit::event::WindowEvent::Destroyed
        ) {
            // Release the retained winit window before Slint hides/closes it.
            self.inner.borrow_mut().bridge = None;
            app.set_drop_hover(false);
        } else if app.window().is_visible() {
            self.start(app);
        }
    }
}

fn parse_uri_list(bytes: &[u8]) -> Result<Vec<PathBuf>, &'static str> {
    if bytes.len() > MAX_URI_BYTES {
        return Err("drop_path_list_too_large");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "drop_invalid_uri_list")?;
    let mut paths = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let url = url::Url::parse(line).map_err(|_| "drop_invalid_uri_list")?;
        if url.scheme() != "file"
            || !matches!(url.host_str(), None | Some("") | Some("localhost"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("drop_nonlocal_uri");
        }
        let path = url.to_file_path().map_err(|_| "drop_invalid_uri_list")?;
        if !path.is_absolute() || path.to_str().is_none_or(|path| path.contains('\0')) {
            return Err("drop_invalid_uri_list");
        }
        if !paths.contains(&path) {
            paths.push(path);
        }
        if paths.len() > MAX_FILES {
            return Err("drop_too_many_paths");
        }
    }
    if paths.is_empty() {
        Err("drop_no_local_files")
    } else {
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    use wayland_client::protocol::wl_compositor;

    #[derive(Default)]
    struct WindowOwner {
        surface: Option<wl_surface::WlSurface>,
    }
    impl Dispatch<wl_registry::WlRegistry, ()> for WindowOwner {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
                && interface == "wl_compositor"
            {
                let compositor: wl_compositor::WlCompositor =
                    registry.bind(name, version.min(4), qh, ());
                state.surface = Some(compositor.create_surface(qh, ()));
            }
        }
    }
    wayland_client::delegate_noop!(WindowOwner: ignore wl_compositor::WlCompositor);
    wayland_client::delegate_noop!(WindowOwner: ignore wl_surface::WlSurface);

    /// Real libwayland foreign-display queues and SCM_RIGHTS, using a fresh
    /// Unix socket fixture only. No env display or physical compositor is opened.
    #[test]
    fn native_guest_queue_delivers_drop_and_cancels_changed_destination() {
        for scenario in ["deliver", "switch"] {
            let directory = tempfile::tempdir().unwrap();
            let socket = directory.path().join("compositor");
            let mut server = Command::new("python3")
                .arg("-c")
                .arg(include_str!("wayland_drop_fixture.py"))
                .arg(&socket)
                .arg(scenario)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("python3 is required by the isolated Wayland protocol fixture");
            let mut output = BufReader::new(server.stdout.take().unwrap());
            let mut ready = String::new();
            output.read_line(&mut ready).unwrap();
            assert_eq!(ready.trim(), "READY");
            let owner = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
            let mut owner_queue = owner.new_event_queue::<WindowOwner>();
            let mut window = WindowOwner::default();
            owner.display().get_registry(&owner_queue.handle(), ());
            owner_queue.roundtrip(&mut window).unwrap();
            owner_queue.roundtrip(&mut window).unwrap();
            let surface = window.surface.as_ref().unwrap().id().protocol_id();
            // SAFETY: owner is retained past every guest object/queue below.
            let guest = Connection::from_backend(unsafe {
                Backend::from_foreign_display(owner.backend().display_ptr())
            });
            let mut queue = guest.new_event_queue::<State>();
            let destination = Destination {
                session: "fixture-account".into(),
                scope: "fixture-chat".into(),
                allowed: true,
                ..Default::default()
            };
            let mut state = State {
                surface,
                destination,
                ..Default::default()
            };
            guest.display().get_registry(&queue.handle(), ());
            let mut result = None;
            for _ in 0..30 {
                guest.flush().unwrap();
                // Models winit reading its display; guest only dispatches its
                // own pending queue and never competes for blocking reads.
                owner_queue.roundtrip(&mut window).unwrap();
                queue.dispatch_pending(&mut state).unwrap();
                if state.pending.is_some() {
                    guest.flush().unwrap();
                    owner_queue.roundtrip(&mut window).unwrap();
                    queue.dispatch_pending(&mut state).unwrap();
                    if scenario == "switch" {
                        state.destination.session = "another-account".into();
                    }
                    if let Some(value) = state.poll() {
                        result = Some(value);
                        break;
                    }
                }
            }
            if scenario == "deliver" {
                assert_eq!(
                    result.unwrap().unwrap(),
                    vec![PathBuf::from("/tmp/OrbitChat fixture.mp4")]
                );
            } else {
                assert_eq!(result.unwrap(), Err("drop_destination_changed"));
            }
            state.cleanup();
            guest.flush().unwrap();
            drop(state);
            drop(queue);
            drop(guest);
            // Dropping the guest must not disconnect the window owner's display.
            owner_queue.roundtrip(&mut window).unwrap();
            window.surface.take().unwrap().destroy();
            owner.flush().unwrap();
            drop(window);
            drop(owner_queue);
            drop(owner);
            let mut report = String::new();
            output.read_to_string(&mut report).unwrap();
            let result = server.wait_with_output().unwrap();
            assert!(
                result.status.success(),
                "isolated protocol fixture failed: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert!(report.contains("\"protocol\": \"PASS\""));
        }
    }
    #[test]
    fn uri_list_accepts_local_percent_encoded_paths_and_bounds_metadata() {
        assert_eq!(parse_uri_list(b"# comment\r\nfile:///tmp/a%20b.mp4\r\nfile://localhost/tmp/%C5%BC.txt\nfile:///tmp/a%20b.mp4\n").unwrap(), vec![PathBuf::from("/tmp/a b.mp4"), PathBuf::from("/tmp/ż.txt")]);
        for bytes in [
            b"https://example.test/a".as_slice(),
            b"file://otherhost/tmp/a",
            b"file:///tmp/a?token=private",
            b"file:///tmp/%00",
            b"# no files",
            &[0xff],
        ] {
            assert!(parse_uri_list(bytes).is_err());
        }
        assert!(parse_uri_list(&vec![b'x'; MAX_URI_BYTES + 1]).is_err());
        let many = (0..=MAX_FILES)
            .map(|i| format!("file:///tmp/{i}\n"))
            .collect::<String>();
        assert_eq!(parse_uri_list(many.as_bytes()), Err("drop_too_many_paths"));
    }
    #[test]
    fn destination_changes_invalidate_pending_drop() {
        let original = Destination {
            session: "one".into(),
            scope: "chat".into(),
            allowed: true,
            ..Default::default()
        };
        assert_ne!(
            original,
            Destination {
                session: "two".into(),
                ..original.clone()
            }
        );
        assert_ne!(
            original,
            Destination {
                scope: "other".into(),
                ..original.clone()
            }
        );
        assert_ne!(
            original,
            Destination {
                allowed: false,
                ..original.clone()
            }
        );
    }
}
