//! Bounded profile images, encoded privately before authenticated upload.
use std::{io::Write, path::{Path, PathBuf}};
use sha2::{Digest, Sha256};
use image::ImageDecoder;

/// Center-crop and filter premultiplied alpha so invisible RGB cannot create halos.
/// This is run once per changed image; the original stays available to the viewer.
pub fn avatar_thumbnail(source: &image::RgbaImage, maximum: u32) -> image::RgbaImage {
    let side = source.width().min(source.height());
    if side == 0 {
        return source.clone();
    }
    let crop = image::imageops::crop_imm(
        source,
        (source.width() - side) / 2,
        (source.height() - side) / 2,
        side,
        side,
    );
    let mut pixels = crop.to_image();
    for pixel in pixels.pixels_mut() {
        for c in 0..3 {
            pixel[c] = ((pixel[c] as u16 * pixel[3] as u16 + 127) / 255) as u8;
        }
    }
    let size = side.min(maximum.max(1));
    let mut pixels =
        image::imageops::resize(&pixels, size, size, image::imageops::FilterType::Lanczos3);
    for pixel in pixels.pixels_mut() {
        let alpha = pixel[3] as u16;
        for c in 0..3 {
            pixel[c] = if alpha == 0 {
                0
            } else {
                (pixel[c].min(pixel[3]) as u16 * 255 / alpha) as u8
            };
        }
    }
    pixels
}

pub fn prepare(path: &Path, banner: bool) -> Result<tempfile::NamedTempFile, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|_| "Profile image is no longer available.")?
        .with_guessed_format().map_err(|_| "Unsupported profile image.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| "Choose a valid profile image up to 4096 × 4096 pixels.")?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut decoded = image::DynamicImage::from_decoder(decoder).map_err(|_| "Unsupported profile image.")?;
    decoded.apply_orientation(orientation);
    let (width, height) = if banner { (1280, 320) } else { (512, 512) };
    let resized = decoded.resize_to_fill(width, height, image::imageops::FilterType::Lanczos3);
    let mut output = tempfile::Builder::new().suffix(".png").tempfile()
        .map_err(|_| "Could not prepare private profile image.")?;
    resized.write_to(output.as_file_mut(), image::ImageFormat::Png)
        .map_err(|_| "Could not encode profile image.")?;
    output.flush().map_err(|_| "Could not save profile image.")?;
    Ok(output)
}

/// Save an immutable image under the account's persistent profile directory.
/// The profile JSON must never refer to a picker or verified-download tempfile.
pub fn persist(path: &Path, directory: &Path, banner: bool) -> Result<PathBuf, String> {
    let prepared = prepare(path, banner)?;
    let bytes = std::fs::read(prepared.path()).map_err(|_| "Could not read profile image.")?;
    std::fs::create_dir_all(directory).map_err(|_| "Could not create profile image directory.")?;
    let kind = if banner { "banner" } else { "avatar" };
    let destination = directory.join(format!("{kind}-{:x}.png", Sha256::digest(&bytes)));
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .map_err(|_| "Could not create private profile image.")?;
    file.write_all(&bytes).map_err(|_| "Could not save profile image.")?;
    file.as_file().sync_all().map_err(|_| "Could not finish profile image.")?;
    file.persist(&destination).map_err(|_| "Could not retain profile image.")?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_avatar_averages_detail_preserves_alpha_and_original() {
        let source = image::RgbaImage::from_fn(1024, 768, |x, y| {
            if x < 50 {
                image::Rgba([255, 0, 0, 0])
            } else {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                image::Rgba([v, v, v, 255])
            }
        });
        let output = avatar_thumbnail(&source, 128);
        assert_eq!(output.dimensions(), (128, 128));
        assert!((120..=136).contains(&output.get_pixel(64, 64)[0]));
        assert_eq!(source.dimensions(), (1024, 768));
        let transparent = image::RgbaImage::from_fn(256, 256, |x, _| {
            if x < 128 {
                image::Rgba([255, 0, 0, 0])
            } else {
                image::Rgba([0, 200, 0, 128])
            }
        });
        let output = avatar_thumbnail(&transparent, 128);
        assert!(output.pixels().all(|p| p[0] == 0));
        assert!(output.pixels().any(|p| p[3] == 0));
        assert_eq!(output.get_pixel(100, 64)[3], 128);
    }
    #[test]
    fn persistent_images_survive_source_and_download_cleanup() {
        let account = tempfile::tempdir().unwrap();
        let source = tempfile::Builder::new().suffix(".bin").tempfile().unwrap();
        image::RgbImage::from_pixel(128, 96, image::Rgb([30, 80, 160]))
            .save_with_format(source.path(), image::ImageFormat::Png).unwrap();
        let avatar = persist(source.path(), &account.path().join("images"), false).unwrap();
        let same = persist(source.path(), &account.path().join("images"), false).unwrap();
        let banner = persist(source.path(), &account.path().join("images"), true).unwrap();
        drop(source);
        assert_eq!(avatar, same);
        assert_ne!(avatar, banner);
        assert_eq!(image::image_dimensions(&avatar).unwrap(), (512, 512));
        assert_eq!(image::image_dimensions(&banner).unwrap(), (1280, 320));
        assert!(load(&avatar).is_ok());
        assert!(load(&banner).is_ok());
    }

    #[test]
    fn avatar_and_banner_are_valid_bounded_png_images() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("input.jpg");
        image::RgbImage::from_fn(700, 500, |x,y| image::Rgb([(x%255) as u8,(y%255) as u8,70]))
            .save(&path).unwrap();
        for (banner, size) in [(false,(512,512)),(true,(1280,320))] {
            let result = prepare(&path,banner).unwrap();
            assert_eq!(image::image_dimensions(result.path()).unwrap(),size);
            assert!(result.as_file().metadata().unwrap().len() < 2*1024*1024);
        }
    }
}

pub fn load(path:&Path)->Result<slint::Image,String>{let pixels=crate::media_types::original_image(path)?;Ok(slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(pixels.as_raw(),pixels.width(),pixels.height())))}
