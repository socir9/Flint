//! Assertions on actual rendered pixels, using the synthetic avatar probe colors.
pub fn round_avatars(image: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    const COLORS: [[u8; 3]; 4] = [
        [244, 74, 85],
        [49, 190, 128],
        [51, 114, 244],
        [247, 193, 52],
    ];
    let mut bands = Vec::new();
    let mut current: Option<(usize, usize, usize, usize, usize)> = None;
    for (y, row) in image
        .as_bytes()
        .chunks_exact(image.width() as usize * 4)
        .enumerate()
    {
        let positions: Vec<_> = row
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter_map(|(x, p)| COLORS.contains(&[p[0], p[1], p[2]]).then_some(x))
            .collect();
        if let (Some(first), Some(last)) = (positions.first(), positions.last()) {
            // Bilinear sampling can blend the entire seam between probe colors.
            // Keep that one/two-row seam inside the same avatar bounds.
            if current.as_ref().is_some_and(|band| y > band.1 + 3) {
                bands.push(current.take().unwrap());
            }
            let band = current.get_or_insert((y, y, *first, *last, 0));
            band.1 = y;
            band.2 = band.2.min(*first);
            band.3 = band.3.max(*last);
            band.4 += positions.len();
        }
    }
    if let Some(band) = current {
        bands.push(band);
    }
    if bands.len() != 4 {
        return Err(format!(
            "Expected 3 message avatars and 1 own avatar; found {} probe regions",
            bands.len()
        ));
    }
    for (top, bottom, left, right, colored) in bands {
        let width = right - left + 1;
        let height = bottom - top + 1;
        let coverage = colored as f32 / (width * height) as f32;
        if width.abs_diff(height) > 2 || !(0.55..0.92).contains(&coverage) {
            return Err(format!(
                "Avatar at ({left},{top}) occupies {coverage:.3} of its {width}x{height} bounds; expected a visible circle, not a square or missing image"
            ));
        }
    }
    Ok(())
}

pub fn check_png(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?)).read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or("PNG dimensions overflow")?;
    if size > 32 * 1024 * 1024 {
        return Err("Avatar probe PNG exceeds the test size limit".into());
    }
    let mut bytes = vec![0; size];
    let info = reader.next_frame(&mut bytes)?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("Expected an actual Slint RGBA8 snapshot".into());
    }
    let pixels = slint::SharedPixelBuffer::clone_from_slice(
        &bytes[..info.buffer_size()],
        info.width,
        info.height,
    );
    round_avatars(&pixels)?;
    println!("PASS: actual Slint avatar PNG has four circular, visible probe regions");
    Ok(())
}
