//! Optional bounded JSON-lines progress. Legacy CLI callers retain one JSON reply.
use orbitchat_update_core::download::Progress;
use std::{io::Write, sync::Mutex};

pub struct Reporter {
    enabled: bool,
    last: Mutex<Option<(&'static str, u64)>>,
}
impl Reporter {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            last: Mutex::new(None),
        }
    }
    fn emit(&self, value: serde_json::Value) {
        if self.enabled {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{value}");
            let _ = out.flush();
        }
    }
    pub fn phase(&self, phase: &'static str) {
        self.emit(serde_json::json!({"status":"progress","phase":phase}));
    }
    pub fn bytes(&self, phase: &'static str, progress: Progress) {
        let percent = progress.received.saturating_mul(100) / progress.total.max(1);
        let mut last = self.last.lock().unwrap();
        if *last != Some((phase, percent)) {
            *last = Some((phase, percent));
            self.emit(serde_json::json!({"status":"progress","phase":phase,
                "received":progress.received,"total":progress.total}));
        }
    }
}
