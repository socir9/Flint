//! Bounded, renderer-independent cover cropping and circular alpha for avatars.
pub const EDGE: u32 = 128;

pub fn as_image(width: u32, height: u32, rgba: &[u8]) -> Result<slint::Image, &'static str> {
    let pixels = circle_cover(width, height, rgba)?;
    Ok(slint::Image::from_rgba8(
        slint::SharedPixelBuffer::clone_from_slice(&pixels, EDGE, EDGE),
    ))
}

pub fn circle_cover(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, &'static str> {
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err("Invalid avatar dimensions");
    }
    let required = u64::from(width) * u64::from(height) * 4;
    if required != rgba.len() as u64 {
        return Err("Invalid avatar pixel buffer");
    }
    let input = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(width, height, rgba)
        .ok_or("Invalid avatar pixel buffer")?;
    let side = width.min(height);
    let crop =
        image::imageops::crop_imm(&input, (width - side) / 2, (height - side) / 2, side, side);
    let mut output =
        image::imageops::resize(&*crop, EDGE, EDGE, image::imageops::FilterType::Triangle);
    let radius = f64::from(EDGE) / 2.;
    for (x, y, pixel) in output.enumerate_pixels_mut() {
        let distance = (f64::from(x) + 0.5 - radius).hypot(f64::from(y) + 0.5 - radius);
        let coverage = (radius - distance).clamp(0., 1.);
        pixel[3] = (f64::from(pixel[3]) * coverage).round() as u8;
    }
    Ok(output.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slint_image_keeps_circular_alpha_at_the_registered_size() {
        let image = as_image(16, 16, &[120, 180, 50, 255].repeat(16 * 16)).unwrap();
        let pixels = image.to_rgba8().unwrap();
        assert_eq!((pixels.width(), pixels.height()), (EDGE, EDGE));
        assert_eq!(pixels.as_bytes()[3], 0);
        assert_eq!(
            pixels.as_bytes()[((EDGE / 2 * EDGE + EDGE / 2) * 4 + 3) as usize],
            255
        );
    }

    #[test]
    fn portrait_landscape_square_and_small_sources_cover_without_stretching() {
        for (width, height) in [(32, 128), (128, 32), (64, 64), (1, 17), (17, 1)] {
            let side = width.min(height);
            let source = image::RgbaImage::from_fn(width, height, |x, y| {
                let inside = x >= (width - side) / 2
                    && x < (width - side) / 2 + side
                    && y >= (height - side) / 2
                    && y < (height - side) / 2 + side;
                if inside {
                    image::Rgba([0, 190, 80, 255])
                } else {
                    image::Rgba([255, 0, 255, 255])
                }
            });
            let before = source.as_raw().clone();
            let pixels = circle_cover(width, height, source.as_raw()).unwrap();
            assert_eq!(pixels.len(), (EDGE * EDGE * 4) as usize);
            assert_eq!(pixels[3], 0, "corner must be transparent");
            assert_eq!(pixels[((EDGE / 2 * EDGE + EDGE / 2) * 4 + 3) as usize], 255);
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] > 0)
                    .all(|p| p[..3] == [0, 190, 80]),
                "cover must crop the center square instead of squeezing the outside bands"
            );
            assert_eq!(
                source.as_raw(),
                &before,
                "source/cache bytes must stay unchanged"
            );
        }
    }

    #[test]
    fn mask_preserves_source_transparency_and_antialiases_the_edge() {
        let source = [12, 34, 56, 70].repeat(16 * 16);
        let pixels = circle_cover(16, 16, &source).unwrap();
        assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] <= 70));
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 70)
        );
        assert_eq!(pixels[((EDGE / 2 * EDGE + EDGE / 2) * 4 + 3) as usize], 70);
    }

    #[test]
    fn rejects_zero_oversized_and_inconsistent_pixel_buffers() {
        for (width, height, bytes) in [
            (0, 1, vec![]),
            (4097, 1, vec![]),
            (1, 1, vec![0; 3]),
            (1, 1, vec![0; 5]),
        ] {
            assert!(circle_cover(width, height, &bytes).is_err());
        }
    }
}
