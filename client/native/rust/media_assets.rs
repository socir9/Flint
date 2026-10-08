//! Account/view-scoped authenticated media bodies shared by poster and playback.
//! Only immutable, digest-verified bytes are retained; every retained-body reuse
//! reauthorizes through the same upload metadata authorization as content GET.
use orbitchat::network::{api::ApiClient, models::Upload};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

// Per-preview allocation bound, not an upload/download file-size policy.
const RAM_BODY_LIMIT: usize = 100 * 1024 * 1024;
const DISK_REQUIRED: &str = "media_disk_required: Open this file using disk-backed playback";
const MEMORY_LIMIT: usize = 128 * 1024 * 1024;
const ENTRY_LIMIT: usize = 8;
const CACHE_TTL: Duration = Duration::from_secs(60);
const PREEMPTED: &str = "media_preempted: Foreground playback has priority; preview may be retried";
type Progress = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;
type BodyResult = Result<Arc<Vec<u8>>, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
    Preview,
    Playback,
}

#[derive(Clone)]
pub(crate) struct MediaAssets {
    inner: Arc<Inner>,
}

struct Inner {
    api: Arc<ApiClient>,
    state: Mutex<AssetState>,
    previews: Arc<Semaphore>,
    foreground: Arc<Semaphore>,
    changed: Notify,
    expiry_started: AtomicBool,
    foreground_demand: AtomicUsize,
}

struct AssetState {
    epoch: u64,
    generation: u64,
    token: CancellationToken,
    next_flight: u64,
    entries: HashMap<Uuid, Entry>,
    // Reset cancels old workers immediately, but their reservations stay counted
    // until the worker has actually dropped its body/cached candidate.
    retired: HashMap<u64, usize>,
    // A cache entry is only one owner. Weak reservations follow the allocation
    // through decoders, evicted/reset caches and completed-flight watch results.
    live: HashMap<usize, LiveBody>,
}

enum Entry {
    Pending {
        flight: Arc<Flight>,
        reserved: usize,
        retained: bool,
    },
    Cached(Cached),
}

struct LiveBody {
    bytes: Weak<Vec<u8>>,
    reserved: usize,
}

#[derive(Clone)]
struct Cached {
    bytes: Arc<Vec<u8>>,
    checksum: String,
    used: Instant,
}

#[derive(Clone)]
struct Snapshot {
    received: u64,
    total: Option<u64>,
    result: Option<BodyResult>,
}

struct Flight {
    serial: u64,
    epoch: u64,
    generation: u64,
    cancel: CancellationToken,
    view: CancellationToken,
    session: CancellationToken,
    playback: AtomicBool,
    preempted: AtomicBool,
    terminal_error: Mutex<Option<String>>,
    promoted: Notify,
    waiters: AtomicUsize,
    updates: watch::Sender<Snapshot>,
    limit: usize,
}

struct Waiter(Arc<Flight>);
impl Drop for Waiter {
    fn drop(&mut self) {
        if self.0.waiters.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.cancel.cancel();
        }
    }
}

struct ForegroundDemand(Arc<Inner>);
impl Drop for ForegroundDemand {
    fn drop(&mut self) {
        self.0.foreground_demand.fetch_sub(1, Ordering::SeqCst);
        self.0.changed.notify_waiters();
        self.0.changed.notify_one();
    }
}

impl Flight {
    fn failed(&self, error: String) -> String {
        *self.terminal_error.lock().unwrap() = Some(error.clone());
        error
    }
}

impl AssetState {
    fn reset(&mut self, epoch: u64) {
        self.token.cancel();
        for entry in self.entries.values() {
            if let Entry::Pending {
                flight, reserved, ..
            } = entry
            {
                flight.cancel.cancel();
                if *reserved != 0 {
                    self.retired.insert(flight.serial, *reserved);
                }
            }
        }
        self.entries.clear();
        self.prune_live();
        self.epoch = epoch;
        self.generation = self.generation.wrapping_add(1);
        self.token = CancellationToken::new();
    }

    fn reserved_bytes(&self) -> usize {
        self.live.values().map(|body| body.reserved).sum::<usize>()
            + self.retired.values().sum::<usize>()
            + self
                .entries
                .values()
                .map(|entry| match entry {
                    Entry::Pending { reserved, .. } => *reserved,
                    Entry::Cached(_) => 0,
                })
                .sum::<usize>()
    }

    fn allocation_count(&self) -> usize {
        self.live.len()
            + self.retired.len()
            + self
                .entries
                .values()
                .filter(|entry| {
                    matches!(
                        entry,
                        Entry::Pending {
                            retained: false,
                            ..
                        }
                    )
                })
                .count()
    }

    fn prune_live(&mut self) {
        self.live.retain(|_, body| body.bytes.strong_count() != 0);
    }

    fn expire(&mut self) {
        self.entries.retain(
            |_, entry| !matches!(entry, Entry::Cached(cache) if cache.used.elapsed() >= CACHE_TTL),
        );
        self.prune_live();
    }

    fn evict_cache(&mut self) -> bool {
        let oldest = self
            .entries
            .iter()
            .filter_map(|(id, entry)| match entry {
                Entry::Cached(cache) => Some((*id, cache.used)),
                _ => None,
            })
            .min_by_key(|(_, used)| *used)
            .map(|(id, _)| id);
        let evicted = oldest.is_some_and(|id| self.entries.remove(&id).is_some());
        self.prune_live();
        evicted
    }

    fn cancel_preview(&self, except: Option<u64>) -> bool {
        if let Some(flight) = self
            .entries
            .values()
            .filter_map(|entry| match entry {
                Entry::Pending { flight, .. }
                    if Some(flight.serial) != except
                        && !flight.playback.load(Ordering::SeqCst)
                        && !flight.cancel.is_cancelled() =>
                {
                    Some(flight)
                }
                _ => None,
            })
            .min_by_key(|flight| flight.serial)
        {
            flight.preempted.store(true, Ordering::SeqCst);
            flight.cancel.cancel();
            true
        } else {
            false
        }
    }
}

impl MediaAssets {
    pub(crate) fn new(api: Arc<ApiClient>) -> Self {
        let epoch = api.epoch();
        Self {
            inner: Arc::new(Inner {
                api,
                state: Mutex::new(AssetState {
                    epoch,
                    generation: 0,
                    token: CancellationToken::new(),
                    next_flight: 0,
                    entries: HashMap::new(),
                    retired: HashMap::new(),
                    live: HashMap::new(),
                }),
                previews: Arc::new(Semaphore::new(2)),
                foreground: Arc::new(Semaphore::new(1)),
                changed: Notify::new(),
                expiry_started: AtomicBool::new(false),
                foreground_demand: AtomicUsize::new(0),
            }),
        }
    }

    pub(crate) fn reset(&self) {
        self.inner
            .state
            .lock()
            .unwrap()
            .reset(self.inner.api.epoch());
        self.inner.changed.notify_waiters();
        self.inner.changed.notify_one();
    }

    pub(crate) fn generation(&self) -> u64 {
        let mut state = self.inner.state.lock().unwrap();
        self.inner.synchronize(&mut state);
        state.generation
    }

    pub(crate) fn token(&self) -> CancellationToken {
        let mut state = self.inner.state.lock().unwrap();
        self.inner.synchronize(&mut state);
        state.token.clone()
    }

    /// A bounded poster retry can wait for clicked loads, including loads still
    /// waiting for memory/entry capacity. It never retries any failure itself.
    pub(crate) async fn wait_for_foreground(
        &self,
        cancel: CancellationToken,
    ) -> Result<(), String> {
        let epoch = self.inner.api.epoch();
        let session = self.inner.api.cancel_token().await;
        let view = self.token();
        loop {
            let notified = self.inner.changed.notified();
            if cancel.is_cancelled()
                || session.is_cancelled()
                || view.is_cancelled()
                || self.inner.api.epoch() != epoch
            {
                return Err(cancelled());
            }
            if self.inner.foreground_demand.load(Ordering::SeqCst) == 0 {
                return Ok(());
            }
            tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(cancelled()),
                _ = session.cancelled() => return Err(cancelled()),
                _ = view.cancelled() => return Err(cancelled()),
                _ = notified => {},
            }
        }
    }

    pub(crate) async fn load(
        &self,
        id: Uuid,
        priority: Priority,
        cancel: CancellationToken,
        progress: Progress,
    ) -> BodyResult {
        self.load_with_limit(id, priority, RAM_BODY_LIMIT, cancel, progress)
            .await
    }

    pub(crate) async fn load_with_limit(
        &self,
        id: Uuid,
        priority: Priority,
        limit: usize,
        cancel: CancellationToken,
        progress: Progress,
    ) -> BodyResult {
        self.inner.start_expiry();
        let _foreground = if priority == Priority::Playback {
            self.inner.foreground_demand.fetch_add(1, Ordering::SeqCst);
            Some(ForegroundDemand(self.inner.clone()))
        } else {
            None
        };
        let limit = limit.min(RAM_BODY_LIMIT);
        let epoch = self.inner.api.epoch();
        let session = self.inner.api.cancel_token().await;
        let view = self.token();
        let flight = loop {
            if cancel.is_cancelled()
                || session.is_cancelled()
                || view.is_cancelled()
                || self.inner.api.epoch() != epoch
            {
                return Err(cancelled());
            }
            let notified = self.inner.changed.notified();
            let ready = {
                let mut state = self.inner.state.lock().unwrap();
                self.inner.synchronize(&mut state);
                state.expire();
                match state.entries.get(&id) {
                    Some(Entry::Pending { flight, .. }) if !flight.cancel.is_cancelled() => {
                        let flight = flight.clone();
                        flight.waiters.fetch_add(1, Ordering::SeqCst);
                        if priority == Priority::Playback {
                            flight.playback.store(true, Ordering::SeqCst);
                            flight.promoted.notify_one();
                        }
                        Some((flight, None))
                    }
                    Some(Entry::Pending { .. }) => None,
                    _ => {
                        let extra = usize::from(!state.entries.contains_key(&id));
                        while state.allocation_count() + extra > ENTRY_LIMIT && state.evict_cache()
                        {
                        }
                        if state.allocation_count() + extra > ENTRY_LIMIT {
                            if priority == Priority::Playback {
                                state.cancel_preview(None);
                            }
                            None
                        } else {
                            let candidate = match state.entries.remove(&id) {
                                Some(Entry::Cached(cache)) => Some(cache),
                                _ => None,
                            };
                            let retained = candidate.is_some();
                            let (updates, _) = watch::channel(Snapshot {
                                received: 0,
                                total: None,
                                result: None,
                            });
                            let serial = state.next_flight;
                            state.next_flight = state.next_flight.wrapping_add(1);
                            let flight = Arc::new(Flight {
                                serial,
                                epoch,
                                generation: state.generation,
                                cancel: state.token.child_token(),
                                view: state.token.clone(),
                                session: session.clone(),
                                playback: AtomicBool::new(priority == Priority::Playback),
                                preempted: AtomicBool::new(false),
                                terminal_error: Mutex::new(None),
                                promoted: Notify::new(),
                                waiters: AtomicUsize::new(1),
                                updates,
                                limit,
                            });
                            state.entries.insert(
                                id,
                                Entry::Pending {
                                    flight: flight.clone(),
                                    reserved: 0,
                                    retained,
                                },
                            );
                            Some((flight, Some(candidate)))
                        }
                    }
                }
            };
            if let Some((flight, start)) = ready {
                if let Some(candidate) = start {
                    let inner = self.inner.clone();
                    let worker = flight.clone();
                    tokio::spawn(async move {
                        inner.run(id, worker, candidate).await;
                    });
                }
                break flight;
            }
            tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(cancelled()),
                _ = session.cancelled() => return Err(cancelled()),
                _ = view.cancelled() => return Err(cancelled()),
                _ = notified => {},
            }
        };
        let _waiter = Waiter(flight.clone());
        let mut receiver = flight.updates.subscribe();
        let mut previous = None;
        loop {
            if cancel.is_cancelled() {
                return Err(cancelled());
            }
            if !self.inner.current(&flight) {
                return Err(self.inner.cancellation_error(&flight));
            }
            let snapshot = receiver.borrow_and_update().clone();
            let observation = (snapshot.received, snapshot.total);
            if previous != Some(observation) {
                progress(snapshot.received, snapshot.total);
                previous = Some(observation);
            }
            if let Some(result) = snapshot.result {
                return result.and_then(|bytes| {
                    if bytes.len() > limit {
                        Err("Media exceeds the size limit".into())
                    } else {
                        Ok(bytes)
                    }
                });
            }
            tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(cancelled()),
                _ = flight.cancel.cancelled() => return Err(self.inner.cancellation_error(&flight)),
                _ = flight.session.cancelled() => return Err(cancelled()),
                _ = flight.view.cancelled() => return Err(cancelled()),
                result = receiver.changed() => { result.map_err(|_| cancelled())?; },
            }
        }
    }
}

impl Inner {
    fn start_expiry(self: &Arc<Self>) {
        if self.expiry_started.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        // One weakly owned timer releases expired bodies even in an idle view;
        // no per-file timer or persistent cache survives the manager's lifetime.
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let Some(inner) = weak.upgrade() else {
                    break;
                };
                {
                    let mut state = inner.state.lock().unwrap();
                    inner.synchronize(&mut state);
                    state.expire();
                }
                // Dropping an externally held Arc has no notification hook.
                // Wake bounded waiters on every sweep, including when another
                // loader already pruned the weak reservation before this tick.
                inner.changed.notify_waiters();
                inner.changed.notify_one();
            }
        });
    }

    fn synchronize(&self, state: &mut AssetState) {
        let epoch = self.api.epoch();
        if state.epoch != epoch {
            state.reset(epoch);
        }
    }

    fn current(&self, flight: &Flight) -> bool {
        if flight.cancel.is_cancelled()
            || flight.view.is_cancelled()
            || flight.session.is_cancelled()
            || flight.epoch != self.api.epoch()
        {
            return false;
        }
        let state = self.state.lock().unwrap();
        state.epoch == flight.epoch && state.generation == flight.generation
    }

    fn cancellation_error(&self, flight: &Flight) -> String {
        if flight.view.is_cancelled()
            || flight.session.is_cancelled()
            || flight.epoch != self.api.epoch()
        {
            return cancelled();
        }
        if let Some(error) = flight.terminal_error.lock().unwrap().clone() {
            return error;
        }
        if flight.preempted.load(Ordering::SeqCst) {
            PREEMPTED.into()
        } else {
            cancelled()
        }
    }

    async fn slot(&self, flight: &Flight) -> Result<OwnedSemaphorePermit, String> {
        loop {
            if flight.playback.load(Ordering::SeqCst) {
                return self
                    .foreground
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| cancelled());
            }
            tokio::select! {
                biased;
                _ = flight.promoted.notified() => {},
                permit = self.previews.clone().acquire_owned() => return permit.map_err(|_| cancelled()),
            }
        }
    }

    async fn reserve(&self, id: Uuid, flight: &Flight, size: usize) -> Result<(), String> {
        loop {
            if !self.current(flight) {
                return Err(self.cancellation_error(flight));
            }
            let notified = self.changed.notified();
            {
                let mut state = self.state.lock().unwrap();
                state.prune_live();
                let old = match state.entries.get(&id) {
                    Some(Entry::Pending {
                        flight: registered,
                        reserved,
                        ..
                    }) if registered.serial == flight.serial => *reserved,
                    _ => return Err(cancelled()),
                };
                while state
                    .reserved_bytes()
                    .saturating_sub(old)
                    .saturating_add(size)
                    > MEMORY_LIMIT
                    && state.evict_cache()
                {}
                if state
                    .reserved_bytes()
                    .saturating_sub(old)
                    .saturating_add(size)
                    <= MEMORY_LIMIT
                {
                    if let Some(Entry::Pending { reserved, .. }) = state.entries.get_mut(&id) {
                        *reserved = size;
                    }
                    return Ok(());
                }
                if flight.playback.load(Ordering::SeqCst) {
                    state.cancel_preview(Some(flight.serial));
                }
            }
            tokio::select! {
                biased;
                _ = flight.cancel.cancelled() => return Err(self.cancellation_error(flight)),
                _ = flight.session.cancelled() => return Err(cancelled()),
                _ = flight.promoted.notified() => {},
                _ = notified => {},
            }
        }
    }

    async fn run(self: Arc<Self>, id: Uuid, flight: Arc<Flight>, candidate: Option<Cached>) {
        let operation = self.fetch(id, flight.clone(), candidate);
        let result = tokio::select! {
            biased;
            _ = flight.cancel.cancelled() => Err(self.cancellation_error(&flight)),
            _ = flight.session.cancelled() => Err(cancelled()),
            _ = flight.view.cancelled() => Err(cancelled()),
            result = operation => result,
        };
        self.finish(id, &flight, result);
    }

    async fn fetch(
        self: &Arc<Self>,
        id: Uuid,
        flight: Arc<Flight>,
        candidate: Option<Cached>,
    ) -> Result<Cached, String> {
        let _slot = self.slot(&flight).await?;
        if !self.current(&flight) {
            return Err(self.cancellation_error(&flight));
        }
        let upload: Upload = self
            .api
            .get(&format!("uploads/{id}"))
            .await
            .map_err(|error| {
                if error.code == "cancelled" {
                    self.cancellation_error(&flight)
                } else {
                    flight.failed(error.to_string())
                }
            })?;
        if !self.current(&flight) {
            return Err(self.cancellation_error(&flight));
        }
        let (size, checksum) =
            metadata_identity(id, &upload, flight.limit).map_err(|error| flight.failed(error))?;
        if let Some(mut cache) = candidate {
            if cache.bytes.len() != size || cache.checksum != checksum {
                return Err(
                    flight.failed("Media metadata changed; the retained body was discarded".into())
                );
            }
            cache.used = Instant::now();
            return Ok(cache);
        }
        self.reserve(id, &flight, size).await?;
        let inner = self.clone();
        let observer = flight.clone();
        let progress = Arc::new(move |received, total| {
            if inner.current(&observer) {
                observer.updates.send_modify(|snapshot| {
                    snapshot.received = received;
                    snapshot.total = total;
                });
            }
        });
        let bytes = self
            .api
            .download_with_progress(id, size, flight.cancel.clone(), progress)
            .await
            .map_err(|error| {
                if error.code == "cancelled" {
                    self.cancellation_error(&flight)
                } else {
                    flight.failed(error.to_string())
                }
            })?;
        if !self.current(&flight) {
            return Err(self.cancellation_error(&flight));
        }
        if bytes.len() != size || format!("{:x}", Sha256::digest(&bytes)) != checksum {
            return Err(
                flight.failed("Media content does not match its authorized size/checksum".into())
            );
        }
        Ok(Cached {
            bytes: Arc::new(bytes),
            checksum,
            used: Instant::now(),
        })
    }

    fn finish(&self, id: Uuid, flight: &Flight, mut result: Result<Cached, String>) {
        let mut state = self.state.lock().unwrap();
        let current = state.epoch == flight.epoch
            && state.generation == flight.generation
            && self.api.epoch() == flight.epoch
            && !flight.cancel.is_cancelled()
            && !flight.session.is_cancelled()
            && !flight.view.is_cancelled();
        if !current {
            result = Err(self.cancellation_error(flight));
        }
        state.retired.remove(&flight.serial);
        let registered = matches!(state.entries.get(&id), Some(Entry::Pending { flight: registered, .. }) if registered.serial == flight.serial);
        if registered {
            state.entries.remove(&id);
        }
        let outcome = match result {
            Ok(cache) if registered && current => {
                let bytes = cache.bytes.clone();
                state
                    .live
                    .entry(Arc::as_ptr(&bytes) as usize)
                    .or_insert_with(|| LiveBody {
                        bytes: Arc::downgrade(&bytes),
                        reserved: bytes.capacity(),
                    });
                state.entries.insert(id, Entry::Cached(cache));
                Ok(bytes)
            }
            Ok(_) => Err(cancelled()),
            Err(error) => Err(error),
        };
        state.prune_live();
        drop(state);
        flight.updates.send_modify(|snapshot| {
            if let Ok(bytes) = &outcome {
                snapshot.received = bytes.len() as u64;
                snapshot.total = Some(bytes.len() as u64);
            }
            snapshot.result = Some(outcome);
        });
        self.changed.notify_waiters();
        self.changed.notify_one();
    }
}

fn metadata_identity(id: Uuid, upload: &Upload, limit: usize) -> Result<(usize, String), String> {
    if upload.id != id || upload.state != "ready" {
        return Err("Media is no longer ready or its identity changed".into());
    }
    let size = upload.actual_size.ok_or("Media has no valid size")?;
    let checksum = upload
        .checksum_sha256
        .as_ref()
        .filter(|checksum| {
            checksum.len() == 64 && checksum.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .ok_or_else(|| "Media has no valid SHA256 checksum".to_string())?
        .to_ascii_lowercase();
    if size > limit.min(RAM_BODY_LIMIT) as u64 {
        return Err(DISK_REQUIRED.into());
    }
    Ok((size as usize, checksum))
}

pub(crate) fn requires_disk(error: &str) -> bool {
    error == DISK_REQUIRED
}

fn cancelled() -> String {
    "The media operation was cancelled".into()
}

/// Only foreground capacity preemption is retryable; caller/account/view
/// cancellation and authorization/metadata/integrity failures are not.
pub(crate) fn was_preempted(error: &str) -> bool {
    error == PREEMPTED
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        body::{Body, Bytes},
        extract::{Path, State},
        http::{HeaderMap, StatusCode},
        response::{IntoResponse, Response},
        routing::{get, post},
    };
    use orbitchat::network::{endpoints::Endpoints, vault::MemoryVault};
    use serde_json::json;
    use std::{collections::HashMap, convert::Infallible};

    #[derive(Clone)]
    struct Object {
        bytes: Arc<Vec<u8>>,
        metadata_state: String,
        metadata_id: Option<Uuid>,
        size: Option<u64>,
        checksum: Option<String>,
        denied: bool,
        gate: Option<Arc<Notify>>,
        chunked: bool,
    }

    #[derive(Clone, Default)]
    struct Fixture {
        objects: Arc<Mutex<HashMap<Uuid, Object>>>,
        metadata: Arc<Mutex<HashMap<Uuid, usize>>>,
        content: Arc<Mutex<HashMap<Uuid, usize>>>,
        started: Arc<Notify>,
        expire_content_once: Arc<AtomicBool>,
        refreshes: Arc<AtomicUsize>,
    }

    impl Fixture {
        fn add(&self, number: u128, bytes: Vec<u8>, slow: bool) -> Uuid {
            let id = Uuid::from_u128(number);
            let checksum = format!("{:x}", Sha256::digest(&bytes));
            self.objects.lock().unwrap().insert(
                id,
                Object {
                    size: Some(bytes.len() as u64),
                    checksum: Some(checksum),
                    bytes: Arc::new(bytes),
                    metadata_state: "ready".into(),
                    metadata_id: None,
                    denied: false,
                    gate: slow.then(|| Arc::new(Notify::new())),
                    chunked: false,
                },
            );
            id
        }

        fn content_count(&self, id: Uuid) -> usize {
            self.content.lock().unwrap().get(&id).copied().unwrap_or(0)
        }

        async fn wait_started(&self, id: Uuid) {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    let notified = self.started.notified();
                    if self.content_count(id) != 0 {
                        break;
                    }
                    notified.await;
                }
            })
            .await
            .expect("content GET did not start");
        }

        fn release(&self, id: Uuid) {
            self.objects.lock().unwrap()[&id]
                .gate
                .as_ref()
                .unwrap()
                .notify_one();
        }
    }

    async fn metadata(
        Path(id): Path<Uuid>,
        State(state): State<Fixture>,
        headers: HeaderMap,
    ) -> Response {
        assert_eq!(headers["origin"], "orbitchat://app");
        assert!(!headers.contains_key("range"));
        *state.metadata.lock().unwrap().entry(id).or_default() += 1;
        state.started.notify_waiters();
        let object = state.objects.lock().unwrap()[&id].clone();
        if object.denied {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error":{"code":"denied"}})),
            )
                .into_response();
        }
        Json(json!({
            "id": object.metadata_id.unwrap_or(id), "state": object.metadata_state,
            "filename": "controlled-media.bin", "detected_content_type": "video/mp4",
            "actual_size": object.size, "checksum_sha256": object.checksum,
            "voice": null
        }))
        .into_response()
    }

    async fn content(
        Path(id): Path<Uuid>,
        State(state): State<Fixture>,
        headers: HeaderMap,
    ) -> Response {
        assert_eq!(headers["origin"], "orbitchat://app");
        assert!(!headers.contains_key("range"));
        *state.content.lock().unwrap().entry(id).or_default() += 1;
        state.started.notify_waiters();
        if state.expire_content_once.swap(false, Ordering::SeqCst) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error":{"code":"expired"}})),
            )
                .into_response();
        }
        let object = state.objects.lock().unwrap()[&id].clone();
        if let Some(gate) = object.gate {
            gate.notified().await;
        }
        if object.chunked {
            let stream = futures_util::stream::unfold(
                (object.bytes, 0usize),
                |(bytes, offset)| async move {
                    if offset == bytes.len() {
                        return None;
                    }
                    tokio::time::sleep(Duration::from_millis(110)).await;
                    let end = (offset + 8192).min(bytes.len());
                    Some((
                        Ok::<_, Infallible>(Bytes::copy_from_slice(&bytes[offset..end])),
                        (bytes, end),
                    ))
                },
            );
            return Response::builder()
                .header("content-length", object.size.unwrap().to_string())
                .body(Body::from_stream(stream))
                .unwrap();
        }
        object.bytes.as_ref().clone().into_response()
    }

    async fn refresh(State(state): State<Fixture>, headers: HeaderMap) -> Json<serde_json::Value> {
        assert_eq!(headers["origin"], "orbitchat://app");
        state.refreshes.fetch_add(1, Ordering::SeqCst);
        Json(
            json!({"access_token":"controlled-refreshed", "session":{"expires_at":"2099-01-01T00:00:00Z"}}),
        )
    }

    async fn fixture() -> (MediaAssets, Fixture, tokio::task::JoinHandle<()>) {
        let state = Fixture::default();
        let app = Router::new()
            .route("/api/v1/uploads/{id}", get(metadata))
            .route("/api/v1/uploads/{id}/content", get(content))
            .route("/api/v1/auth/refresh", post(refresh))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let api = Arc::new(
            ApiClient::new(
                Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
                Arc::new(MemoryVault::default()),
            )
            .unwrap(),
        );
        (MediaAssets::new(api), state, server)
    }

    fn load(
        assets: MediaAssets,
        id: Uuid,
        priority: Priority,
        cancel: CancellationToken,
    ) -> tokio::task::JoinHandle<Result<Arc<Vec<u8>>, String>> {
        tokio::spawn(async move { assets.load(id, priority, cancel, Arc::new(|_, _| {})).await })
    }

    // Removing flight sharing causes a second actual content GET while the first is gated.
    #[tokio::test]
    async fn simultaneous_preview_and_playback_share_one_authorized_body() {
        let (assets, state, server) = fixture().await;
        let id = state.add(1, b"shared media".to_vec(), true);
        let preview = load(
            assets.clone(),
            id,
            Priority::Preview,
            CancellationToken::new(),
        );
        state.wait_started(id).await;
        let playback = load(
            assets.clone(),
            id,
            Priority::Playback,
            CancellationToken::new(),
        );
        tokio::task::yield_now().await;
        state.release(id);
        let first = preview.await.unwrap().unwrap();
        let second = playback.await.unwrap().unwrap();
        assert_eq!(first.as_slice(), b"shared media");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(state.content_count(id), 1);
        server.abort();
    }

    // Removing cache-hit metadata authorization replays private bytes after permission revocation.
    #[tokio::test]
    async fn cache_hit_reauthorizes_and_denied_metadata_evicts_the_body() {
        let (assets, state, server) = fixture().await;
        let id = state.add(2, b"private media".to_vec(), false);
        let first = load(
            assets.clone(),
            id,
            Priority::Preview,
            CancellationToken::new(),
        )
        .await
        .unwrap()
        .unwrap();
        let started = Instant::now();
        let second = load(
            assets.clone(),
            id,
            Priority::Playback,
            CancellationToken::new(),
        )
        .await
        .unwrap()
        .unwrap();
        println!(
            "MEDIA_LOADING retained_body_reauthorization_ms={:.2} content_gets={}",
            started.elapsed().as_secs_f64() * 1000.,
            state.content_count(id)
        );
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(state.metadata.lock().unwrap()[&id], 2);
        assert_eq!(state.content_count(id), 1);
        assert_eq!(
            assets.inner.state.lock().unwrap().reserved_bytes(),
            b"private media".len(),
            "shared consumers must reserve one allocation, not one copy per Arc"
        );
        state.objects.lock().unwrap().get_mut(&id).unwrap().denied = true;
        assert!(
            load(
                assets.clone(),
                id,
                Priority::Playback,
                CancellationToken::new()
            )
            .await
            .unwrap()
            .is_err()
        );
        state.objects.lock().unwrap().get_mut(&id).unwrap().denied = false;
        load(assets, id, Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            state.content_count(id),
            2,
            "denied reuse must evict the previous buffer"
        );
        server.abort();
    }

    // A wrong identity, non-READY object, size or digest must never authorize cached bytes.
    #[tokio::test]
    async fn cache_identity_state_size_and_digest_mismatches_fail_closed() {
        for mismatch in 0..8 {
            let (assets, state, server) = fixture().await;
            let id = state.add(3, b"immutable media".to_vec(), false);
            load(
                assets.clone(),
                id,
                Priority::Preview,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .unwrap();
            {
                let mut objects = state.objects.lock().unwrap();
                let object = objects.get_mut(&id).unwrap();
                match mismatch {
                    0 => object.metadata_id = Some(Uuid::from_u128(99)),
                    1 => object.metadata_state = "deleted".into(),
                    2 => object.size = Some(1),
                    3 => object.checksum = Some("00".repeat(32)),
                    4 => object.size = None,
                    5 => object.checksum = None,
                    6 => object.checksum = Some("invalid".into()),
                    _ => object.metadata_state = "quarantined".into(),
                }
            }
            assert!(
                load(assets, id, Priority::Playback, CancellationToken::new())
                    .await
                    .unwrap()
                    .is_err()
            );
            assert_eq!(state.content_count(id), 1);
            server.abort();
        }
    }

    // Foreground may start even when both background transfer slots await controlled responses.
    #[tokio::test]
    async fn foreground_does_not_wait_behind_unrelated_preview_transfers() {
        let (assets, state, server) = fixture().await;
        let a = state.add(10, vec![1; 16], true);
        let b = state.add(11, vec![2; 16], true);
        let clicked = state.add(12, b"clicked".to_vec(), false);
        let one = load(
            assets.clone(),
            a,
            Priority::Preview,
            CancellationToken::new(),
        );
        let two = load(
            assets.clone(),
            b,
            Priority::Preview,
            CancellationToken::new(),
        );
        state.wait_started(a).await;
        state.wait_started(b).await;
        let started = Instant::now();
        let result = tokio::time::timeout(
            Duration::from_secs(3),
            load(
                assets.clone(),
                clicked,
                Priority::Playback,
                CancellationToken::new(),
            ),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        println!(
            "MEDIA_LOADING foreground_completion_ms={:.2} blocked_preview_transfers=2 content_gets={}",
            started.elapsed().as_secs_f64() * 1000.,
            state.content_count(clicked)
        );
        assert_eq!(result.as_slice(), b"clicked");
        assert!(!one.is_finished() && !two.is_finished());
        assets.reset();
        assert!(one.await.unwrap().is_err() && two.await.unwrap().is_err());
        server.abort();
    }

    // Promoting a queued same-id flight must bypass the saturated preview semaphore.
    #[tokio::test]
    async fn clicked_queued_preview_promotes_without_a_duplicate_body() {
        let (assets, state, server) = fixture().await;
        let a = state.add(20, vec![1; 16], true);
        let b = state.add(21, vec![2; 16], true);
        let clicked = state.add(22, b"promoted".to_vec(), false);
        let one = load(
            assets.clone(),
            a,
            Priority::Preview,
            CancellationToken::new(),
        );
        let two = load(
            assets.clone(),
            b,
            Priority::Preview,
            CancellationToken::new(),
        );
        state.wait_started(a).await;
        state.wait_started(b).await;
        let queued = load(
            assets.clone(),
            clicked,
            Priority::Preview,
            CancellationToken::new(),
        );
        tokio::task::yield_now().await;
        let playback = load(
            assets.clone(),
            clicked,
            Priority::Playback,
            CancellationToken::new(),
        );
        let result = tokio::time::timeout(Duration::from_secs(3), playback)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(result.as_slice(), b"promoted");
        assert_eq!(queued.await.unwrap().unwrap().as_slice(), b"promoted");
        assert_eq!(state.content_count(clicked), 1);
        assets.reset();
        let _ = (one.await, two.await);
        server.abort();
    }

    // Cancellation of one consumer cannot abort another consumer of the same transfer.
    #[tokio::test]
    async fn cancelled_waiter_detaches_and_view_reset_fences_remaining_waiters() {
        let (assets, state, server) = fixture().await;
        let id = state.add(30, b"delayed".to_vec(), true);
        let cancel = CancellationToken::new();
        let one = load(assets.clone(), id, Priority::Preview, cancel.clone());
        state.wait_started(id).await;
        let two = load(
            assets.clone(),
            id,
            Priority::Playback,
            CancellationToken::new(),
        );
        tokio::task::yield_now().await;
        cancel.cancel();
        assert!(one.await.unwrap().is_err());
        let generation = assets.generation();
        let token = assets.token();
        assets.reset();
        assert!(token.is_cancelled());
        assert_ne!(assets.generation(), generation);
        assert!(
            tokio::time::timeout(Duration::from_secs(3), two)
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        state.release(id);
        state.objects.lock().unwrap().get_mut(&id).unwrap().gate = None;
        load(assets, id, Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.content_count(id), 2);
        server.abort();
    }

    // Old account flights/cache must not cross ApiClient::invalidate even with the same upload UUID.
    #[tokio::test]
    async fn api_epoch_change_invalidates_pending_replies_and_cached_bytes() {
        let (assets, state, server) = fixture().await;
        let cached = state.add(40, b"cached account".to_vec(), false);
        let pending = state.add(41, b"pending account".to_vec(), true);
        load(
            assets.clone(),
            cached,
            Priority::Preview,
            CancellationToken::new(),
        )
        .await
        .unwrap()
        .unwrap();
        let task = load(
            assets.clone(),
            pending,
            Priority::Playback,
            CancellationToken::new(),
        );
        state.wait_started(pending).await;
        assets.inner.api.invalidate().await;
        assert!(task.await.unwrap().is_err());
        load(assets, cached, Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.content_count(cached), 2);
        server.abort();
    }

    // Progress comes from the actual body chunks and never fabricates bytes or resets backward.
    #[tokio::test]
    async fn progress_is_monotonic_actual_bytes_and_has_an_exact_final_total() {
        let (assets, state, server) = fixture().await;
        let id = state.add(50, vec![7; 32768], false);
        state.objects.lock().unwrap().get_mut(&id).unwrap().chunked = true;
        let events = Arc::new(Mutex::new(Vec::new()));
        let output = events.clone();
        assets
            .load(
                id,
                Priority::Playback,
                CancellationToken::new(),
                Arc::new(move |received, total| {
                    output.lock().unwrap().push((received, total));
                }),
            )
            .await
            .unwrap();
        let events = events.lock().unwrap();
        assert!(events.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        assert!(
            events
                .iter()
                .all(|(received, total)| *received <= 32768
                    && total.is_none_or(|size| size == 32768))
        );
        assert!(
            events
                .iter()
                .any(|(received, _)| *received > 0 && *received < 32768)
        );
        assert_eq!(events.last(), Some(&(32768, Some(32768))));
        server.abort();
    }

    // Oversized metadata cannot cause a content request; image reuse retains the lower limit.
    #[tokio::test]
    async fn file_and_caller_limits_are_enforced_before_fetch_and_on_cached_reuse() {
        let (assets, state, server) = fixture().await;
        let oversized = state.add(60, b"small".to_vec(), false);
        state
            .objects
            .lock()
            .unwrap()
            .get_mut(&oversized)
            .unwrap()
            .size = Some(100 * 1024 * 1024 + 1);
        assert!(
            load(
                assets.clone(),
                oversized,
                Priority::Playback,
                CancellationToken::new()
            )
            .await
            .unwrap()
            .is_err()
        );
        assert_eq!(state.content_count(oversized), 0);
        let bounded = state.add(61, vec![1; 32], false);
        assert!(
            assets
                .load_with_limit(
                    bounded,
                    Priority::Preview,
                    16,
                    CancellationToken::new(),
                    Arc::new(|_, _| {})
                )
                .await
                .is_err()
        );
        assert_eq!(state.content_count(bounded), 0);
        load(
            assets.clone(),
            bounded,
            Priority::Playback,
            CancellationToken::new(),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(
            assets
                .load_with_limit(
                    bounded,
                    Priority::Preview,
                    16,
                    CancellationToken::new(),
                    Arc::new(|_, _| {})
                )
                .await
                .is_err()
        );
        assert_eq!(state.content_count(bounded), 1);
        server.abort();
    }

    // Bounded retention evicts least recently used bodies instead of retaining every visited file.
    #[tokio::test]
    async fn cache_entry_limit_evicts_old_bodies_and_never_exceeds_byte_budget() {
        let (assets, state, server) = fixture().await;
        let mut ids = Vec::new();
        for number in 70..79 {
            let id = state.add(number, vec![number as u8; 16], false);
            ids.push(id);
            load(
                assets.clone(),
                id,
                Priority::Preview,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .unwrap();
            let snapshot = assets.inner.state.lock().unwrap();
            assert!(snapshot.entries.len() <= 8);
            assert!(snapshot.reserved_bytes() <= 128 * 1024 * 1024);
        }
        load(assets, ids[0], Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.content_count(ids[0]), 2);
        server.abort();
    }

    // Integrity enforcement must apply to newly fetched bodies, before they can become reusable.
    #[tokio::test]
    async fn wrong_download_digest_is_rejected_and_never_cached() {
        let (assets, state, server) = fixture().await;
        let id = state.add(80, b"original".to_vec(), false);
        state.objects.lock().unwrap().get_mut(&id).unwrap().bytes = Arc::new(b"tampered".to_vec());
        assert!(
            load(
                assets.clone(),
                id,
                Priority::Playback,
                CancellationToken::new()
            )
            .await
            .unwrap()
            .is_err()
        );
        assert!(
            load(assets, id, Priority::Playback, CancellationToken::new())
                .await
                .unwrap()
                .is_err()
        );
        assert_eq!(
            state.content_count(id),
            2,
            "an invalid digest must not create a reusable cache entry"
        );
        server.abort();
    }

    // Removing byte-budget eviction retains more than128MiB even with fewer than8 files.
    #[tokio::test]
    async fn byte_budget_evicts_large_retained_bodies_before_the_next_download() {
        let (assets, state, server) = fixture().await;
        let mut first = None;
        for number in 90..94 {
            let id = state.add(number, vec![number as u8; 33 * 1024 * 1024], false);
            first.get_or_insert(id);
            load(
                assets.clone(),
                id,
                Priority::Preview,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .unwrap();
            let snapshot = assets.inner.state.lock().unwrap();
            assert!(snapshot.reserved_bytes() <= 128 * 1024 * 1024);
            assert!(snapshot.entries.len() + snapshot.retired.len() <= 8);
        }
        let first = first.unwrap();
        load(assets, first, Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.content_count(first), 2);
        server.abort();
    }

    // Expired buffers cannot extend retention indefinitely without a fresh full-body authorization.
    #[tokio::test]
    async fn expired_cached_body_is_fetched_again_instead_of_replayed() {
        let (assets, state, server) = fixture().await;
        let id = state.add(100, b"expired".to_vec(), false);
        load(
            assets.clone(),
            id,
            Priority::Preview,
            CancellationToken::new(),
        )
        .await
        .unwrap()
        .unwrap();
        {
            let mut state = assets.inner.state.lock().unwrap();
            match state.entries.get_mut(&id).unwrap() {
                Entry::Cached(cache) => cache.used = Instant::now() - Duration::from_secs(61),
                _ => panic!("completed download must be retained until its TTL"),
            }
        }
        load(assets, id, Priority::Playback, CancellationToken::new())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.content_count(id), 2);
        server.abort();
    }

    // A small body bound must not swallow a larger401 JSON envelope or report it as downloaded media.
    #[tokio::test]
    async fn observed_small_body_refreshes_401_without_false_or_backward_progress() {
        let (assets, state, server) = fixture().await;
        let id = state.add(110, b"tiny".to_vec(), false);
        state.expire_content_once.store(true, Ordering::SeqCst);
        let events = Arc::new(Mutex::new(Vec::new()));
        let output = events.clone();
        let bytes = assets
            .load(
                id,
                Priority::Playback,
                CancellationToken::new(),
                Arc::new(move |received, total| {
                    output.lock().unwrap().push((received, total));
                }),
            )
            .await
            .unwrap();
        assert_eq!(bytes.as_slice(), b"tiny");
        assert_eq!(state.refreshes.load(Ordering::SeqCst), 1);
        assert_eq!(state.content_count(id), 2);
        let events = events.lock().unwrap();
        assert!(events.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        assert!(events.iter().all(|(received, _)| *received <= 4));
        assert_eq!(events.last(), Some(&(4, Some(4))));
        server.abort();
    }

    // Foreground can reclaim a reserved slow preview instead of waiting for its unrelated body.
    #[tokio::test]
    async fn foreground_reclaims_background_reservation_under_memory_pressure() {
        let (assets, state, server) = fixture().await;
        let preview = state.add(120, vec![1; 90 * 1024 * 1024], true);
        let pending = load(
            assets.clone(),
            preview,
            Priority::Preview,
            CancellationToken::new(),
        );
        state.wait_started(preview).await;
        let clicked = state.add(121, vec![7; 40 * 1024 * 1024], false);
        let bytes = tokio::time::timeout(
            Duration::from_secs(10),
            load(
                assets.clone(),
                clicked,
                Priority::Playback,
                CancellationToken::new(),
            ),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(bytes.len(), 40 * 1024 * 1024);
        let error = pending.await.unwrap().unwrap_err();
        assert!(
            was_preempted(&error),
            "foreground cancellation must be distinguishable for bounded poster retry"
        );
        let state = assets.inner.state.lock().unwrap();
        assert!(state.reserved_bytes() <= 128 * 1024 * 1024);
        server.abort();
    }

    async fn wait_metadata(state: &Fixture, id: Uuid) {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let notified = state.started.notified();
                if state
                    .metadata
                    .lock()
                    .unwrap()
                    .get(&id)
                    .copied()
                    .unwrap_or(0)
                    != 0
                {
                    break;
                }
                notified.await;
            }
        })
        .await
        .expect("metadata GET did not start");
    }

    // Eviction, TTL and view reset must retain accounting for bytes still held by a decoder.
    #[tokio::test]
    async fn retained_large_consumer_blocks_new_body_after_eviction_ttl_and_reset_until_drop() {
        for mode in 0..3 {
            let (assets, state, server) = fixture().await;
            let old = state.add(130, vec![1; 90 * 1024 * 1024], false);
            let held = load(
                assets.clone(),
                old,
                Priority::Preview,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .unwrap();
            match mode {
                0 => {} // The next reservation must evict the cache but retain this consumer.
                1 => {
                    let mut current = assets.inner.state.lock().unwrap();
                    match current.entries.get_mut(&old).unwrap() {
                        Entry::Cached(cache) => {
                            cache.used = Instant::now() - Duration::from_secs(61)
                        }
                        _ => panic!("expected completed cache entry"),
                    }
                }
                _ => assets.reset(),
            }
            let next = state.add(131, vec![2; 40 * 1024 * 1024], false);
            let mut task = load(
                assets.clone(),
                next,
                Priority::Playback,
                CancellationToken::new(),
            );
            wait_metadata(&state, next).await;
            assert!(
                tokio::time::timeout(Duration::from_millis(100), &mut task)
                    .await
                    .is_err()
            );
            assert_eq!(
                state.content_count(next),
                0,
                "a retained90MiB consumer leaves insufficient room for40MiB"
            );
            {
                let current = assets.inner.state.lock().unwrap();
                assert!(!current.entries.contains_key(&old));
                assert_eq!(current.reserved_bytes(), 90 * 1024 * 1024);
            }
            drop(held);
            let bytes = tokio::time::timeout(Duration::from_secs(10), task)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(bytes.len(), 40 * 1024 * 1024);
            assert_eq!(
                state.content_count(next),
                1,
                "the sweep must wake capacity waiters after the final consumer drops"
            );
            assert!(assets.inner.state.lock().unwrap().reserved_bytes() <= 128 * 1024 * 1024);
            server.abort();
        }
    }

    // A completed flight's watch result is a real strong reference even after cache/reset/consumer drops.
    #[tokio::test]
    async fn completed_flight_snapshot_keeps_large_body_reserved_until_its_last_reference_drops() {
        let (assets, state, server) = fixture().await;
        let old = state.add(140, vec![1; 90 * 1024 * 1024], true);
        let task = load(
            assets.clone(),
            old,
            Priority::Preview,
            CancellationToken::new(),
        );
        state.wait_started(old).await;
        let retained_flight = {
            let current = assets.inner.state.lock().unwrap();
            match current.entries.get(&old).unwrap() {
                Entry::Pending { flight, .. } => flight.clone(),
                _ => panic!("gated content must still be pending"),
            }
        };
        state.release(old);
        let bytes = task.await.unwrap().unwrap();
        assets.reset();
        drop(bytes);
        let next = state.add(141, vec![2; 40 * 1024 * 1024], false);
        let mut next_task = load(
            assets.clone(),
            next,
            Priority::Playback,
            CancellationToken::new(),
        );
        wait_metadata(&state, next).await;
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut next_task)
                .await
                .is_err()
        );
        assert_eq!(state.content_count(next), 0);
        assert_eq!(
            assets.inner.state.lock().unwrap().reserved_bytes(),
            90 * 1024 * 1024
        );
        drop(retained_flight);
        let bytes = tokio::time::timeout(Duration::from_secs(10), next_task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(bytes.len(), 40 * 1024 * 1024);
        server.abort();
    }

    // Eight externally retained allocations still consume the entry budget after view reset.
    #[tokio::test]
    async fn retained_consumers_keep_entry_budget_after_reset_and_release_wakes_new_load() {
        let (assets, state, server) = fixture().await;
        let mut held = Vec::new();
        for number in 150..158 {
            let id = state.add(number, vec![number as u8; 16], false);
            held.push(
                load(
                    assets.clone(),
                    id,
                    Priority::Preview,
                    CancellationToken::new(),
                )
                .await
                .unwrap()
                .unwrap(),
            );
        }
        assets.reset();
        let next = state.add(158, b"after release".to_vec(), false);
        let mut task = load(
            assets.clone(),
            next,
            Priority::Playback,
            CancellationToken::new(),
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut task)
                .await
                .is_err()
        );
        assert_eq!(state.content_count(next), 0);
        drop(held.remove(0));
        let bytes = tokio::time::timeout(Duration::from_secs(3), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(bytes.as_slice(), b"after release");
        assert!(assets.inner.state.lock().unwrap().allocation_count() <= 8);
        server.abort();
    }

    // Caller cancellation and permanent metadata/integrity errors must never become retryable preemption.
    #[tokio::test]
    async fn caller_cancellation_and_permission_digest_size_errors_are_not_preempted() {
        let (assets, state, server) = fixture().await;
        let cancelled_id = state.add(160, b"cancelled".to_vec(), true);
        let cancel = CancellationToken::new();
        let task = load(
            assets.clone(),
            cancelled_id,
            Priority::Preview,
            cancel.clone(),
        );
        state.wait_started(cancelled_id).await;
        cancel.cancel();
        assert!(!was_preempted(&task.await.unwrap().unwrap_err()));
        for mode in 0..3 {
            let id = state.add(161 + mode, b"permanent error".to_vec(), false);
            {
                let mut objects = state.objects.lock().unwrap();
                let object = objects.get_mut(&id).unwrap();
                match mode {
                    0 => object.denied = true,
                    1 => object.checksum = Some("00".repeat(32)),
                    _ => object.size = Some(100 * 1024 * 1024 + 1),
                }
            }
            let error = load(
                assets.clone(),
                id,
                Priority::Preview,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .unwrap_err();
            assert!(!was_preempted(&error));
        }
        server.abort();
    }

    // Poster retry waits for active foreground work and remains independently cancellable.
    #[tokio::test]
    async fn wait_for_foreground_wakes_on_completion_and_caller_cancellation() {
        let (assets, state, server) = fixture().await;
        let id = state.add(170, b"foreground".to_vec(), true);
        let foreground = load(
            assets.clone(),
            id,
            Priority::Playback,
            CancellationToken::new(),
        );
        state.wait_started(id).await;
        let waiting = assets.clone();
        let mut waiter =
            tokio::spawn(
                async move { waiting.wait_for_foreground(CancellationToken::new()).await },
            );
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut waiter)
                .await
                .is_err()
        );
        let cancel = CancellationToken::new();
        let waiting = assets.clone();
        let task_cancel = cancel.clone();
        let interrupted =
            tokio::spawn(async move { waiting.wait_for_foreground(task_cancel).await });
        cancel.cancel();
        assert!(!was_preempted(&interrupted.await.unwrap().unwrap_err()));
        state.release(id);
        foreground.await.unwrap().unwrap();
        tokio::time::timeout(Duration::from_secs(3), waiter)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(assets.inner.foreground_demand.load(Ordering::SeqCst), 0);
        server.abort();
    }
}
