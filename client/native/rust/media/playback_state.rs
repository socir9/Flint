//! Requested transport is distinct from native progress. No timer runs while
//! paused; a seek or a new Play starts a fresh bounded observation window.
use std::time::{Duration, Instant};

pub(super) const START_TIMEOUT: Duration = Duration::from_secs(8);
const STALL_TIMEOUT: Duration = Duration::from_secs(6);

pub(super) struct Progress {
    requested_play: bool,
    since: Instant,
    last_progress: Instant,
    last_position: u64,
    confirmed: bool,
    pub fault: Option<String>,
    pub eos: bool,
    pub last_phase: &'static str,
}

impl Progress {
    pub fn new(now: Instant) -> Self {
        Self {
            requested_play: false,
            since: now,
            last_progress: now,
            last_position: 0,
            confirmed: false,
            fault: None,
            eos: false,
            last_phase: "",
        }
    }

    pub fn request(&mut self, play: bool, position: u64, now: Instant) {
        self.requested_play = play;
        self.reset(position, now);
    }

    pub fn reset(&mut self, position: u64, now: Instant) {
        self.since = now;
        self.last_progress = now;
        self.last_position = position;
        self.confirmed = false;
        self.eos = false;
    }

    pub fn phase(
        &mut self,
        now: Instant,
        ready: bool,
        playing: bool,
        transitioning: bool,
        position: u64,
    ) -> &'static str {
        if self.fault.is_some() {
            return "error";
        }
        if self.eos {
            return "paused";
        }
        if !self.requested_play {
            if ready && !transitioning {
                return "paused";
            }
            if now.duration_since(self.since) >= START_TIMEOUT {
                self.fault = Some("Media could not become ready. Check the output device in Voice & video settings and retry playback.".into());
                return "error";
            }
            return "starting";
        }
        // An ASYNC return, preroll frame or a PLAYING state alone cannot prove
        // that the clock is advancing. This also covers audio-only attachments.
        if playing && !transitioning && position > self.last_position {
            self.last_progress = now;
            self.confirmed = true;
        }
        self.last_position = position;
        let expired = if self.confirmed {
            now.duration_since(self.last_progress) >= STALL_TIMEOUT
        } else {
            now.duration_since(self.since) >= START_TIMEOUT
        };
        if expired {
            self.fault = Some(if self.confirmed {
                "Playback stopped advancing. Check the output device in Voice & video settings and retry playback."
            } else {
                "Playback did not start. Check the output device in Voice & video settings and retry playback."
            }.into());
            return "error";
        }
        if self.confirmed && playing && !transitioning {
            "playing"
        } else {
            "starting"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_play_is_not_progress_and_stalled_start_expires() {
        let now = Instant::now();
        let mut progress = Progress::new(now);
        progress.request(true, 0, now);
        assert_eq!(progress.phase(now, true, true, false, 0), "starting");
        assert_eq!(
            progress.phase(now + START_TIMEOUT, true, true, false, 0),
            "error"
        );
    }

    #[test]
    fn clock_progress_pause_seek_eos_and_stall_have_distinct_lifetimes() {
        let now = Instant::now();
        let mut progress = Progress::new(now);
        progress.request(true, 0, now);
        assert_eq!(progress.phase(now, true, false, true, 0), "starting");
        assert_eq!(
            progress.phase(now + Duration::from_millis(250), true, true, false, 200),
            "playing"
        );
        progress.request(false, 200, now);
        assert_eq!(
            progress.phase(now + Duration::from_secs(60), true, false, false, 200),
            "paused"
        );
        progress.request(true, 200, now);
        progress.reset(5000, now);
        assert_eq!(progress.phase(now, true, true, false, 5000), "starting");
        assert_eq!(progress.phase(now, true, true, false, 5100), "playing");
        progress.eos = true;
        assert_eq!(
            progress.phase(now + START_TIMEOUT, true, true, false, 5100),
            "paused"
        );
        progress.request(true, 0, now);
        assert_eq!(progress.phase(now, true, true, false, 100), "playing");
        assert_eq!(
            progress.phase(now + STALL_TIMEOUT, true, true, false, 100),
            "error"
        );
    }
}
