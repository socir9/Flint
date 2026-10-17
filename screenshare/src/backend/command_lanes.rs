//! Bounded admission and FIFO among runnable keys. Each lane has reserved workers,
//! so a transfer cannot consume the capacity reserved for calls or text.
use super::*;
use std::collections::HashSet;
use tokio::{
    sync::{mpsc, OwnedSemaphorePermit, Semaphore},
    task::JoinSet,
};

pub(super) struct Work(pub Arc<AtomicUsize>);
impl Work {
    pub fn new(counter: &Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::AcqRel);
        Self(counter.clone())
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Queued {
    epoch: u64,
    generation: u64,
    cancel: CancellationToken,
    command: Command,
    #[cfg(test)]
    queued_at: Instant,
    _permit: OwnedSemaphorePermit,
    _work: Work,
}
pub(super) struct Lane {
    sender: mpsc::Sender<Queued>,
    capacity: Arc<Semaphore>,
    metrics: Arc<Metrics>,
}
#[derive(Default)]
struct Metrics {
    max_active: AtomicUsize,
    max_backlog: AtomicUsize,
    max_admitted: AtomicUsize,
    #[cfg(test)]
    latency_us: Mutex<VecDeque<u128>>,
}
pub(super) struct Lanes {
    control: Lane,
    interactive: Lane,
    transfer: Lane,
    refresh: Lane,
}
impl Lanes {
    #[cfg(test)]
    pub fn latencies(&self) -> Vec<u128> {
        [
            &self.control,
            &self.interactive,
            &self.transfer,
            &self.refresh,
        ]
        .iter()
        .flat_map(|lane| {
            lane.metrics
                .latency_us
                .lock()
                .unwrap()
                .iter()
                .copied()
                .collect::<Vec<_>>()
        })
        .collect()
    }
    #[cfg(test)]
    pub fn stats(&self) -> Vec<(usize, usize, usize)> {
        [
            &self.control,
            &self.interactive,
            &self.transfer,
            &self.refresh,
        ]
        .iter()
        .map(|lane| {
            (
                lane.metrics.max_active.load(Ordering::Acquire),
                lane.metrics.max_backlog.load(Ordering::Acquire),
                lane.metrics.max_admitted.load(Ordering::Acquire),
            )
        })
        .collect()
    }
    #[cfg(test)]
    pub fn reserve_interactive(&self) -> OwnedSemaphorePermit {
        self.interactive
            .capacity
            .clone()
            .try_acquire_many_owned(64)
            .unwrap()
    }
    pub fn start(hub: &Arc<Hub>) -> Self {
        Self {
            control: Lane::start(hub, 16, 2),
            interactive: Lane::start(hub, 64, 4),
            transfer: Lane::start(hub, 16, 2),
            refresh: Lane::start(hub, 2, 1),
        }
    }
    pub fn send(&self, hub: &Hub, epoch: u64, command: Command) -> Result<(), String> {
        let lane = match &command {
            Command::Call { .. } | Command::Video(_) => &self.control,
            Command::Send {
                attachment, extra, ..
            } if attachment.is_some() || !extra.is_empty() => &self.transfer,
            Command::DiscardUploads { .. } => &self.transfer,
            Command::Refresh => &self.refresh,
            _ => &self.interactive,
        };
        lane.send(hub, epoch, command)
    }
}
impl Lane {
    pub fn start(hub: &Arc<Hub>, capacity: usize, workers: usize) -> Self {
        let (sender, mut receiver) = mpsc::channel::<Queued>(capacity);
        let weak = Arc::downgrade(hub);
        let metrics = Arc::new(Metrics::default());
        let worker_metrics = metrics.clone();
        hub.runtime.spawn(async move {
            let mut pending = VecDeque::new();
            let mut running = JoinSet::new();
            let mut active = HashSet::new();
            let mut closed = false;
            loop {
                pending.retain(|q: &Queued| !q.cancel.is_cancelled());
                while running.len() < workers {
                    let Some(index) = pending.iter().position(|q| !active.contains(&q.command.key())) else {break};
                    let queued = pending.remove(index).unwrap();
                    let Some(hub) = weak.upgrade() else {return};
                    let key = queued.command.key();
                    active.insert(key);
                    #[cfg(test)]
                    let task_metrics=worker_metrics.clone();
                    running.spawn(async move {
                        let _queued = queued._work;
                        let _permit = queued._permit;
                        if !queued.cancel.is_cancelled() && hub.api.epoch() == queued.epoch
                            && hub.generation.load(Ordering::Acquire) == queued.generation {
                            #[cfg(test)]
                            {
                                let mut samples=task_metrics.latency_us.lock().unwrap();
                                if samples.len()==1024 {samples.pop_front();}
                                samples.push_back(queued.queued_at.elapsed().as_micros());
                            }
                            let _active=Work::new(&hub.command_active);
                            hub.command_peak.fetch_max(hub.command_active.load(Ordering::Acquire),Ordering::AcqRel);
                            hub.run_command(queued.epoch, queued.generation, queued.cancel, queued.command).await;
                        }
                        key
                    });
                    worker_metrics.max_active.fetch_max(running.len(),Ordering::AcqRel);
                }
                if closed && pending.is_empty() && running.is_empty() {break;}
                tokio::select! {
                    // No biased priority: completed work and admission both make progress.
                    value = receiver.recv(), if !closed => match value {
                        Some(q) => {
                            pending.push_back(q);
                            worker_metrics.max_backlog.fetch_max(pending.len()+receiver.len(),Ordering::AcqRel);
                        }, None => closed = true,
                    },
                    value = running.join_next(), if !running.is_empty() => {
                        match value {
                            Some(Ok(key)) => {active.remove(&key);},
                            // A panic must not permanently strand a key or leak queued permits.
                            Some(Err(_)) => { running.abort_all(); while running.join_next().await.is_some() {} active.clear(); },
                            None => {}
                        }
                    }
                }
            }
        });
        Self {
            sender,
            capacity: Arc::new(Semaphore::new(capacity)),
            metrics,
        }
    }
    pub fn send(&self, hub: &Hub, epoch: u64, command: Command) -> Result<(), String> {
        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| "Network queue is busy. Try again shortly.")?;
        self.metrics.max_admitted.fetch_max(
            self.sender.max_capacity() - self.capacity.available_permits(),
            Ordering::AcqRel,
        );
        self.sender
            .try_send(Queued {
                epoch,
                generation: hub.generation.load(Ordering::Acquire),
                cancel: hub.session_stop.lock().unwrap().clone(),
                command,
                #[cfg(test)]
                queued_at: Instant::now(),
                _permit: permit,
                _work: Work::new(&hub.work),
            })
            .map_err(|_| "Network queue is unavailable. Try again shortly.".into())
    }
}

impl Command {
    fn key(&self) -> (u8, Uuid) {
        match self {
            Self::DiscardUploads { conversation, .. }
            | Self::Send { conversation, .. }
            | Self::Edit { conversation, .. }
            | Self::Delete { conversation, .. }
            | Self::Read { conversation, .. }
            | Self::Reaction { conversation, .. } => (0, *conversation),
            Self::Call { .. } => (1, Uuid::nil()),
            Self::Video(_) => (2, Uuid::nil()),
            _ => (3, Uuid::nil()),
        }
    }
}
