//! Embedded original message chime and user-supplied incoming-call audio.

use std::io::Write;
use uuid::Uuid;

pub const NOTIFICATION_WAV: &[u8] = include_bytes!("../../assets/sounds/notification.wav");
pub const INCOMING_CALL_WAV: &[u8] = include_bytes!("../../assets/sounds/incoming-call.wav");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Notification,
    IncomingCall,
}

pub fn stage(cue: Cue) -> Result<tempfile::TempPath, String> {
    let mut file = tempfile::Builder::new()
        .prefix("orbitchat-cue-")
        .suffix(".wav")
        .tempfile()
        .map_err(|_| "Sound staging is unavailable")?;
    file.write_all(match cue {
        Cue::Notification => NOTIFICATION_WAV,
        Cue::IncomingCall => INCOMING_CALL_WAV,
    })
    .map_err(|_| "Sound staging is unavailable")?;
    file.flush().map_err(|_| "Sound staging is unavailable")?;
    // Close the writer before GStreamer opens the file, including on Windows.
    Ok(file.into_temp_path())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundState {
    pub incoming_call: Option<Uuid>,
    pub dismissed_call: Option<Uuid>,
    pub authenticated: bool,
    pub session_key: String,
    pub epoch: u64,
    pub notification_sound: bool,
    pub do_not_disturb: bool,
    pub output_device: Option<String>,
    pub output_volume: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Environment {
    session_key: String,
    epoch: u64,
    output_device: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RingKey {
    call: Uuid,
    environment: Environment,
}

trait Player {
    fn play(&self) -> Result<(), String>;
    fn volume(&self, volume: f64);
    fn status(&self) -> (bool, bool);
}

struct Core<P> {
    ring: Option<(RingKey, P)>,
    notice: Option<(Environment, P)>,
    failed: Option<RingKey>,
    notice_sequence: u64,
}

impl<P> Default for Core<P> {
    fn default() -> Self {
        Self {
            ring: None,
            notice: None,
            failed: None,
            notice_sequence: 0,
        }
    }
}

impl<P: Player> Core<P> {
    fn step(
        &mut self,
        state: &SoundState,
        actual_epoch: u64,
        notice_sequence: u64,
        mut open: impl FnMut(Cue, Option<&str>) -> Result<P, String>,
        still_current: impl Fn() -> bool,
    ) {
        let notification_requested = notice_sequence != self.notice_sequence;
        self.notice_sequence = notice_sequence;
        let allowed = state.authenticated
            && !state.session_key.is_empty()
            && state.epoch == actual_epoch
            && state.notification_sound
            && !state.do_not_disturb
            && state.output_volume.is_finite()
            && state.output_volume > 0.;
        let environment = Environment {
            session_key: state.session_key.clone(),
            epoch: state.epoch,
            output_device: state.output_device.clone(),
        };
        let wanted = state
            .incoming_call
            .filter(|call| allowed && Some(*call) != state.dismissed_call)
            .map(|call| RingKey {
                call,
                environment: environment.clone(),
            });
        if self.ring.as_ref().map(|(key, _)| key) != wanted.as_ref() {
            // Stop before opening a new sink; device/call changes never overlap outputs.
            self.ring = None;
        }
        if self.failed.as_ref() != wanted.as_ref() {
            self.failed = None;
        }
        if !allowed {
            self.notice = None;
            return;
        }
        let volume = f64::from(state.output_volume.clamp(0., 1.));
        if let Some(key) = wanted {
            self.notice = None;
            if self.ring.is_none() && self.failed.as_ref() != Some(&key) {
                match open(Cue::IncomingCall, state.output_device.as_deref()) {
                    Ok(player) => {
                        // Device initialization may be slow. Recheck UI generation and
                        // account epoch before any audio starts; drop obsolete candidates.
                        if !still_current() {
                            return;
                        }
                        player.volume(volume);
                        if player.play().is_ok() {
                            self.ring = Some((key.clone(), player));
                        } else {
                            self.failed = Some(key.clone());
                        }
                    }
                    Err(_) => {
                        self.failed = Some(key.clone());
                    }
                }
            }
            if let Some((_, player)) = self.ring.as_ref() {
                player.volume(volume);
                let (ended, error) = player.status();
                if error || (ended && still_current() && player.play().is_err()) {
                    self.ring = None;
                    self.failed = Some(key);
                    crate::diagnostics::record("sound_playback_error", &[]);
                }
            }
            return;
        }
        if self.notice.as_ref().is_some_and(|(key, player)| {
            let (ended, error) = player.status();
            key != &environment || ended || error
        }) {
            self.notice = None;
        }
        if let Some((_, player)) = self.notice.as_ref() {
            player.volume(volume);
        }
        if notification_requested
            && self.notice.is_none()
            && let Ok(player) = open(Cue::Notification, state.output_device.as_deref())
            && still_current()
        {
            player.volume(volume);
            if player.play().is_ok() {
                self.notice = Some((environment, player));
            }
        }
    }
}

struct StagedPlayback {
    // Drop GStreamer before unlinking its private file, including on Windows.
    player: super::pipeline::Playback,
    _file: tempfile::TempPath,
}
impl Player for StagedPlayback {
    fn play(&self) -> Result<(), String> {
        self.player.play()
    }
    fn volume(&self, volume: f64) {
        self.player.volume(volume);
    }
    fn status(&self) -> (bool, bool) {
        let snapshot = self.player.snapshot();
        (snapshot.ended, snapshot.error.is_some())
    }
}

pub struct SoundEngine {
    core: Core<StagedPlayback>,
    synthetic_output: bool,
}
impl SoundEngine {
    pub fn new(synthetic_output: bool) -> Self {
        Self {
            core: Core::default(),
            synthetic_output,
        }
    }
    pub fn update(
        &mut self,
        state: &SoundState,
        actual_epoch: u64,
        notice_sequence: u64,
        still_current: impl Fn() -> bool,
    ) {
        let synthetic = self.synthetic_output;
        self.core.step(
            state,
            actual_epoch,
            notice_sequence,
            |cue, device| {
                let file = stage(cue)?;
                let player = super::pipeline::Playback::open_with_output(
                    &file,
                    synthetic,
                    device,
                    std::sync::Arc::new(|_| {}),
                )?;
                Ok(StagedPlayback {
                    player,
                    _file: file,
                })
            },
            still_current,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        sync::{Arc, Mutex},
    };

    #[derive(Default)]
    struct Counts {
        opened: usize,
        alive: usize,
        maximum: usize,
        played: usize,
    }

    struct Probe {
        counts: Arc<Mutex<Counts>>,
        ended: Cell<bool>,
        gain: Cell<f64>,
    }
    impl Player for Probe {
        fn play(&self) -> Result<(), String> {
            self.counts.lock().unwrap().played += 1;
            self.ended.set(false);
            Ok(())
        }
        fn volume(&self, volume: f64) {
            self.gain.set(volume);
        }
        fn status(&self) -> (bool, bool) {
            (self.ended.get(), false)
        }
    }
    impl Drop for Probe {
        fn drop(&mut self) {
            self.counts.lock().unwrap().alive -= 1;
        }
    }
    fn open(counts: &Arc<Mutex<Counts>>) -> Probe {
        let mut value = counts.lock().unwrap();
        value.opened += 1;
        value.alive += 1;
        value.maximum = value.maximum.max(value.alive);
        Probe {
            counts: counts.clone(),
            ended: Cell::new(false),
            gain: Cell::new(0.),
        }
    }
    fn ringing() -> SoundState {
        SoundState {
            incoming_call: Some(Uuid::new_v4()),
            authenticated: true,
            session_key: "fixture-session".into(),
            epoch: 7,
            notification_sound: true,
            output_volume: 0.4,
            ..Default::default()
        }
    }

    #[test]
    fn repeated_ticks_and_volume_changes_keep_one_player_and_eos_replays_it() {
        let counts = Arc::new(Mutex::new(Counts::default()));
        let mut core = Core::default();
        let mut state = ringing();
        for _ in 0..20 {
            core.step(&state, 7, 0, |_, _| Ok(open(&counts)), || true);
        }
        assert_eq!(counts.lock().unwrap().opened, 1);
        assert_eq!(counts.lock().unwrap().played, 1);
        state.output_volume = 0.25;
        core.step(&state, 7, 0, |_, _| Ok(open(&counts)), || true);
        assert_eq!(core.ring.as_ref().unwrap().1.gain.get(), 0.25);
        core.ring.as_ref().unwrap().1.ended.set(true);
        core.step(&state, 7, 0, |_, _| Ok(open(&counts)), || true);
        assert_eq!(counts.lock().unwrap().opened, 1);
        assert_eq!(counts.lock().unwrap().played, 2);
        state.output_device = Some("synthetic-selected-output".into());
        core.step(
            &state,
            7,
            0,
            |_, device| {
                assert_eq!(device, Some("synthetic-selected-output"));
                Ok(open(&counts))
            },
            || true,
        );
        assert_eq!(counts.lock().unwrap().opened, 2);
        assert_eq!(counts.lock().unwrap().maximum, 1);
        drop(core);
        assert_eq!(counts.lock().unwrap().alive, 0);
    }

    #[test]
    fn clear_dismiss_logout_dnd_mute_disabled_sound_and_epoch_change_stop_ringing() {
        for reason in 0..8 {
            let counts = Arc::new(Mutex::new(Counts::default()));
            let mut core = Core::default();
            let mut state = ringing();
            core.step(&state, 7, 0, |_, _| Ok(open(&counts)), || true);
            assert_eq!(counts.lock().unwrap().alive, 1);
            let mut epoch = 7;
            match reason {
                0 => state.incoming_call = None,
                1 => state.dismissed_call = state.incoming_call,
                2 => state.authenticated = false,
                3 => state.do_not_disturb = true,
                4 => state.notification_sound = false,
                5 => epoch = 8,
                6 => state.session_key.clear(),
                _ => state.output_volume = 0.,
            }
            for _ in 0..5 {
                core.step(&state, epoch, 0, |_, _| Ok(open(&counts)), || true);
            }
            assert_eq!(counts.lock().unwrap().alive, 0, "stop reason {reason}");
            assert_eq!(counts.lock().unwrap().opened, 1);
        }
    }

    #[test]
    fn notifications_coalesce_and_yield_to_ringtone_without_overlapping_outputs() {
        let counts = Arc::new(Mutex::new(Counts::default()));
        let mut core = Core::default();
        let mut state = ringing();
        let incoming = state.incoming_call.take();
        core.step(&state, 7, 1, |_, _| Ok(open(&counts)), || true);
        core.step(&state, 7, 12, |_, _| Ok(open(&counts)), || true);
        assert_eq!(counts.lock().unwrap().opened, 1);
        state.incoming_call = incoming;
        core.step(&state, 7, 13, |_, _| Ok(open(&counts)), || true);
        assert_eq!(counts.lock().unwrap().opened, 2);
        assert!(core.notice.is_none());
        assert_eq!(counts.lock().unwrap().maximum, 1);
        state.incoming_call = None;
        state.do_not_disturb = true;
        core.step(&state, 7, 14, |_, _| Ok(open(&counts)), || true);
        assert_eq!(counts.lock().unwrap().alive, 0);
        assert_eq!(counts.lock().unwrap().opened, 2);
    }

    #[test]
    fn cancellation_during_open_never_starts_stale_audio() {
        let counts = Arc::new(Mutex::new(Counts::default()));
        let mut core = Core::default();
        core.step(&ringing(), 7, 0, |_, _| Ok(open(&counts)), || false);
        assert_eq!(counts.lock().unwrap().opened, 1);
        assert_eq!(counts.lock().unwrap().played, 0);
        assert_eq!(counts.lock().unwrap().alive, 0);
    }

    #[test]
    fn real_synthetic_engine_stops_old_epoch_and_suppresses_late_notifications() {
        let mut engine = SoundEngine::new(true);
        let mut state = ringing();
        state.output_device = Some("must-not-resolve-a-physical-device".into());
        engine.update(&state, 7, 0, || true);
        assert!(engine.core.ring.is_some());
        assert_eq!(
            engine.core.ring.as_ref().unwrap().1.player.volume_value(),
            f64::from(0.4f32)
        );
        engine.update(&state, 8, 1, || true);
        assert!(engine.core.ring.is_none() && engine.core.notice.is_none());
        engine.update(&state, 8, 2, || true);
        assert!(engine.core.ring.is_none() && engine.core.notice.is_none());
        state.epoch = 8;
        state.session_key = "new-session".into();
        engine.update(&state, 8, 2, || true);
        assert!(engine.core.ring.is_some());
        state.authenticated = false;
        engine.update(&state, 8, 3, || true);
        assert!(engine.core.ring.is_none() && engine.core.notice.is_none());
    }
}
