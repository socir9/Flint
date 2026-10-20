//! Serialize a cancelled join against the synchronous native connect boundary.
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub struct MediaJoin(Arc<Admission>);

#[derive(Default)]
struct Admission {
    gate: Mutex<()>,
    cancel: CancellationToken,
}

impl MediaJoin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn token(&self) -> CancellationToken {
        self.0.cancel.clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancel.is_cancelled()
    }

    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn cancel(&self) {
        let _gate = self.0.gate.lock().unwrap();
        self.0.cancel.cancel();
    }

    /// No await inside this boundary. End cancels under the same gate before
    /// the Hub makes room for another join; a late grant cannot overtake it.
    pub fn admit<T>(&self, connect: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let _gate = self.0.gate.lock().unwrap();
        if self.is_cancelled() {
            return Err("Media connection cancelled.".into());
        }
        connect()
    }

    pub fn clear_if_current(slot: &mut Option<Self>, expected: &Self) {
        if slot.as_ref().is_some_and(|join| join.same(expected)) {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};

    #[test]
    fn cancel_between_precheck_and_native_admission_preserves_new_owner() {
        let old = MediaJoin::new();
        let active = Arc::new(Mutex::new("old"));
        let (checked, at_check) = mpsc::channel();
        let (resume, proceed) = mpsc::channel();
        let stale = old.clone();
        let output = active.clone();
        let worker = thread::spawn(move || {
            assert!(!stale.is_cancelled()); // An early check alone would pass.
            checked.send(()).unwrap();
            proceed.recv_timeout(Duration::from_secs(10)).unwrap();
            stale.admit(|| {
                *output.lock().unwrap() = "stale";
                Ok(())
            })
        });
        at_check.recv_timeout(Duration::from_secs(10)).unwrap();
        old.cancel();
        let new = MediaJoin::new();
        new.admit(|| {
            *active.lock().unwrap() = "new";
            Ok(())
        })
        .unwrap();
        resume.send(()).unwrap();
        assert!(worker.join().unwrap().is_err());
        assert_eq!(*active.lock().unwrap(), "new");
    }

    #[test]
    fn native_admission_winner_finishes_before_cancel_can_return() {
        let join = MediaJoin::new();
        let (entered, inside) = mpsc::channel();
        let (release, finish) = mpsc::channel();
        let first = join.clone();
        let worker = thread::spawn(move || {
            first.admit(|| {
                entered.send(()).unwrap();
                finish.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(())
            })
        });
        inside.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(join.0.gate.try_lock().is_err());
        let (started, competing) = mpsc::channel();
        let cancel = join.clone();
        let second = thread::spawn(move || {
            started.send(()).unwrap();
            cancel.cancel();
        });
        competing.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(!join.is_cancelled());
        release.send(()).unwrap();
        worker.join().unwrap().unwrap();
        second.join().unwrap();
        assert!(join.is_cancelled());
        assert!(join.admit(|| Ok(())).is_err());
    }

    #[test]
    fn stale_completion_cannot_clear_a_replacement_join() {
        let old = MediaJoin::new();
        old.cancel();
        let new = MediaJoin::new();
        let mut slot = Some(new.clone());
        MediaJoin::clear_if_current(&mut slot, &old);
        assert!(slot.as_ref().unwrap().same(&new));
        MediaJoin::clear_if_current(&mut slot, &new);
        assert!(slot.is_none());
    }
}
