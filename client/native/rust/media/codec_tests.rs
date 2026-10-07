use super::*;
use libwebrtc::rtp_parameters::{RtpCapabilities, RtpCodecCapability};

fn capabilities(mime_types: &[&str]) -> RtpCapabilities {
    RtpCapabilities {
        codecs: mime_types
            .iter()
            .map(|mime| RtpCodecCapability {
                mime_type: (*mime).into(),
                clock_rate: Some(90000),
                channels: None,
                sdp_fmtp_line: None,
            })
            .collect(),
        header_extensions: Vec::new(),
    }
}

#[test]
fn codec_choices_distinguish_send_receive_and_missing_native_capabilities() {
    let support = codec_support_from_capabilities(
        &capabilities(&["video/VP8", "video/H264", "video/rtx", "audio/AV1"]),
        &capabilities(&["video/vp8", "video/VP9", "VIDEO/AV1"]),
    );
    let status = support
        .iter()
        .map(|codec| (codec.id, codec.can_encode, codec.can_decode))
        .collect::<Vec<_>>();
    assert_eq!(
        status,
        [
            ("vp8", true, true),
            ("h264", true, false),
            ("vp9", false, true),
            ("av1", false, true),
            ("h265", false, false),
        ]
    );
    let available = codec_support_from_capabilities(
        &capabilities(&["video/AV1", "video/H265"]),
        &capabilities(&["video/AV1", "video/H265"]),
    );
    assert_eq!(
        available
            .iter()
            .filter(|codec| codec.can_encode)
            .map(|codec| (codec.id, codec.can_decode))
            .collect::<Vec<_>>(),
        [("av1", true), ("h265", true)]
    );
    assert_eq!(
        selected_codec("av1").unwrap(),
        livekit::options::VideoCodec::AV1
    );
    assert_eq!(
        selected_codec("h265").unwrap(),
        livekit::options::VideoCodec::H265
    );
    assert!(selected_codec("invalid").is_err());
}

#[test]
fn manual_screen_bitrate_is_bounded_exact_and_preserves_resolution_and_fps() {
    let profile = VideoProfile::screen("1080p60").unwrap();
    assert_eq!(profile.with_bitrate(0).unwrap(), profile);
    for (kbps, expected) in [(250, 250_000), (12_345, 12_345_000), (50_000, 50_000_000)] {
        let actual = profile.with_bitrate(kbps).unwrap();
        assert_eq!(
            (actual.width, actual.height, actual.fps, actual.bitrate),
            (1920, 1080, 60, expected)
        );
    }
    for invalid in [1, 249, 50_001, u32::MAX] {
        assert!(profile.with_bitrate(invalid).is_err());
    }
}

#[test]
fn native_publication_rejects_unavailable_encoders_and_applies_one_exact_manual_budget() {
    let support = codec_support();
    assert!(
        support.iter().any(|codec| codec.can_encode),
        "bundled SDK advertises no video encoder"
    );
    for codec in support {
        let manual = screen_options("1080p60", codec.id, 12_345);
        if !codec.can_encode {
            assert!(matches!(manual, Err(message) if message.contains("does not support")));
            continue;
        }
        let (profile, options) = manual.unwrap();
        assert_eq!(options.video_codec, selected_codec(codec.id).unwrap());
        assert_eq!(options.source, TrackSource::Screenshare);
        assert!(
            !options.simulcast,
            "manual cap must include all video layers"
        );
        let encodings =
            livekit::options::compute_video_encodings(profile.width, profile.height, &options);
        assert_eq!(encodings.len(), 1);
        assert_eq!(encodings[0].max_bitrate, Some(12_345_000));
        assert_eq!(encodings[0].max_framerate, Some(60.0));
        let (_, automatic) = screen_options("1080p60", codec.id, 0).unwrap();
        assert!(automatic.simulcast, "Auto must retain SDK layer selection");
        assert_eq!(automatic.video_encoding.unwrap().max_bitrate, 6_000_000);
    }
}

#[test]
fn rtc_decoding_preserves_rgba_channels_and_opaque_alpha() {
    for color in [[255, 0, 0, 255], [0, 0, 255, 255], [40, 40, 40, 255]] {
        let input = Frame {
            width: 2,
            height: 2,
            rgba: color.repeat(4),
            timestamp_us: 17,
        };
        let decoded = rgba(&i420(&input).unwrap(), 17).unwrap();
        assert_eq!(decoded.timestamp_us, 17);
        for pixel in decoded.rgba.as_chunks::<4>().0 {
            assert_eq!(pixel[3], 255, "Decoded RGB must never become transparency");
            // Limited-range 8-bit YUV quantization loses up to a few RGB levels.
            for channel in 0..3 {
                assert!(
                    pixel[channel].abs_diff(color[channel]) <= 5,
                    "RGBA byte order changed {color:?} into {pixel:?}"
                );
            }
        }
    }
}
