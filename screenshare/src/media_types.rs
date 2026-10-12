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
    }
}
