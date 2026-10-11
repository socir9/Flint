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
impl MediaStats {
    pub fn label(&self) -> String {
        let num = |n: Option<u64>| n.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
        let fps = |n: Option<f32>| n.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        format!("{} · {} · {}\nTarget: {} bps · Actual: {} bps · Local capture/encode/decode FPS: {}/{}/{}\nRTT: {} ms · Loss: {} packets · Jitter: {} ms · Dropped frames: {}\n{} · {}{}",
            self.codec.as_deref().unwrap_or("Codec unconfirmed"),self.encoder.as_deref().or(self.decoder.as_deref()).unwrap_or("Encoder/decoder unknown"),self.resolution.map(|(w,h)|format!("{w}×{h}")).unwrap_or_else(||"Resolution unknown".into()),num(self.target_bitrate_bps),num(self.bitrate_bps),fps(self.capture_fps),fps(self.encoded_fps),fps(self.receive_fps),num(self.rtt_ms),num(self.packets_lost),self.jitter_ms.map(|v|format!("{v:.2}")).unwrap_or_else(||"—".into()),self.dropped,
            if self.encoder.as_deref().is_some_and(|name| name == "OpenH264" || name == "libaom") {"Software encoder (CPU)"}else if self.efficient_encoder==Some(true){"Power-efficient media implementation reported by WebRTC"}else{"Hardware acceleration unconfirmed"},self.status,self.fallback.as_ref().map(|s|format!(" · {s}")).unwrap_or_default())
    }
}
