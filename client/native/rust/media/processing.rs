//! Shared microphone DSP for calls and local monitoring. No platform audio devices.
use libwebrtc::native::apm::AudioProcessingModule;
use std::collections::VecDeque;

pub(super) const FRAME_SAMPLES: usize = 480;
const MAX_PACKET_SAMPLES: usize = 48_000;

pub(super) struct CaptureProcessor {
    apm: AudioProcessingModule,
    noise_suppression: bool,
    echo_cancellation: bool,
    pending: VecDeque<i16>,
}

impl CaptureProcessor {
    pub fn new(noise_suppression: bool, echo_cancellation: bool) -> Self {
        Self {
            apm: Self::module(noise_suppression, echo_cancellation),
            noise_suppression,
            echo_cancellation,
            pending: VecDeque::new(),
        }
    }

    fn module(noise: bool, echo: bool) -> AudioProcessingModule {
        let mut apm = AudioProcessingModule::new(echo, false, echo || noise, noise);
        if echo {
            // Same capture/render buffering estimate as the existing call path.
            // Acoustic delay still needs physical-device acceptance.
            let _ = apm.set_stream_delay_ms(50);
        }
        apm
    }

    pub fn configure(&mut self, enabled: bool) -> bool {
        if self.noise_suppression != enabled {
            self.noise_suppression = enabled;
            self.reset();
            return true;
        }
        false
    }

    fn reset(&mut self) {
        self.apm = Self::module(self.noise_suppression, self.echo_cancellation);
        self.pending.clear();
    }

    pub fn process_frame(&mut self, pcm: &mut [i16]) -> Result<(), String> {
        if pcm.len() != FRAME_SAMPLES {
            return Err("Microphone processing requires a 10 ms PCM frame".into());
        }
        self.apm
            .process_stream(pcm, 48_000, 1)
            .map_err(|_| "Microphone processing failed".into())
    }

    pub fn reverse(&mut self, pcm: &mut [i16]) -> Result<(), String> {
        if pcm.len() != FRAME_SAMPLES {
            return Err("Echo reference requires a 10 ms PCM frame".into());
        }
        self.apm
            .process_reverse_stream(pcm, 48_000, 1)
            .map_err(|_| "Echo reference processing failed".into())
    }

    /// Capture buffers need not align to WebRTC's 10 ms boundary. Keep less than
    /// one frame, without padding arbitrary packets with synthetic silence.
    pub fn process_samples(&mut self, pcm: &[i16]) -> Result<Vec<i16>, String> {
        if pcm.len() > MAX_PACKET_SAMPLES {
            return Err("Microphone packet exceeds the bounded PCM limit".into());
        }
        self.pending.extend(pcm);
        let mut output = Vec::with_capacity(self.pending.len() / FRAME_SAMPLES * FRAME_SAMPLES);
        while self.pending.len() >= FRAME_SAMPLES {
            let mut frame: Vec<_> = self.pending.drain(..FRAME_SAMPLES).collect();
            self.process_frame(&mut frame)?;
            output.extend(frame);
        }
        Ok(output)
    }
}

pub(super) struct MonitorPacket {
    pub pcm: Vec<i16>,
    pub pts_ns: u64,
    pub duration_ns: u64,
    pub discontinuity: bool,
}

/// Preserve the first partial sample's capture time when arbitrary device
/// buffers are split into 10 ms DSP frames. Callback arrival time is not PCM time.
pub(super) struct MonitorProcessor {
    capture: CaptureProcessor,
    output_pts: Option<u64>,
    expected_capture_pts: Option<u64>,
    pending_discontinuity: bool,
}

impl MonitorProcessor {
    pub fn new(noise: bool) -> Self {
        Self {
            capture: CaptureProcessor::new(noise, false),
            output_pts: None,
            expected_capture_pts: None,
            pending_discontinuity: true,
        }
    }

    pub fn process(
        &mut self,
        pcm: &[i16],
        capture_pts: u64,
        discontinuity: bool,
        noise: bool,
    ) -> Result<Option<MonitorPacket>, String> {
        let changed = self.capture.configure(noise);
        let gap = self
            .expected_capture_pts
            .is_some_and(|expected| expected.abs_diff(capture_pts) > 10_000_000);
        if discontinuity || gap {
            self.capture.reset();
        }
        if changed || discontinuity || gap {
            self.output_pts = None;
            self.pending_discontinuity = true;
        }
        let pts_ns = *self.output_pts.get_or_insert(capture_pts);
        self.expected_capture_pts =
            Some(capture_pts.saturating_add(pcm.len() as u64 * 1_000_000_000 / 48_000));
        let pcm = self.capture.process_samples(pcm)?;
        if pcm.is_empty() {
            return Ok(None);
        }
        let duration_ns = pcm.len() as u64 * 1_000_000_000 / 48_000;
        self.output_pts = Some(pts_ns.saturating_add(duration_ns));
        Ok(Some(MonitorPacket {
            pcm,
            pts_ns,
            duration_ns,
            discontinuity: std::mem::take(&mut self.pending_discontinuity),
        }))
    }
}

#[cfg(test)]
#[path = "processing_tests.rs"]
mod tests;
