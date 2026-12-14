//! CPU conversion benchmark using owned synthetic I420. No host media.
use libwebrtc::video_frame::{native::VideoFrameBufferExt, I420Buffer, VideoFormatType};
use std::time::Instant;
fn main() {
    let mut buffer = I420Buffer::new(1920, 1080);
    let (y, u, v) = buffer.data_mut();
    y.fill(90);
    u.fill(128);
    v.fill(128);
    let started = Instant::now();
    let mut check = 0u64;
    for _ in 0..120 {
        let mut rgba = vec![0; 1920 * 1080 * 4];
        buffer.to_argb(VideoFormatType::RGBA, &mut rgba, 1920 * 4, 1920, 1080);
        check += rgba[0] as u64;
        std::hint::black_box(&rgba);
    }
    let full = started.elapsed();
    let started = Instant::now();
    for _ in 0..20 {
        let scaled = buffer.scale(640, 360);
        let mut rgba = vec![0; 640 * 360 * 4];
        scaled.to_argb(VideoFormatType::RGBA, &mut rgba, 640 * 4, 640, 360);
        check += rgba[0] as u64;
        std::hint::black_box(&rgba);
    }
    let preview = started.elapsed();
    println!(
        "full_120_ms={:.3} preview_20_ms={:.3} checksum={check}",
        full.as_secs_f64() * 1000.0,
        preview.as_secs_f64() * 1000.0
    );
    assert!(check > 0);
}
