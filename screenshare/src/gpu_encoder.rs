//! FFmpeg bridges desktop GPU APIs (including Windows AMD/Intel) to WebRTC's
//! encoded-frame source. Raw capture/preview remain independent of the encoder.
use crate::video_policy::Codec;
use libwebrtc::{
    video_frame::{EncodedFrameType, EncodedVideoCodec, EncodedVideoFrame},
    video_source::{native::NativeVideoSource, VideoResolution},
};
use std::{
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{mpsc, watch},
};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct AnnexB {
    bytes: Vec<u8>,
    hevc: bool,
}
impl AnnexB {
    fn push(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        self.bytes.extend_from_slice(bytes);
        if self.bytes.len() > 32 * 1024 * 1024 {
            return Err("GPU encoder packet exceeded the size limit.".into());
        }
        let mut delimiters = Vec::new();
        let mut i = 0;
        let mut picture = false;
        while i + 4 < self.bytes.len() {
            let start = if self.bytes[i..].starts_with(&[0, 0, 0, 1]) {
                4
            } else if self.bytes[i..].starts_with(&[0, 0, 1]) {
                3
            } else {
                i += 1;
                continue;
            };
            let kind = if self.hevc {
                (self.bytes[i + start] >> 1) & 63
            } else {
                self.bytes[i + start] & 31
            };
            if kind == if self.hevc { 35 } else { 9 } {
                // Some drivers insert an AUD even when the bitstream filter
                // also does. An AUD-only fragment is not a video frame.
                if delimiters.is_empty() || picture {
                    delimiters.push(i);
                    picture = false;
                }
            } else if if self.hevc {
                kind <= 31
            } else {
                (1..=5).contains(&kind)
            } {
                picture = true;
            }
            i += start + 1;
        }
        let mut frames = Vec::new();
        if delimiters.len() > 1 {
            let mut begin = 0;
            for &end in &delimiters[1..] {
                frames.push(self.bytes[begin..end].to_vec());
                begin = end;
            }
            self.bytes.drain(..begin);
        }
        Ok(frames)
    }
}
fn keyframe(bytes: &[u8], hevc: bool) -> bool {
    (0..bytes.len().saturating_sub(4)).any(|i| {
        let offset = if bytes[i..].starts_with(&[0, 0, 0, 1]) {
            4
        } else if bytes[i..].starts_with(&[0, 0, 1]) {
            3
        } else {
            return false;
        };
        let kind = if hevc {
            (bytes[i + offset] >> 1) & 63
        } else {
            bytes[i + offset] & 31
        };
        if hevc {
            (16..=21).contains(&kind)
        } else {
            kind == 5
        }
    })
}
#[derive(Default)]
struct Ivf {
    bytes: Vec<u8>,
    header: bool,
}
impl Ivf {
    fn push(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        self.bytes.extend_from_slice(bytes);
        if self.bytes.len() > 32 * 1024 * 1024 + 1024 {
            return Err("AV1 packet exceeded the size limit.".into());
        }
        if !self.header {
            if self.bytes.len() < 32 {
                return Ok(Vec::new());
            }
            if &self.bytes[..4] != b"DKIF"
                || &self.bytes[8..12] != b"AV01"
                || self.bytes[4..6] != [0, 0]
            {
                return Err("Invalid AV1 encoder header.".into());
            }
            let length = u16::from_le_bytes([self.bytes[6], self.bytes[7]]) as usize;
            if !(32..=1024).contains(&length) {
                return Err("Invalid AV1 encoder header size.".into());
            }
            if self.bytes.len() < length {
                return Ok(Vec::new());
            }
            self.bytes.drain(..length);
            self.header = true;
        }
        let mut frames = Vec::new();
        while self.bytes.len() >= 12 {
            let length = u32::from_le_bytes(self.bytes[..4].try_into().unwrap()) as usize;
            if length == 0 || length > 32 * 1024 * 1024 {
                return Err("Invalid AV1 frame size.".into());
            }
            if self.bytes.len() < length + 12 {
                break;
            }
            frames.push(self.bytes[12..12 + length].to_vec());
            self.bytes.drain(..12 + length);
        }
        Ok(frames)
    }
}
fn av1_keyframe(bytes: &[u8]) -> bool {
    // A new coded sequence carries its sequence header OBU. The encoder emits
    // one with every GOP.
    let mut at = 0;
    let mut sequence = false;
    let mut picture = false;
    while at < bytes.len() {
        let header = bytes[at];
        at += 1;
        if header & 0x81 != 0 {
            return false;
        }
        let kind = (header >> 3) & 15;
        if header & 4 != 0 {
            if at >= bytes.len() {
                return false;
            }
            at += 1;
        }
        if header & 2 == 0 {
            return false;
        }
        let mut length = 0usize;
        let mut end = false;
        for shift in (0..=49).step_by(7) {
            if at >= bytes.len() {
                return false;
            }
            let byte = bytes[at];
            at += 1;
            length |= ((byte & 127) as usize) << shift;
            if byte & 128 == 0 {
                end = true;
                break;
            }
        }
        if !end || length > bytes.len() - at {
            return false;
        }
        sequence |= kind == 1;
        picture |= matches!(kind, 3 | 6);
        at += length;
    }
    sequence && picture
}
fn is_keyframe(bytes: &[u8], codec: Codec) -> bool {
    if codec == Codec::Av1 {
        av1_keyframe(bytes)
    } else {
        keyframe(bytes, codec == Codec::Hevc)
    }
}
// FFmpeg is configured with a one-second GOP. Restarting it on every
// request can block the frame pump longer than waiting for the next key.
// Keep rate changes independent, including the initial bandwidth estimate.
fn restart_due(
    key_requested: bool,
    rate_changed: bool,
    since_restart: Duration,
    since_key: Duration,
) -> bool {
    let warmed = since_restart >= Duration::from_millis(300);
    let missed_gop = since_key >= Duration::from_millis(1100);
    (key_requested && warmed && (missed_gop || rate_changed))
        || (rate_changed && since_restart >= Duration::from_secs(2))
}

/// Keep high-rate streams responsive during encoder warm-up without pinning
/// them to the old 2 Mb/s ceiling. WebRTC still owns later congestion updates.
fn startup_bitrate(fps: u64, bitrate: u64) -> u64 {
    if fps > 60 {
        bitrate.min(8_000_000)
    } else {
        bitrate
    }
}

struct Running {
    child: tokio::process::Child,
    raw: mpsc::Sender<Arc<Vec<u8>>>,
    units: mpsc::Receiver<Vec<u8>>,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}
async fn launch(
    name: &str,
    codec: Codec,
    width: u32,
    height: u32,
    fps: u64,
    bitrate: u64,
    first: &[u8],
    cancel: &CancellationToken,
    device: Option<&str>,
) -> Option<(Running, Vec<u8>)> {
    let hevc = codec == Codec::Hevc;
    let mut cmd = tokio::process::Command::from(crate::process::command("ffmpeg"));
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-probesize",
        "32",
        "-analyzeduration",
        "0",
        "-f",
        "rawvideo",
        "-pixel_format",
        "yuv420p",
        "-video_size",
    ])
    .arg(format!("{width}x{height}"))
    .arg("-framerate")
    .arg(fps.to_string())
    .args(["-i", "pipe:0", "-an"]);
    if name.ends_with("_vaapi") {
        cmd.arg("-vaapi_device")
            .arg(device.unwrap_or("/dev/dri/renderD128"))
            .args(["-vf", "format=nv12,hwupload", "-async_depth", "1"]);
    }
    cmd.args(["-c:v", name, "-b:v"])
        .arg(bitrate.to_string())
        .arg("-maxrate")
        .arg(bitrate.to_string())
        .arg("-bufsize")
        .arg((bitrate / 2).max(100_000).to_string())
        .args(["-bf", "0", "-g"])
        .arg(fps.to_string());
    if name.ends_with("_amf") {
        cmd.args([
            "-usage",
            "ultralowlatency",
            "-quality",
            "speed",
            "-async_depth",
            "1",
        ]);
        if codec == Codec::Av1 {
            cmd.args(["-header_insertion_mode", "gop"]);
        }
    }
    if name.ends_with("_nvenc") {
        cmd.args(["-preset", "p1", "-tune", "ull", "-zerolatency", "1"]);
    }
    if name.ends_with("_qsv") {
        cmd.args([
            "-preset",
            "veryfast",
            "-look_ahead",
            "0",
            "-async_depth",
            "1",
        ]);
    }
    if codec == Codec::H264 {
        cmd.args([
            "-profile:v",
            if name.ends_with("_amf") || name.ends_with("_vaapi") {
                "constrained_baseline"
            } else {
                "baseline"
            },
        ]);
    }
    if codec == Codec::Hevc {
        // AMF already emits VPS/SPS/PPS. hevc_metadata=aud=insert tries to
        // rebuild extradata from that stream and rejects valid AMF output.
        // Ask the encoder for AUD directly instead.
        cmd.args(["-aud", "1"]);
    }
    if codec == Codec::H264 {
        cmd.args([
            "-bsf:v",
            "filter_units=remove_types=9,h264_metadata=aud=insert",
        ]);
    }
    cmd.args([
        "-flush_packets",
        "1",
        "-f",
        match codec {
            Codec::H264 => "h264",
            Codec::Hevc => "hevc",
            Codec::Av1 => "ivf",
        },
        "pipe:1",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    let mut child = cmd.spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let (raw, mut frames) = mpsc::channel::<Arc<Vec<u8>>>(2);
    let (tx, units) = mpsc::channel(4);
    let writer_cancel = cancel.clone();
    tokio::spawn(async move {
        loop {
            let frame = tokio::select! {biased;_=writer_cancel.cancelled()=>break,v=frames.recv()=>match v{Some(v)=>v,None=>break}};
            if tokio::select! {biased;_=writer_cancel.cancelled()=>true,r=stdin.write_all(&frame)=>r.is_err()}
            {
                break;
            }
        }
    });
    let reader_cancel = cancel.clone();
    tokio::spawn(async move {
        let mut parser = AnnexB {
            hevc,
            ..Default::default()
        };
        let mut ivf = Ivf::default();
        let mut bytes = vec![0; 65536];
        loop {
            let count = tokio::select! {biased;_=reader_cancel.cancelled()=>break,n=stdout.read(&mut bytes)=>match n{Ok(n)if n>0=>n,_=>break}};
            let Ok(packets) = (if codec == Codec::Av1 {
                ivf.push(&bytes[..count])
            } else {
                parser.push(&bytes[..count])
            }) else {
                break;
            };
            for packet in packets {
                if tokio::select! {biased;_=reader_cancel.cancelled()=>true,r=tx.send(packet)=>r.is_err()}
                {
                    return;
                }
            }
        }
    });
    let mut running = Running { child, raw, units };
    // A second AUD closes the first access unit. Both are the same consented
    // initial frame; no desktop is opened by the encoder itself.
    let first = Arc::new(first.to_vec());
    for _ in 0..3 {
        running.raw.send(Arc::clone(&first)).await.ok()?;
    }
    let packet = tokio::select! {biased;_=cancel.cancelled()=>return None,r=tokio::time::timeout(Duration::from_secs(4),running.units.recv())=>r.ok().flatten()?};
    if !is_keyframe(&packet, codec) {
        return None;
    }
    Some((running, packet))
}
pub struct Encoder {
    pub source: NativeVideoSource,
    pub name: String,
    pub input: mpsc::Sender<Vec<u8>>,
    activate: watch::Sender<bool>,
    cancel: CancellationToken,
}
impl Drop for Encoder {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
impl Encoder {
    pub fn activate(&self) {
        let _ = self.activate.send(true);
    }
    pub async fn start(
        codec: Codec,
        width: u32,
        height: u32,
        fps: u64,
        bitrate: u64,
        first: &[u8],
        stop: &CancellationToken,
    ) -> Option<Self> {
        let prefix = match codec {
            Codec::H264 => "h264",
            Codec::Hevc => "hevc",
            Codec::Av1 => "av1",
        };
        let suffixes = if cfg!(windows) {
            vec!["amf", "nvenc", "qsv"]
        } else {
            vec!["vaapi", "nvenc", "qsv"]
        };
        let mut candidates = Vec::new();
        for suffix in suffixes {
            let name = format!("{prefix}_{suffix}");
            if suffix == "vaapi" {
                let mut devices: Vec<_> = std::fs::read_dir("/dev/dri")
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .strip_prefix("renderD")
                            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                    })
                    .map(|e| e.path().to_string_lossy().into_owned())
                    .collect();
                devices.sort();
                devices.truncate(16);
                for device in devices {
                    candidates.push((name.clone(), Some(device)));
                }
            } else {
                candidates.push((name, None));
            }
        }
        for (name, device) in candidates {
            if stop.is_cancelled() {
                return None;
            }
            let cancel = stop.child_token();
            // The requested rate is a ceiling. Until WebRTC reports bandwidth,
            // a full-rate keyframe can fill its pacer for several seconds.
            let bitrate_ceiling = bitrate;
            let bitrate = startup_bitrate(fps, bitrate);
            let Some((mut running, first_packet)) = launch(
                &name,
                codec,
                width,
                height,
                fps,
                bitrate,
                first,
                &cancel,
                device.as_deref(),
            )
            .await
            else {
                cancel.cancel();
                continue;
            };
            let source = NativeVideoSource::new_encoded(VideoResolution { width, height });
            let sender = source.clone();
            let (input, mut frames) = mpsc::channel::<Vec<u8>>(2);
            let (activate, mut active) = watch::channel(false);
            let worker_cancel = cancel.clone();
            let worker_name = name.clone();
            let worker_device = device;
            let mut last_frame = Arc::new(first.to_vec());
            tokio::spawn(async move {
                while !*active.borrow() {
                    if tokio::select! {biased;_=worker_cancel.cancelled()=>true,r=active.changed()=>r.is_err()}
                    {
                        return;
                    }
                }
                let mut packet = Some(first_packet);
                let mut bitrate = bitrate;
                let mut restarted = Instant::now();
                let mut last_key = restarted;
                let mut pending_key = false;
                let mut pending_rate = bitrate;
                let mut controls = tokio::time::interval(Duration::from_millis(100));
                let mut upgrade = None;
                loop {
                    if let Some(bytes) = packet.take() {
                        let key = is_keyframe(&bytes, codec);
                        if key {
                            last_key = Instant::now();
                            pending_key = false;
                        }
                        let frame = EncodedVideoFrame {
                            codec: match codec {
                                Codec::H264 => EncodedVideoCodec::H264,
                                Codec::Hevc => EncodedVideoCodec::H265,
                                Codec::Av1 => EncodedVideoCodec::AV1,
                            },
                            payload: &bytes,
                            timestamp_us: std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_micros() as i64,
                            frame_type: if key {
                                EncodedFrameType::Key
                            } else {
                                EncodedFrameType::Delta
                            },
                            resolution: VideoResolution { width, height },
                            frame_metadata: None,
                        };
                        sender.capture_encoded_frame(&frame);
                    }
                    tokio::select! {
                        biased;_=worker_cancel.cancelled()=>break,
                        result = async { upgrade.as_mut().unwrap().await }, if upgrade.is_some() => {
                            upgrade = None;
                            restarted = Instant::now();
                            if let Some((rate, (next, first))) = result {
                                // The estimate can fall while the new encoder is warming up.
                                if rate <= pending_rate + pending_rate / 4 {
                                    running = next;
                                    packet = Some(first);
                                    bitrate = rate;
                                }
                            }
                        },
                        unit = running.units.recv() => match unit {
                            Some(unit) => packet = Some(unit),
                            None => { worker_cancel.cancel(); break; }
                        },
                        _ = controls.tick() => {
                            pending_key |= sender.take_keyframe_request();
                            // WebRTC reports the observed input cadence here. Feeding a
                            // transient drop back into FFmpeg limits all future samples.
                            // Capture owns cadence; congestion control owns bitrate.
                            if let Some(rate) = sender.take_rate_control_request() {
                                if rate.target_bitrate_bps > 0 {
                                    pending_rate = rate.target_bitrate_bps.clamp(100_000, 40_000_000)
                                        .min(bitrate_ceiling);
                                }
                            }
                            let changed = pending_rate.abs_diff(bitrate) > bitrate / 4;
                            if restart_due(pending_key, changed, restarted.elapsed(), last_key.elapsed()) {
                                if fps > 60 && pending_rate > bitrate && changed {
                                    // Keep the old stream live until the higher-rate encoder
                                    // has a usable keyframe. A busy GPU can reject a second session.
                                    if upgrade.is_none() {
                                        let raw = last_frame.clone();
                                        let rate = pending_rate;
                                        let name = &worker_name;
                                        let stop = &worker_cancel;
                                        let device = worker_device.as_deref();
                                        upgrade = Some(Box::pin(async move {
                                            launch(name, codec, width, height, fps, rate, &raw, stop, device)
                                                .await.map(|next| (rate, next))
                                        }));
                                    }
                                    continue;
                                }
                                upgrade = None;
                                let _ = running.child.kill().await;
                                let _ = running.child.wait().await;
                                match launch(&worker_name, codec, width, height, fps, pending_rate,
                                    &last_frame, &worker_cancel, worker_device.as_deref()).await {
                                    Some((next, first)) => {
                                        running = next;
                                        packet = Some(first);
                                        bitrate = pending_rate;
                                        pending_key = false;
                                        restarted = Instant::now();
                                    }
                                    None => { worker_cancel.cancel(); break; }
                                }
                            }
                        },
                        raw = frames.recv() => match raw {
                            Some(raw) => {
                                last_frame = Arc::new(raw);
                                if let Ok(slot) = running.raw.try_reserve() {
                                    slot.send(Arc::clone(&last_frame));
                                }
                            }
                            None => break,
                        },
                    }
                }
            });
            return Some(Self {
                source,
                name,
                input,
                activate,
                cancel,
            });
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn high_rate_startup_does_not_stay_blurry_at_two_megabits() {
        assert_eq!(startup_bitrate(60, 40_000_000), 40_000_000);
        assert_eq!(startup_bitrate(120, 40_000_000), 8_000_000);
        assert_eq!(startup_bitrate(120, 4_000_000), 4_000_000);
    }
    #[test]
    fn key_request_near_next_gop_keeps_encoder_alive_but_stalls_and_rate_changes_recover() {
        let age = Duration::from_secs(5);
        assert!(!restart_due(true, false, age, Duration::from_millis(910)));
        assert!(restart_due(true, false, age, Duration::from_millis(1100)));
        assert!(!restart_due(false, false, age, age));
        assert!(restart_due(false, true, age, Duration::ZERO));
        assert!(restart_due(
            true,
            true,
            Duration::from_millis(350),
            Duration::ZERO
        ));
        assert!(!restart_due(
            true,
            true,
            Duration::from_millis(50),
            Duration::ZERO
        ));
    }
    #[test]
    fn annex_b_preserves_headers_and_handles_split_delimiters() {
        let bytes = [
            0, 0, 0, 1, 9, 0, 0, 0, 1, 7, 8, 0, 0, 1, 5, 42, 0, 0, 0, 1, 9, 0, 0, 1, 1, 43, 0, 0,
            1, 9, 0,
        ];
        let mut parser = AnnexB::default();
        let mut packets = Vec::new();
        for b in bytes {
            packets.extend(parser.push(&[b]).unwrap());
        }
        assert_eq!(packets.len(), 2);
        assert!(keyframe(&packets[0], false));
        assert!(!keyframe(&packets[1], false));
        assert_eq!(
            packets[0],
            [0, 0, 0, 1, 9, 0, 0, 0, 1, 7, 8, 0, 0, 1, 5, 42]
        );
    }
    #[test]
    fn hevc_identifies_idr_and_rejects_unbounded_packets() {
        assert!(keyframe(&[0, 0, 0, 1, 19 << 1, 1], true));
        let mut parser = AnnexB::default();
        assert!(parser.push(&vec![1; 32 * 1024 * 1024 + 1]).is_err());
    }
    #[test]
    fn duplicate_driver_aud_does_not_become_an_empty_frame() {
        let mut parser = AnnexB::default();
        let packets = parser
            .push(&[
                0, 0, 0, 1, 9, 16, 0, 0, 1, 9, 16, 0, 0, 1, 7, 1, 0, 0, 1, 5, 2, 0, 0, 1, 9, 16,
            ])
            .unwrap();
        assert_eq!(packets.len(), 1);
        assert!(keyframe(&packets[0], false));
    }
    #[test]
    fn av1_ivf_handles_partial_frames_and_validates_sequence_headers() {
        let mut header = vec![0; 32];
        header[..4].copy_from_slice(b"DKIF");
        header[6] = 32;
        header[8..12].copy_from_slice(b"AV01");
        let payload = [0x12, 0, 0x0a, 2, 0x44, 0x55, 0x32, 1, 0x01];
        let mut stream = header;
        stream.extend((payload.len() as u32).to_le_bytes());
        stream.extend([0; 8]);
        stream.extend(payload);
        let mut parser = Ivf::default();
        let mut packets = Vec::new();
        for byte in stream {
            packets.extend(parser.push(&[byte]).unwrap());
        }
        assert_eq!(packets, [payload.to_vec()]);
        assert!(av1_keyframe(&packets[0]));
        assert!(!av1_keyframe(&[0x32, 1, 1]));
        assert!(!av1_keyframe(&[0x0a, 127, 1]));
        assert!(Ivf::default().push(&[0; 32]).is_err());
    }
    #[tokio::test]
    #[ignore = "Requires a GPU encoder; uses only owned synthetic pixels, no capture or GUI"]
    async fn hardware_access_unit_decodes() {
        let codec = match std::env::var("FLINT_GPU_CODEC").as_deref() {
            Ok("hevc") => Codec::Hevc,
            Ok("av1") => Codec::Av1,
            _ => Codec::H264,
        };
        // AMD AMF rejects tiny HEVC surfaces such as 320x240 with
        // AMF_OUT_OF_RANGE. Use the smallest normal capture profile instead.
        let (width, height) = (640u32, 360u32);
        let stop = CancellationToken::new();
        let mut first = vec![128; width as usize * height as usize * 3 / 2];
        for (y, row) in first[..(width * height) as usize]
            .chunks_mut(width as usize)
            .enumerate()
        {
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = ((x + y) % 180 + 30) as u8;
            }
        }
        let prefix = match codec {
            Codec::H264 => "h264",
            Codec::Hevc => "hevc",
            Codec::Av1 => "av1",
        };
        let names = if cfg!(windows) {
            [
                format!("{prefix}_amf"),
                format!("{prefix}_nvenc"),
                format!("{prefix}_qsv"),
            ]
        } else {
            [
                format!("{prefix}_vaapi"),
                format!("{prefix}_nvenc"),
                format!("{prefix}_qsv"),
            ]
        };
        let mut selected = None;
        for name in names {
            if let Some((running, packet)) = launch(
                &name,
                codec,
                width,
                height,
                30,
                2_000_000,
                &first,
                &stop,
                None,
            )
            .await
            {
                selected = Some((name, running, packet));
                break;
            }
        }
        let (name, _running, packet) = selected.expect("No hardware encoder available");
        let (input_format, encoded) = if codec == Codec::Av1 {
            // launch() removes the IVF container before returning an access
            // unit. Re-wrap the first AV1 unit so FFmpeg's decoder receives a
            // valid sequence header and frame record.
            let mut ivf = vec![0u8; 32];
            ivf[..4].copy_from_slice(b"DKIF");
            ivf[6..8].copy_from_slice(&32u16.to_le_bytes());
            ivf[8..12].copy_from_slice(b"AV01");
            ivf[12..14].copy_from_slice(&(width as u16).to_le_bytes());
            ivf[14..16].copy_from_slice(&(height as u16).to_le_bytes());
            ivf[16..20].copy_from_slice(&30u32.to_le_bytes());
            ivf[20..24].copy_from_slice(&1u32.to_le_bytes());
            ivf[24..28].copy_from_slice(&1u32.to_le_bytes());
            ivf.extend((packet.len() as u32).to_le_bytes());
            ivf.extend([0; 8]);
            ivf.extend(packet);
            ("ivf", ivf)
        } else {
            (
                match codec {
                    Codec::H264 => "h264",
                    Codec::Hevc => "hevc",
                    Codec::Av1 => unreachable!(),
                },
                packet,
            )
        };
        let mut command = tokio::process::Command::from(crate::process::command("ffmpeg"));
        let mut decoder = command
            .args([
                "-v",
                "error",
                "-f",
                input_format,
                "-i",
                "pipe:0",
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "pipe:1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut stdin = decoder.stdin.take().unwrap();
        stdin.write_all(&encoded).await.unwrap();
        drop(stdin);
        let decoded = tokio::time::timeout(Duration::from_secs(10), decoder.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert!(
            decoded.status.success(),
            "{}",
            String::from_utf8_lossy(&decoded.stderr)
        );
        assert_eq!(decoded.stdout.len(), width as usize * height as usize * 3);
        assert!(decoded.stdout.windows(3).any(|v| v[0] > 30));
        stop.cancel();
        println!("PASS: {name} encoded {codec:?} synthetic pixels; first access unit decoded at {width}x{height}");
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "Requires the owned loopback SFU and a GPU; synthetic frames only"]
    async fn hardware_frames_reach_a_real_receiver() {
        use futures_util::StreamExt;
        use libwebrtc::{
            video_frame::VideoBuffer, video_source::RtcVideoSource,
            video_stream::native::NativeVideoStream,
        };
        use livekit::{
            track::{LocalTrack, LocalVideoTrack, RemoteTrack},
            Room, RoomEvent, RoomOptions,
        };
        let codec = match std::env::var("FLINT_OWNED_VIDEO_CODEC").as_deref() {
            Ok("av1") => Codec::Av1,
            Ok("hevc") => Codec::Hevc,
            _ => Codec::H264,
        };
        let sender_token =
            std::env::var("FLINT_OWNED_VIDEO_SENDER").expect("Owned fixture grant required");
        let receiver_token =
            std::env::var("FLINT_OWNED_VIDEO_RECEIVER").expect("Owned fixture grant required");
        let (sender, _) = Room::connect(
            "ws://127.0.0.1:17980",
            &sender_token,
            RoomOptions::default(),
        )
        .await
        .unwrap();
        let (receiver, mut events) = Room::connect(
            "ws://127.0.0.1:17980",
            &receiver_token,
            RoomOptions::default(),
        )
        .await
        .unwrap();
        let stop = CancellationToken::new();
        let sustained = std::env::var("FLINT_OWNED_FPS").as_deref() == Ok("60");
        let (width, height, fps, bitrate) = if sustained {
            (1920, 1080, 60, 40_000_000)
        } else {
            (320, 240, 30, 2_000_000)
        };
        let pixels = (width * height) as usize;
        let mut raw = vec![128; pixels * 3 / 2];
        for (y, row) in raw[..pixels].chunks_mut(width as usize).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = ((x + y) % 180 + 30) as u8;
            }
        }
        let encoder = Encoder::start(codec, width, height, fps, bitrate, &raw, &stop)
            .await
            .expect("Hardware encoder required");
        let track = LocalVideoTrack::create_video_track(
            "owned-gpu",
            RtcVideoSource::Native(encoder.source.clone()),
        );
        let encoder_name = encoder.name.clone();
        let mut options =
            crate::video_policy::publish_options(codec, width, height, fps, bitrate, false);
        options.video_encoder = livekit::options::VideoEncoderBackend::PreEncoded;
        sender
            .local_participant()
            .publish_track(LocalTrack::Video(track.clone()), options)
            .await
            .unwrap();
        encoder.activate();
        let input = encoder.input.clone();
        let feed_stop = stop.clone();
        let drops = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let lost = drops.clone();
        let feed = tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_secs_f64(1.0 / fps as f64));
            loop {
                tokio::select! {biased;_=feed_stop.cancelled()=>break,_=timer.tick()=>{}}
                raw[..pixels].rotate_left(width as usize * 4);
                if input.try_send(raw.clone()).is_err() {
                    lost.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        });
        let video = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                if let Some(RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(video),
                    ..
                }) = events.recv().await
                {
                    break video;
                }
            }
        })
        .await
        .unwrap();
        let mut decoded = NativeVideoStream::new(video.rtc_track());
        let mut frames = 0;
        let mut tail_start = None;
        tokio::time::timeout(
            Duration::from_secs(if sustained { 40 } else { 15 }),
            async {
                let start = Instant::now();
                let mut last = 0;
                let mut prev = 0;
                let mut sampler = crate::media_stats::Sampler::default();
                while if sustained { last < 30 } else { frames < 12 } {
                    let frame = decoded.next().await.expect("Decoded frame required");
                    let buffer = frame.buffer.to_i420();
                    assert_eq!(buffer.width(), width);
                    assert_eq!(buffer.height(), height);
                    assert!(buffer.data().0.iter().any(|v| *v > 40));
                    frames += 1;
                    if start.elapsed().as_secs() > last {
                        last = start.elapsed().as_secs();
                        let sample = sampler.sample(&track.get_stats().await.unwrap());
                        println!(
                            "fps t={last} decoded={} encoded={:?} target={:?} actual={:?} drops={}",
                            frames - prev,
                            sample.encoded_fps,
                            sample.target_bitrate_bps,
                            sample.bitrate_bps,
                            drops.load(std::sync::atomic::Ordering::Relaxed)
                        );
                        if last >= 20 && tail_start.is_none() {
                            tail_start = Some((Instant::now(), frames));
                        }
                        prev = frames;
                    }
                }
            },
        )
        .await
        .unwrap();
        if sustained {
            let (time, initial) = tail_start.expect("sustained sample");
            let rate = (frames - initial) as f64 / time.elapsed().as_secs_f64();
            println!("fps final_window={rate:.1}");
            assert!(
                rate >= 40.0,
                "Sustained frame rate collapsed to {rate:.1} FPS"
            );
        }
        let reports = track.get_stats().await.unwrap();
        let stats = crate::media_stats::Sampler::default().sample(&reports);
        assert!(
            stats.frames_encoded >= 12,
            "Encoded RTP statistics required"
        );
        assert_eq!(stats.codec.as_deref(), Some(codec.mime()));
        stop.cancel();
        drop(encoder);
        feed.await.unwrap();
        sender.close().await.unwrap();
        receiver.close().await.unwrap();
        println!("PASS: {encoder_name} -> pre-encoded WebRTC -> owned SFU -> real decoder: {frames} frames, encoded={}",stats.frames_encoded);
    }
}
