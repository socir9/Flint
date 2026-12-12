//! Coalesced, epoch-bound canonical reads. One request per key and four workers.
//! Dirty generations suppress stale responses; ACK only crosses completed state.
use super::*;
use std::collections::{BTreeMap, HashSet};

const CAPACITY: usize = 512;
const WORKERS: usize = 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Unread(Uuid),
    Message(Uuid),
    PeerRead(Uuid),
    Snapshot,
}
struct Entry {
    revision: u64,
    target: Option<Uuid>,
    attempts: u8,
    due: tokio::time::Instant,
}
#[derive(Default)]
struct Receipt {
    ready: bool,
    dependencies: HashSet<Key>,
}
#[derive(Default)]
pub(super) struct State {
    revision: u64,
    pending: HashMap<Key, Entry>,
    order: VecDeque<Key>,
    active: HashSet<Key>,
    receipts: BTreeMap<u64, Receipt>,
    applied: u64,
    resync: Option<u64>,
    snapshot_ready: bool,
    pub unread_versions: HashMap<Uuid, u64>,
    pub unread: HashMap<Uuid, usize>,
    pub progress: Option<tokio::sync::watch::Sender<u64>>,
    pub max_active: usize,
    pub max_pending: usize,
}
impl State {
    pub fn is_replay(&self, sequence: u64) -> bool {
        sequence > 0
            && (sequence <= self.applied || self.receipts.get(&sequence).is_some_and(|r| r.ready))
    }
    pub fn has_work(&self) -> bool {
        !self.active.is_empty()
            || self.order.iter().any(|key| {
                self.pending
                    .get(key)
                    .is_some_and(|entry| entry.attempts < 3)
            })
    }
    pub fn unread_ticket(&mut self, scope: Uuid) -> u64 {
        self.revision += 1;
        self.unread_versions.insert(scope, self.revision);
        self.revision
    }
    pub fn receipt(&mut self, sequence: u64, key: Option<Key>) {
        if sequence == 0 || sequence <= self.applied {
            return;
        }
        let receipt = self.receipts.entry(sequence).or_default();
        if let Some(key) = key {
            receipt.dependencies.insert(key);
        } else {
            receipt.ready = true;
        }
        self.advance();
    }
    fn advance(&mut self) {
        while self
            .receipts
            .get(&(self.applied + 1))
            .is_some_and(|r| r.ready && r.dependencies.is_empty())
        {
            self.applied += 1;
            self.receipts.remove(&self.applied);
        }
        if let Some(progress) = &self.progress {
            progress.send_if_modified(|old| {
                if *old == self.applied {
                    false
                } else {
                    *old = self.applied;
                    true
                }
            });
        }
    }
    fn complete(&mut self, key: Key) {
        if key == Key::Snapshot {
            self.snapshot_ready = true;
        } else {
            for receipt in self.receipts.values_mut() {
                receipt.dependencies.remove(&key);
            }
        }
        // A snapshot can race a newer dirty read. Its barrier must include that
        // canonical work before committing the snapshot/resync cursor.
        if self.snapshot_ready && self.pending.is_empty() {
            for receipt in self.receipts.values_mut() {
                receipt.dependencies.remove(&Key::Snapshot);
            }
            if let Some(target) = self.resync.take() {
                self.applied = self.applied.max(target);
                self.receipts.retain(|sequence, _| *sequence > self.applied);
            }
            self.snapshot_ready = false;
        }
        self.advance();
    }
}
enum Canonical {
    Unread(usize, u64),
    Message(models::Message),
    PeerRead(Uuid, models::Message),
}

impl Hub {
    pub(super) fn request_reconciliation(
        &self,
        epoch: u64,
        key: Key,
        target: Option<Uuid>,
        sequence: u64,
    ) -> Result<(), String> {
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        let mut state = self.reconciliation.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return Err("Account changed.".into());
        }
        if state.pending.len() >= CAPACITY && !state.pending.contains_key(&key) {
            return Err(
                "Realtime reconciliation queue is full; canonical refresh required.".into(),
            );
        }
        state.revision += 1;
        let revision = state.revision;
        if let Key::Unread(scope) = key {
            state.unread_ticket(scope);
        }
        if !state.active.contains(&key) && !state.order.contains(&key) {
            state.order.push_back(key);
        }
        let due = state
            .pending
            .get(&key)
            .filter(|entry| entry.attempts < 3)
            .map(|entry| entry.due)
            .unwrap_or_else(|| tokio::time::Instant::now() + Duration::from_millis(20));
        state.pending.insert(
            key,
            Entry {
                revision,
                target,
                attempts: 0,
                due,
            },
        );
        state.receipt(sequence, Some(key));
        state.max_pending = state.max_pending.max(state.pending.len());
        drop(state);
        self.reconciliation_wake.notify_one();
        Ok(())
    }
    pub(super) fn finish_remote_event(&self, epoch: u64, sequence: u64) {
        let mut state = self.reconciliation.lock().unwrap();
        if self.api.epoch() == epoch && self.current_user().is_some() {
            state.receipt(sequence, None);
        }
    }
    pub(super) fn request_snapshot_for_event(&self, epoch: u64, sequence: u64) {
        let mut state = self.reconciliation.lock().unwrap();
        if self.api.epoch() == epoch && self.current_user().is_some() {
            state.receipt(sequence, Some(Key::Snapshot));
        }
    }
    pub(super) fn require_snapshot(&self, epoch: u64, sequence: Option<u64>) {
        {
            let mut state = self.reconciliation.lock().unwrap();
            if self.api.epoch() != epoch || self.current_user().is_none() {
                return;
            }
            if let Some(sequence) = sequence {
                state.resync = Some(sequence);
            }
        }
        self.request_refresh(epoch);
    }
    pub(super) fn snapshot_completed(&self, epoch: u64) {
        let mut state = self.reconciliation.lock().unwrap();
        if self.api.epoch() == epoch && self.current_user().is_some() {
            state.complete(Key::Snapshot);
        }
    }
    pub(super) fn retry_failed_reconciliation(&self, epoch: u64) {
        let mut state = self.reconciliation.lock().unwrap();
        if self.api.epoch() != epoch || self.current_user().is_none() {
            return;
        }
        let keys: Vec<_> = state
            .pending
            .iter()
            .filter(|(_, entry)| entry.attempts >= 3)
            .map(|(key, _)| *key)
            .collect();
        for key in keys {
            state.pending.get_mut(&key).unwrap().attempts = 0;
            if !state.active.contains(&key) && !state.order.contains(&key) {
                state.order.push_back(key);
            }
        }
        self.reconciliation_wake.notify_one();
    }
    pub(super) fn start_reconciliation(hub: &Arc<Self>) {
        let weak = Arc::downgrade(hub);
        let wake = hub.reconciliation_wake.clone();
        hub.runtime.spawn(async move {
            let mut tasks=tokio::task::JoinSet::new();
            loop {
                let Some(hub)=weak.upgrade() else {break};
                while tasks.len()<WORKERS {
                    let job={
                        let mut state=hub.reconciliation.lock().unwrap();
                        let now=tokio::time::Instant::now();
                        let index=state.order.iter().position(|key| !state.active.contains(key)
                            && state.pending.get(key).is_some_and(|entry|entry.attempts<3 && entry.due<=now));
                        index.map(|index| {
                            let key=state.order.remove(index).unwrap();
                            let entry=state.pending.get_mut(&key).unwrap(); entry.attempts+=1;
                            let (revision,target)=(entry.revision,entry.target);
                            state.active.insert(key); state.max_active=state.max_active.max(state.active.len());
                            (key,revision,target)
                        })
                    };
                    let Some((key,revision,target))=job else {break};
                    let hub=hub.clone(); let epoch=hub.api.epoch();
                    let generation=hub.generation.load(Ordering::Acquire);
                    let stop=hub.session_stop.lock().unwrap().clone();
                    tasks.spawn(async move {
                        let _work=command_lanes::Work::new(&hub.work);
                        let result=tokio::select! {biased;
                            _=stop.cancelled()=>Err("Account changed.".to_string()),
                            value=tokio::time::timeout(Duration::from_secs(10),hub.fetch_canonical(epoch,key,target))=>value.unwrap_or_else(|_|Err("Realtime reconciliation timed out.".into())),
                        };
                        if stop.is_cancelled() || hub.api.epoch()!=epoch || hub.generation.load(Ordering::Acquire)!=generation {return;}
                        let mut state=hub.reconciliation.lock().unwrap();
                        if stop.is_cancelled() || hub.api.epoch()!=epoch || hub.generation.load(Ordering::Acquire)!=generation {return;}
                        state.active.remove(&key);
                        if !state.pending.get(&key).is_some_and(|entry|entry.revision==revision) {
                            if state.pending.contains_key(&key) && !state.order.contains(&key) {state.order.push_back(key);}
                            return;
                        }
                        let result=result.and_then(|value|hub.apply_canonical(epoch,key,value,&mut state));
                        match result {
                            Ok(true)=>{state.pending.remove(&key);state.complete(key);},
                            Ok(false)=>{state.pending.get_mut(&key).unwrap().attempts-=1;state.order.push_back(key);},
                            Err(error)=>{
                                let entry=state.pending.get_mut(&key).unwrap();
                                if entry.attempts<3 {entry.due=tokio::time::Instant::now()+Duration::from_millis(100*u64::from(entry.attempts));state.order.push_back(key);}
                                else {hub.emit(epoch,ChatEvent::Failure(error));}
                            }
                        }
                    });
                }
                // Do not keep the Hub alive while idle. The timer also services
                // debounce/backoff; there is one coordinator, never one per event.
                drop(hub);
                tokio::select! {
                    _=wake.notified()=>{},
                    _=tokio::time::sleep(Duration::from_millis(20))=>{},
                    _=tasks.join_next(), if !tasks.is_empty()=>{},
                }
            }
        });
    }
    async fn fetch_canonical(
        &self,
        epoch: u64,
        key: Key,
        target: Option<Uuid>,
    ) -> Result<Canonical, String> {
        let api = self.reconciliation_api.scoped(epoch);
        match key {
            Key::Unread(scope) => {
                let ticket = self.reconciliation.lock().unwrap().unread_ticket(scope);
                let read: Value = api
                    .get(&format!("direct-conversations/{scope}/read-state"))
                    .await
                    .map_err(|e| e.to_string())?;
                let count = read["unread_count"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("Invalid unread response.")?;
                Ok(Canonical::Unread(count, ticket))
            }
            Key::Message(id) => api
                .get(&format!("messages/{id}"))
                .await
                .map(Canonical::Message)
                .map_err(|e| e.to_string()),
            Key::PeerRead(scope) => {
                let id = target.ok_or("Missing peer read target.")?;
                api.get(&format!("messages/{id}"))
                    .await
                    .map(|m| Canonical::PeerRead(scope, m))
                    .map_err(|e| e.to_string())
            }
            Key::Snapshot => Err("Snapshots use their reserved command worker.".into()),
        }
    }
    fn apply_canonical(
        &self,
        epoch: u64,
        key: Key,
        value: Canonical,
        state: &mut State,
    ) -> Result<bool, String> {
        match value {
            Canonical::Unread(unread, ticket) => {
                let Key::Unread(scope) = key else {
                    unreachable!()
                };
                if state.unread_versions.get(&scope) != Some(&ticket) {
                    return Ok(false);
                }
                state.unread.insert(scope, unread);
                self.emit(
                    epoch,
                    ChatEvent::UnreadChanged {
                        contact_id: scope.to_string(),
                        unread,
                    },
                );
            }
            Canonical::Message(message) => {
                if message.is_deleted || message.deleted_at.is_some() {
                    self.delete_message(epoch, message.id, message.direct_conversation_id)?;
                } else {
                    self.upsert_message(epoch, message)?;
                }
            }
            Canonical::PeerRead(scope, message) => {
                self.apply_peer_read(epoch, scope, message);
            }
        }
        Ok(true)
    }
    pub(super) fn apply_peer_read(&self, epoch: u64, scope: Uuid, target: models::Message) {
        let _session = self.session_apply.lock().unwrap();
        if target.direct_conversation_id != Some(scope)
            || self.api.epoch() != epoch
            || self.current_user().is_none()
        {
            return;
        }
        self.peer_read
            .lock()
            .unwrap()
            .entry(scope)
            .and_modify(|old| *old = (*old).max((target.created_at, target.id)))
            .or_insert((target.created_at, target.id));
        let own = self.current_user().map(|u| u.id);
        let identities = self.identities.lock().unwrap();
        let remote = self.remote_messages.lock().unwrap();
        let message_ids = remote
            .values()
            .filter(|m| {
                m.direct_conversation_id == Some(scope)
                    && m.author_id == own
                    && (m.created_at, m.id) <= (target.created_at, target.id)
            })
            .filter_map(|m| identities.by_server.get(&m.id).copied())
            .collect();
        self.emit(
            epoch,
            ChatEvent::MessagesRead {
                conversation: scope.to_string(),
                message_ids,
            },
        );
    }
}
