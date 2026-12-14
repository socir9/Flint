//! Outgoing codec policy. Receiving VP9 remains the SDK's responsibility.
use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoderBackend, VideoEncoding};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    H264,
    #[serde(rename = "hevc", alias = "h265")]
    Hevc,
    Av1,
}
impl Codec {
    pub const ALL: [Self; 3] = [Self::H264, Self::Hevc, Self::Av1];
    pub fn setting(value: &str) -> Result<Self, String> {
        match value.to_ascii_lowercase().as_str() {
            "h264" | "vp9" => Ok(Self::H264), // migrate retired outgoing preference
            "hevc" | "h265" => Ok(Self::Hevc),
            "av1" => Ok(Self::Av1),
            _ => Err("Invalid outgoing video codec.".into()),
        }
    }
    pub fn sdk(self) -> VideoCodec {
        match self {
            Self::H264 => VideoCodec::H264,
            Self::Hevc => VideoCodec::H265,
            Self::Av1 => VideoCodec::AV1,
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Self::H264 => "video/h264",
            Self::Hevc => "video/h265",
            Self::Av1 => "video/av1",
        }
    }
}
/// Do not infer receiver support from the publisher/SFU's successful offer.
pub fn choose(
    requested: Codec,
    send: &[Codec],
    receivers: &[Vec<Codec>],
) -> Result<(Codec, Option<&'static str>), String> {
    if receivers.is_empty() {
        return Err("Wait for a receiver before sharing video.".into());
    }
    let common =
        |codec| send.contains(&codec) && receivers.iter().all(|receive| receive.contains(&codec));
    if common(requested) {
        return Ok((requested, None));
    }
    if common(Codec::H264) {
        return Ok((
            Codec::H264,
            Some("Requested codec unavailable at sender or receiver; using H.264."),
        ));
    }
    Err("No common video codec. H.264 fallback is unavailable.".into())
}
/// A ceiling, not a fixed bitrate: WebRTC congestion control remains enabled.
/// Scale the SDK's quality preset by the requested frame rate, bounded at 40 Mbps.
pub fn bitrate_limit(
    width: u32,
    height: u32,
    fps: u64,
    requested: u64,
    codec: Codec,
    camera: bool,
) -> u64 {
    if requested != 0 {
        return requested.clamp(100_000, 40_000_000);
    }
    let preset =
        livekit::options::compute_appropriate_encoding(!camera, width, height, codec.sdk());
    ((preset.max_bitrate as f64 * fps.clamp(1, 120) as f64 / preset.max_framerate.max(1.0)).ceil()
        as u64)
        .clamp(2_000_000, 40_000_000)
}
pub fn publish_options(
    codec: Codec,
    width: u32,
    height: u32,
    fps: u64,
    bitrate: u64,
    camera: bool,
) -> TrackPublishOptions {
    TrackPublishOptions {
        source: if camera {
            livekit::track::TrackSource::Camera
        } else {
            livekit::track::TrackSource::Screenshare
        },
        video_codec: codec.sdk(),
        video_encoder: VideoEncoderBackend::Hardware,
        video_encoding: Some(VideoEncoding {
            max_bitrate: bitrate_limit(width, height, fps, bitrate, codec, camera),
            max_framerate: fps.clamp(1, 120) as f64,
        }),
        simulcast: false,
        ..Default::default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_publication_are_explicit() {
        assert_eq!(Codec::setting("vp9").unwrap(), Codec::H264);
        assert!(Codec::setting("bad").is_err());
        for codec in Codec::ALL {
            let options = publish_options(codec, 1920, 1080, 120, 0, false);
            assert_eq!(options.video_codec, codec.sdk());
            assert_eq!(options.video_encoding.unwrap().max_framerate, 120.0);
        }
    }
    #[test]
    fn fallback_requires_mutual_support() {
        for codec in Codec::ALL {
            assert_eq!(
                choose(codec, &Codec::ALL, &[Codec::ALL.to_vec()]).unwrap(),
                (codec, None)
            );
        }
        assert_eq!(
            choose(Codec::Hevc, &Codec::ALL, &[vec![Codec::H264]])
                .unwrap()
                .0,
            Codec::H264
        );
        assert!(choose(Codec::Av1, &Codec::ALL, &[vec![Codec::Hevc]]).is_err());
        assert!(choose(Codec::H264, &Codec::ALL, &[]).is_err());
        assert!(choose(Codec::H264, &Codec::ALL, &[vec![]]).is_err());
        assert_eq!(
            choose(Codec::Av1, &[Codec::H264], &[Codec::ALL.to_vec()])
                .unwrap()
                .0,
            Codec::H264
        );
    }
    #[test]
    fn automatic_scales_ceiling_and_preserves_manual_limits() {
        assert!(
            bitrate_limit(1920, 1080, 120, 0, Codec::H264, false)
                > bitrate_limit(1920, 1080, 30, 0, Codec::H264, false)
        );
        for bitrate in [2, 4, 6, 8, 12, 20, 40] {
            assert_eq!(
                bitrate_limit(3840, 2160, 60, bitrate * 1_000_000, Codec::Av1, false),
                bitrate * 1_000_000
            );
        }
        assert!(bitrate_limit(3840, 2160, 120, 0, Codec::H264, false) <= 40_000_000);
    }
}
