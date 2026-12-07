//! Shared filename/MIME classification and conservative cached-image sniffing.
use std::{io::Read, path::Path};
pub fn filename(path: &Path) -> &'static str {
    match path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "png"|"jpg"|"jpeg"|"webp"|"gif"|"bmp"|"avif"|"tif"|"tiff"|"heic"|"heif" => "image",
        "mp4"|"webm"|"mkv"|"mov"|"avi"|"m4v"|"mpeg"|"mpg"|"mpe"|"m2v"|"mts"|"m2ts"|"ts"|"ogv"|"flv"|"wmv"|"asf"|"3gp"|"3g2"|"vob"|"f4v" => "video",
        "mp3"|"wav"|"ogg"|"oga"|"flac"|"m4a"|"aac"|"opus"|"aif"|"aiff"|"amr"|"mka"|"weba" => "audio",
        _ => "file",
    }
}
pub fn mime(value: &str) -> &'static str {
    let value = value.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if value.starts_with("image/") { "image" }
    else if value.starts_with("video/") { "video" }
    else if value.starts_with("audio/") { "audio" }
    else { "file" }
}
pub fn path(path: &Path) -> &'static str {
    let named = filename(path);
    if named != "file" { return named; }
    // Legacy/private cache names may end in .bin. Inspect only the actual cached
    // path, never an untrusted message filename relative to the working directory.
    let mut header = [0u8;16];
    let Ok(mut file) = std::fs::File::open(path) else { return "file"; };
    let Ok(size) = file.read(&mut header) else { return "file"; };
    let bytes = &header[..size];
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xff,0xd8,0xff])
        || bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM") || (size>=12 && &header[..4]==b"RIFF" && &header[8..12]==b"WEBP")
        || (size>=12 && &header[4..8]==b"ftyp"
            && [b"avif", b"avis", b"heic", b"heix", b"hevc", b"hevx", b"mif1", b"msf1"]
                .iter().any(|brand| &header[8..12] == *brand))
    { "image" } else { "file" }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_image_cache_with_no_media_extension_is_recognized() {
        let temp=tempfile::tempdir().unwrap();let file=temp.path().join("legacy.bin");
        std::fs::write(&file,b"\x89PNG\r\n\x1a\nfixture").unwrap();
        assert_eq!(filename(&file),"file");assert_eq!(path(&file),"image");
        assert_eq!(mime("image/jpeg; charset=binary"),"image");
        std::fs::write(&file,b"%PDF-1.4").unwrap();assert_eq!(path(&file),"file");
        std::fs::write(&file,b"\x00\x00\x00\x18ftypavif\x00\x00\x00\x00").unwrap();assert_eq!(path(&file),"image");
        std::fs::write(&file,b"\x00\x00\x00\x18ftypisom\x00\x00\x00\x00").unwrap();assert_eq!(path(&file),"file");
    }
}

/// Decode the authorized original, retaining dimensions and EXIF orientation.
pub fn original_image(path: &Path) -> Result<image::RgbaImage, String> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::open(path).map_err(|e|e.to_string())?.with_guessed_format().map_err(|e|e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width=Some(16384); limits.max_image_height=Some(16384); limits.max_alloc=Some(256*1024*1024); reader.limits(limits);
    let mut decoder=reader.into_decoder().map_err(|e|e.to_string())?;
    let orientation=decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image=image::DynamicImage::from_decoder(decoder).map_err(|e|e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

/// Twice the largest 320px chat card dimension, without enlarging small images.
/// Opening media still uses the authorized original, not this cached thumbnail.
pub fn chat_image_preview(pixels: image::RgbaImage) -> image::RgbaImage {
    if pixels.width() <= 640 && pixels.height() <= 640 {
        return pixels;
    }
    image::DynamicImage::ImageRgba8(pixels)
        .resize(640, 640, image::imageops::FilterType::Lanczos3)
        .into_rgba8()
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn chat_preview_preserves_small_original_pixels_and_large_aspect_ratio() {
        let small = image::RgbaImage::from_fn(320, 180, |x, y|
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 100, 255]));
        assert_eq!(chat_image_preview(small.clone()), small);
        let large = image::RgbaImage::from_pixel(3840, 2160, image::Rgba([30, 80, 160, 255]));
        let preview = chat_image_preview(large);
        assert_eq!(preview.dimensions(), (640, 360));
        assert_eq!(preview.as_raw().len(), 640 * 360 * 4);
    }
}
