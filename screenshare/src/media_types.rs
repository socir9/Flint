//! Shared filename/MIME classification and conservative cached-image sniffing.
use std::{io::Read, path::Path};
pub fn filename(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "avif" | "tif" | "tiff" | "heic"
        | "heif" => "image",
        "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" | "mpeg" | "mpg" | "mpe" | "m2v" | "mts"
        | "m2ts" | "ts" | "ogv" | "flv" | "wmv" | "asf" | "3gp" | "3g2" | "vob" | "f4v" => "video",
        "mp3" | "wav" | "ogg" | "oga" | "flac" | "m4a" | "aac" | "opus" | "aif" | "aiff"
        | "amr" | "mka" | "weba" | "m4b" => "audio",
        _ => "file",
    }
}
pub fn mime(value: &str) -> &'static str {
    let value = value
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if value.starts_with("image/") {
        "image"
    } else if value.starts_with("video/") {
        "video"
    } else if value.starts_with("audio/") {
        "audio"
    } else {
        "file"
    }
}
pub fn path(path: &Path) -> &'static str {
    let named = filename(path);
    if named != "file" {
        return named;
    }
    // Legacy/private cache names may end in .bin. Inspect only the actual cached
    // path, never an untrusted message filename relative to the working directory.
    let mut header = [0u8; 16];
    let Ok(mut file) = std::fs::File::open(path) else {
        return "file";
    };
    let Ok(size) = file.read(&mut header) else {
        return "file";
    };
    let bytes = &header[..size];
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM")
        || (size >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WEBP")
        || (size >= 12
            && &header[4..8] == b"ftyp"
            && [
                b"avif", b"avis", b"heic", b"heix", b"hevc", b"hevx", b"mif1", b"msf1",
            ]
            .iter()
            .any(|brand| &header[8..12] == *brand))
    {
        "image"
    } else {
        "file"
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_image_cache_with_no_media_extension_is_recognized() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("legacy.bin");
        std::fs::write(&file, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        assert_eq!(filename(&file), "file");
        assert_eq!(path(&file), "image");
        assert_eq!(mime("image/jpeg; charset=binary"), "image");
        std::fs::write(&file, b"%PDF-1.4").unwrap();
        assert_eq!(path(&file), "file");
        std::fs::write(&file, b"\x00\x00\x00\x18ftypavif\x00\x00\x00\x00").unwrap();
        assert_eq!(path(&file), "image");
        std::fs::write(&file, b"\x00\x00\x00\x18ftypisom\x00\x00\x00\x00").unwrap();
        assert_eq!(path(&file), "file");
    }
}

/// Decode the authorized original, retaining dimensions and EXIF orientation.
pub fn original_image(path: &Path) -> Result<image::RgbaImage, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    decode_original(reader)
}

/// Thumbnail-only allocation reservation: decoded source, RGBA conversion,
/// resize workspace and output share one finite worker scratch allowance.
/// Unsupported formats keep using the platform's bounded fallback decoder.
pub fn thumbnail_image(path: &Path, scratch: u64) -> Result<image::RgbaImage, String> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(scratch);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions();
    let rgba = u64::from(width) * u64::from(height) * 4;
    limits
        .reserve(
            decoder
                .total_bytes()
                .max(rgba)
                .saturating_mul(3)
                .saturating_add(2 * 640 * 640 * 4),
        )
        .map_err(|e| e.to_string())?;
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(chat_image_preview(image.into_rgba8()))
}

/// Apply the same allocation policy to files and FFmpeg's encoded frames.
pub fn decode_original<R: std::io::BufRead + std::io::Seek>(
    mut reader: image::ImageReader<R>,
) -> Result<image::RgbaImage, String> {
    use image::ImageDecoder;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    reserve_image_buffers(&mut limits, &decoder)?;
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

fn reserve_image_buffers(
    limits: &mut image::Limits,
    decoder: &impl image::ImageDecoder,
) -> Result<(), String> {
    let (width, height) = decoder.dimensions();
    // from_decoder does not reserve its output against max_alloc. A grayscale
    // or 16-bit image can also expand substantially when converted to RGBA8.
    let rgba_bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or("Image dimensions overflow the memory budget")?;
    limits
        .reserve(decoder.total_bytes().max(rgba_bytes))
        .map_err(|e| e.to_string())
}

/// Keep chat previews sharp on displays with high pixel density without
/// enlarging smaller images. Opening media still uses the authorized original.
pub fn chat_image_preview(pixels: image::RgbaImage) -> image::RgbaImage {
    if pixels.width() <= 640 && pixels.height() <= 640 {
        return pixels;
    }
    // Sampling visits only the target pixels. The original stays in the viewer;
    // doing an area/Lanczos pass over every source pixel here is costly on the
    // background lane, especially in non-optimized builds.
    let scale = (640.0 / pixels.width().max(pixels.height()) as f64).min(1.0);
    let width = (pixels.width() as f64 * scale).round().max(1.0) as u32;
    let height = (pixels.height() as f64 * scale).round().max(1.0) as u32;
    let source = pixels.as_raw();
    let mut output = vec![0u8; width as usize * height as usize * 4];
    for (y, row) in output.chunks_exact_mut(width as usize * 4).enumerate() {
        let source_y = y * pixels.height() as usize / height as usize;
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let source_x = x * pixels.width() as usize / width as usize;
            let offset = (source_y * pixels.width() as usize + source_x) * 4;
            pixel.copy_from_slice(&source[offset..offset + 4]);
        }
    }
    image::RgbaImage::from_raw(width, height, output).expect("bounded RGBA dimensions")
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn stage_c_thumbnail_cost_matches_display_not_original() {
        let preview = chat_image_preview(image::RgbaImage::new(2048, 2048));
        assert!(
            preview.width() <= 640 && preview.height() <= 640,
            "chat thumbnail retains {} bytes",
            preview.as_raw().len()
        );
    }

    #[test]
    fn oversized_bmp_is_rejected_from_its_header() {
        // No pixel payload: rejection must happen before a 768MiB RGB allocation.
        let mut header = [0u8; 54];
        header[..2].copy_from_slice(b"BM");
        header[10..14].copy_from_slice(&54u32.to_le_bytes());
        header[14..18].copy_from_slice(&40u32.to_le_bytes());
        header[18..22].copy_from_slice(&16384u32.to_le_bytes());
        header[22..26].copy_from_slice(&16384u32.to_le_bytes());
        header[26..28].copy_from_slice(&1u16.to_le_bytes());
        header[28..30].copy_from_slice(&24u16.to_le_bytes());
        let reader =
            image::ImageReader::with_format(std::io::Cursor::new(header), image::ImageFormat::Bmp);
        assert_eq!(
            decode_original(reader).unwrap_err(),
            "Memory limit exceeded"
        );
    }

    #[test]
    fn oversized_pixel_buffers_are_rejected_before_decoding() {
        struct Header(image::ColorType, u32);
        impl image::ImageDecoder for Header {
            fn dimensions(&self) -> (u32, u32) {
                (self.1, self.1)
            }
            fn color_type(&self) -> image::ColorType {
                self.0
            }
            fn read_image(self, _: &mut [u8]) -> image::ImageResult<()> {
                panic!("oversized pixels must never be read")
            }
            fn read_image_boxed(self: Box<Self>, bytes: &mut [u8]) -> image::ImageResult<()> {
                (*self).read_image(bytes)
            }
        }
        for header in [
            Header(image::ColorType::L8, 16384),
            Header(image::ColorType::Rgba16, 8192),
        ] {
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(256 * 1024 * 1024);
            assert!(reserve_image_buffers(&mut limits, &header).is_err());
        }
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 * 1024 * 1024);
        assert!(reserve_image_buffers(&mut limits, &Header(image::ColorType::Rgba8, 4096)).is_ok());
    }

    #[test]
    fn chat_preview_preserves_small_original_pixels_and_large_aspect_ratio() {
        let small = image::RgbaImage::from_fn(320, 180, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 100, 255])
        });
        assert_eq!(chat_image_preview(small.clone()), small);
        let large = image::RgbaImage::from_pixel(3840, 2160, image::Rgba([30, 80, 160, 255]));
        let preview = chat_image_preview(large);
        assert_eq!(preview.dimensions(), (640, 360));
        assert_eq!(preview.as_raw().len(), 640 * 360 * 4);
    }
}
