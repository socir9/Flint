//! Synthetic profile rendering for headless examples without vaults/native dialogs.
pub fn public_color(value: &str) -> slint::Color {
    let rgb = value
        .strip_prefix('#')
        .filter(|v| v.len() == 6)
        .and_then(|v| u32::from_str_radix(v, 16).ok())
        .unwrap_or(0x3066b8);
    slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
