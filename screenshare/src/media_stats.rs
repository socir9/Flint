//! Statistics from the active RTP sender. No UI preference is a measured value.
use libwebrtc::stats::RtcStats;
#[derive(Clone, Debug, Default)]
pub struct MediaStats {
    pub codec: Option<String>,
    pub encoder: Option<String>,
    pub decoder: Option<String>,
    pub efficient_encoder: Option<bool>,
    pub bitrate_bps: Option<u64>,
    pub target_bitrate_bps: Option<u64>,
    pub encoded_fps: Option<f32>,
    pub capture_fps: Option<f32>,
    pub receive_fps: Option<f32>,
    pub packets_sent: Option<u64>,
    pub packets_lost: Option<u64>,
    pub jitter_ms: Option<f64>,
    pub rtt_ms: Option<u64>,
    pub resolution: Option<(u32, u32)>,
    pub fallback: Option<String>,
    pub status: String,
    pub frames_encoded: u32,
    pub dropped: u64,
}
#[derive(Default)]
pub struct Sampler {
    previous: Option<(String, i64, u64, u32)>,
}
impl Sampler {
    pub fn sample(&mut self, reports: &[RtcStats]) -> MediaStats {
        let mut sample = MediaStats::default();
        let Some(out) = reports.iter().find_map(|r| match r {
            RtcStats::OutboundRtp(s) if s.stream.kind == "video" => Some(s),
            _ => None,
        }) else {
            return self.received(reports);
        };
        let codec = reports.iter().find_map(|r| match r {
            RtcStats::Codec(c) if c.rtc.id == out.stream.codec_id => {
                Some(c.codec.mime_type.to_ascii_lowercase())
            }
            _ => None,
        });
        sample.codec = codec;
        sample.frames_encoded = out.outbound.frames_encoded;
        sample.packets_sent = Some(out.sent.packets_sent);
        if out.outbound.frames_encoded > 0 {
            sample.encoder = (!out.outbound.encoder_implementation.is_empty())
                .then(|| out.outbound.encoder_implementation.clone());
            // SDK defaults missing booleans to false; only positive evidence is meaningful.
            sample.efficient_encoder = out.outbound.power_efficient_encoder.then_some(true);
            sample.resolution = (out.outbound.frame_width > 0 && out.outbound.frame_height > 0)
                .then_some((out.outbound.frame_width, out.outbound.frame_height));
        }
        sample.target_bitrate_bps =
            (out.outbound.target_bitrate > 0.0).then_some(out.outbound.target_bitrate as u64);
        if let Some((id, time, bytes, frames)) = self.previous.as_ref() {
            let dt = out.rtc.timestamp - *time; // libwebrtc RTCStats timestamps are microseconds
            if id == &out.rtc.id
                && dt > 0
                && out.sent.bytes_sent >= *bytes
                && out.outbound.frames_encoded >= *frames
            {
                sample.bitrate_bps =
                    Some(((out.sent.bytes_sent - *bytes) as f64 * 8_000_000.0 / dt as f64) as u64);
                sample.encoded_fps =
                    Some((out.outbound.frames_encoded - *frames) as f32 * 1_000_000.0 / dt as f32);
            }
        }
        self.previous = Some((
            out.rtc.id.clone(),
            out.rtc.timestamp,
            out.sent.bytes_sent,
            out.outbound.frames_encoded,
        ));
        if let Some(remote) = reports.iter().find_map(|r| match r {
            RtcStats::RemoteInboundRtp(s) if s.remote_inbound.local_id == out.rtc.id => Some(s),
            _ => None,
        }) {
            sample.packets_lost = Some(remote.received.packets_lost.max(0) as u64);
            sample.jitter_ms = Some(remote.received.jitter * 1000.0);
            sample.rtt_ms = (remote.remote_inbound.round_trip_time_measurements > 0)
                .then_some((remote.remote_inbound.round_trip_time * 1000.0) as u64);
        }
        sample
    }
    pub fn received(&mut self, reports: &[RtcStats]) -> MediaStats {
        let mut sample = MediaStats::default();
        let Some(input) = reports.iter().find_map(|r| match r {
            RtcStats::InboundRtp(s) if s.stream.kind == "video" => Some(s),
            _ => None,
        }) else {
            self.previous = None;
            return sample;
        };
        sample.codec = reports.iter().find_map(|r| match r {
            RtcStats::Codec(c) if c.rtc.id == input.stream.codec_id => {
                Some(c.codec.mime_type.to_ascii_lowercase())
            }
            _ => None,
        });
        if input.inbound.frames_decoded > 0 {
            sample.decoder = (!input.inbound.decoder_implementation.is_empty())
                .then(|| input.inbound.decoder_implementation.clone());
            sample.efficient_encoder = input.inbound.power_efficient_decoder.then_some(true);
            sample.resolution = (input.inbound.frame_width > 0 && input.inbound.frame_height > 0)
                .then_some((input.inbound.frame_width, input.inbound.frame_height));
        }
        sample.packets_lost = Some(input.received.packets_lost.max(0) as u64);
        sample.jitter_ms = Some(input.received.jitter * 1000.0);
        sample.dropped = input.inbound.frames_dropped as u64;
        if let Some((id, time, bytes, frames)) = &self.previous {
            let dt = input.rtc.timestamp - time;
            if id == &input.rtc.id
                && dt > 0
                && input.inbound.bytes_received >= *bytes
                && input.inbound.frames_decoded >= *frames
            {
                sample.bitrate_bps = Some(
                    ((input.inbound.bytes_received - bytes) as f64 * 8_000_000.0 / dt as f64)
                        as u64,
                );
                sample.receive_fps =
                    Some((input.inbound.frames_decoded - frames) as f32 * 1_000_000.0 / dt as f32);
            }
        }
        self.previous = Some((
            input.rtc.id.clone(),
            input.rtc.timestamp,
            input.inbound.bytes_received,
            input.inbound.frames_decoded,
        ));
        sample.status = "Receiving video; decode metrics from WebRTC".into();
        sample
    }
}
impl MediaStats {
    pub fn label(&self) -> String {
        let num = |n: Option<u64>| n.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
        let fps = |n: Option<f32>| n.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        format!("{} · {} · {}\nTarget: {} bps · Actual: {} bps · Local capture/encode/decode FPS: {}/{}/{}\nRTT: {} ms · Loss: {} packets · Jitter: {} ms · Dropped frames: {}\n{} · {}{}",
            self.codec.as_deref().unwrap_or("Codec unconfirmed"),self.encoder.as_deref().or(self.decoder.as_deref()).unwrap_or("Encoder/decoder unknown"),self.resolution.map(|(w,h)|format!("{w}×{h}")).unwrap_or_else(||"Resolution unknown".into()),num(self.target_bitrate_bps),num(self.bitrate_bps),fps(self.capture_fps),fps(self.encoded_fps),fps(self.receive_fps),num(self.rtt_ms),num(self.packets_lost),self.jitter_ms.map(|v|format!("{v:.2}")).unwrap_or_else(||"—".into()),self.dropped,
            if self.encoder.as_deref().is_some_and(|name| name.starts_with("FFmpeg ") && name.ends_with(" (GPU)")) {"Hardware encoder (GPU)"}else if self.encoder.as_deref().is_some_and(|name| name == "OpenH264" || name == "libaom") {"Software encoder (CPU)"}else if self.efficient_encoder==Some(true){"Power-efficient media implementation reported by WebRTC"}else{"Hardware acceleration unconfirmed"},self.status,self.fallback.as_ref().map(|s|format!(" · {s}")).unwrap_or_default())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receiver_reports_decoder_and_measured_decode_rate() {
        let report =
            |time, bytes, frames| {
                RtcStats::InboundRtp(serde_json::from_value(serde_json::json!({
            "id":"receive-video", "timestamp":time, "kind":"video", "bytesReceived":bytes,
            "framesDecoded":frames, "decoderImplementation":"fixture-decoder",
            "frameWidth":1920, "frameHeight":1080, "packetsLost":3, "jitter":0.004
        })).unwrap())
            };
        let mut sampler = Sampler::default();
        assert!(sampler
            .received(&[report(1_000_000, 100, 2)])
            .receive_fps
            .is_none());
        let measured = sampler.received(&[report(2_000_000, 100_100, 62)]);
        assert_eq!(measured.receive_fps, Some(60.0));
        assert_eq!(measured.bitrate_bps, Some(800_000));
        assert_eq!(measured.decoder.as_deref(), Some("fixture-decoder"));
        assert_eq!(measured.resolution, Some((1920, 1080)));
        assert_eq!(measured.packets_lost, Some(3));
        assert_eq!(measured.jitter_ms, Some(4.0));
        assert_eq!(
            measured.efficient_encoder, None,
            "default false cannot establish hardware status"
        );
    }
    #[test]
    fn measured_rate_uses_sender_identity_and_microseconds() {
        let report = |time, bytes, frames, id: &str| {
            RtcStats::OutboundRtp(serde_json::from_value(serde_json::json!({"id":id,"timestamp":time,"kind":"video","bytesSent":bytes,"framesEncoded":frames})).unwrap())
        };
        let mut sampler = Sampler::default();
        assert!(sampler
            .sample(&[report(1_000_000, 100, 2, "a")])
            .bitrate_bps
            .is_none());
        let sample = sampler.sample(&[report(2_000_000, 100_100, 62, "a")]);
        assert_eq!(sample.bitrate_bps, Some(800_000));
        assert_eq!(sample.encoded_fps, Some(60.0));
        assert!(sampler
            .sample(&[report(3_000_000, 5, 1, "b")])
            .bitrate_bps
            .is_none());
        assert!(sampler.sample(&[]).codec.is_none());
    }
}
