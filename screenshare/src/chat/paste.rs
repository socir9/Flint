//! Image data only. Never dereference a path or URL copied as text.
use super::Attachment;
use image::{ImageDecoder, ImageFormat};
use std::{io::Cursor, path::Path};

const LIMIT: usize = 32 * 1024 * 1024;
const INVALID: &str = "The clipboard does not contain a supported image.";
const TOO_LARGE: &str = "The clipboard image is too large.";

#[cfg(windows)]
fn read_image() -> Result<Option<(Vec<u8>, bool)>, String> {
    use clipboard_win::{formats, raw, Clipboard};
    let _guard = Clipboard::new_attempts(10).map_err(|_| "Clipboard busy. Try again.")?;
    // Prefer PNG for transparency. Windows synthesizes CF_DIB for CF_BITMAP.
    for format in raw::register_format("PNG")
        .map(|v| v.get())
        .into_iter()
        .chain([formats::CF_DIB, formats::CF_DIBV5])
    {
        if !raw::is_format_avail(format) {
            continue;
        }
        let Some(size) = raw::size(format) else {
            continue;
        };
        if size.get() > LIMIT {
            return Err(TOO_LARGE.into());
        }
        let mut bytes = vec![0; size.get()];
        if raw::get(format, &mut bytes).ok() == Some(bytes.len()) {
            return Ok(Some((
                bytes,
                format == formats::CF_DIB || format == formats::CF_DIBV5,
            )));
        }
    }
    Ok(None)
}

#[cfg(target_os = "linux")]
fn read_image() -> Result<Option<(Vec<u8>, bool)>, String> {
    use std::{io::Read, process::Stdio};
    for mime in ["image/png", "image/jpeg", "image/webp"] {
        let mut cmd = crate::process::command("timeout");
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            cmd.args(["5", "wl-paste", "--no-newline", "--type", mime]);
        } else {
            cmd.args(["5", "xclip", "-selection", "clipboard", "-t", mime, "-o"]);
        }
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not open the clipboard.")?;
        let mut bytes = Vec::new();
        let result = child
            .stdout
            .take()
            .unwrap()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes);
        if result.is_err() || bytes.len() > LIMIT {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        result.map_err(|e| e.to_string())?;
        if bytes.len() > LIMIT {
            return Err(TOO_LARGE.into());
        }
        if status.success() && !bytes.is_empty() {
            return Ok(Some((bytes, false)));
        }
        if matches!(status.code(), Some(124 | 127)) {
            return Err("Clipboard unavailable or timed out.".into());
        }
    }
    Ok(None)
}

fn stage(directory: &Path, bytes: &[u8], dib: bool) -> Result<Attachment, String> {
    if bytes.len() > LIMIT {
        return Err(TOO_LARGE.into());
    }
    let cursor = Cursor::new(bytes);
    let decoder: Box<dyn ImageDecoder + '_> = if dib {
        Box::new(
            image::codecs::bmp::BmpDecoder::new_without_file_header(cursor).map_err(|_| INVALID)?,
        )
    } else {
        let reader = image::ImageReader::new(cursor)
            .with_guessed_format()
            .map_err(|_| INVALID)?;
        if !matches!(
            reader.format(),
            Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
        ) {
            return Err(INVALID.into());
        }
        reader.into_decoder().map(Box::new).map_err(|_| INVALID)?
    };
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w > 16384 || h > 16384 || decoder.total_bytes() > 128 * 1024 * 1024 {
        return Err(TOO_LARGE.into());
    }
    let image = image::DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    let mut file = tempfile::Builder::new()
        .prefix("Image-")
        .suffix(".png")
        .tempfile_in(directory)
        .map_err(|e| e.to_string())?;
    image
        .write_to(file.as_file_mut(), ImageFormat::Png)
        .map_err(|_| INVALID)?;
    let attachment = Attachment::from_path(file.path().to_owned())?;
    if attachment.bytes > LIMIT as u64 {
        return Err(TOO_LARGE.into());
    }
    file.keep().map_err(|e| e.to_string())?;
    Ok(attachment)
}

pub(super) fn clipboard_image(directory: &Path) -> Result<Option<Attachment>, String> {
    read_image()?
        .map(|(bytes, dib)| stage(directory, &bytes, dib))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_photo_formats_stage_a_png_draft() {
        let dir = tempfile::tempdir().unwrap();
        let pixels = image::RgbImage::from_pixel(19, 13, image::Rgb([16, 120, 230]));
        for format in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::WebP,
            ImageFormat::Bmp,
        ] {
            let mut data = Cursor::new(Vec::new());
            pixels.write_to(&mut data, format).unwrap();
            let dib = format == ImageFormat::Bmp;
            let file = stage(dir.path(), &data.get_ref()[if dib { 14 } else { 0 }..], dib).unwrap();
            assert!(file.name.ends_with(".png"));
            assert_eq!(image::image_dimensions(&file.path).unwrap(), (19, 13));
        }
    }
    #[test]
    fn clipboard_image_rejects_text_and_truncated_data() {
        let dir = tempfile::tempdir().unwrap();
        for bytes in [b"file:///tmp/picture.png".as_slice(), b"\x89PNG\r\n\x1a\n"] {
            assert!(stage(dir.path(), bytes, false).is_err());
            assert!(stage(dir.path(), bytes, true).is_err());
        }
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }
}
