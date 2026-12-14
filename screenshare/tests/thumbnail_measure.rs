//! Synthetic decoder microbenchmark, deliberately not an application RSS claim.
use std::{collections::HashMap, time::Instant};
#[test]
fn stage_c_measure_thumbnail_decoder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("owned.png");
    image::RgbaImage::from_pixel(2048, 2048, image::Rgba([20u8, 80, 160, 255]))
        .save(&path)
        .unwrap();
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    let mut pixels = 0;
    let mut cache = HashMap::new();
    for _ in 0..20 {
        let start = Instant::now();
        let frame = screenshare::media_types::chat_image_preview(
            screenshare::media_types::original_image(&path).unwrap(),
        );
        pixels = frame.as_raw().len();
        cold.push(start.elapsed().as_secs_f64() * 1000.0);
        cache.insert(path.clone(), frame);
        let start = Instant::now();
        std::hint::black_box(cache.get(&path).unwrap());
        warm.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let first = cold[0];
    cold.sort_by(f64::total_cmp);
    warm.sort_by(f64::total_cmp);
    eprintln!("SYNTHETIC decoder_ms p50={:.3} p95={:.3}; lookup_ms p50={:.6} p95={:.6}; first_ms={:.3}; one_frame_pixel_bytes={pixels}",cold[10],cold[18],warm[10],warm[18],first);
    for count in [0u64, 100, 500] {
        eprintln!(
            "logical history={count} original_pixel_bytes={} (calculation, NOT RSS)",
            count * 2048 * 2048 * 4
        );
    }
}
