//! User palettes are independent of the periodically refreshed Matugen colors.
use crate::{AppWindow, CustomTheme, Theme};
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use std::path::{Path, PathBuf};

const PRESETS: [[&str; 5]; 3] = [
    ["#A688EF", "#131217", "#24212C", "#EFEAF4", "#D4C4F4"],
    ["#6654CE", "#F5F4F9", "#FFFFFF", "#282333", "#C6B9F2"],
    ["#78C7AC", "#111C1A", "#1D2C27", "#E1EEE7", "#A3D9BA"],
];
fn parse_hex(text: &str) -> Option<Color> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::from_rgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8))
}
fn hex(color: Color) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        color.red(),
        color.green(),
        color.blue()
    )
}
fn model(colors: [Color; 5]) -> ModelRc<Color> {
    std::rc::Rc::new(VecModel::from(colors.to_vec())).into()
}
fn colors(model: ModelRc<Color>) -> [Color; 5] {
    std::array::from_fn(|i| {
        model
            .row_data(i)
            .unwrap_or_else(|| parse_hex(PRESETS[0][i]).unwrap())
    })
}
fn on_accent(color: Color) -> Color {
    let linear = |v: u8| {
        let v = v as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(color.red())
        + 0.7152 * linear(color.green())
        + 0.0722 * linear(color.blue());
    if luminance > 0.179 {
        Color::from_rgb_u8(0, 0, 0)
    } else {
        Color::from_rgb_u8(255, 255, 255)
    }
}
fn decode(text: &str) -> Option<(String, [Color; 5])> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let mode = v["mode"].as_str()?;
    if !["custom", "dark", "light", "matugen"].contains(&mode) {
        return None;
    }
    let a = v["colors"].as_array()?;
    if a.len() != 5 {
        return None;
    }
    let parsed: Option<Vec<_>> = a.iter().map(|v| parse_hex(v.as_str()?)).collect();
    Some((mode.to_owned(), parsed?.try_into().ok()?))
}
fn save(path: &Path, mode: &str, palette: [Color; 5]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data = serde_json::json!({"version":1,"mode":mode,"colors":palette.map(hex)});
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_vec_pretty(&data)?)?;
    std::fs::rename(temp, path)
}
fn apply(app: &AppWindow, mode: &str, palette: [Color; 5]) {
    let custom = app.global::<CustomTheme>();
    custom.set_palette(model(palette));
    custom.set_on_accent(on_accent(palette[0]));
    custom.set_active(mode == "custom");
    app.global::<Theme>().set_light(mode == "light");
    app.global::<Theme>().set_matugen(mode == "matugen");
}
fn refresh_hex(app: &AppWindow) {
    let theme = app.global::<CustomTheme>();
    theme.set_hex(hex(colors(theme.get_draft())[theme.get_role().clamp(0, 4) as usize]).into());
    theme.set_error("".into());
}
pub fn setup(app: &AppWindow, path: PathBuf) {
    if let Some((mode, palette)) = std::fs::read_to_string(&path).ok().and_then(|s| decode(&s)) {
        apply(app, &mode, palette);
    }
    let weak = app.as_weak();
    app.global::<CustomTheme>().on_show(move |role| {
        if let Some(app) = weak.upgrade() {
            let theme = app.global::<CustomTheme>();
            theme.set_draft(model(colors(theme.get_palette())));
            theme.set_role(role.clamp(0, 4));
            refresh_hex(&app);
            theme.set_opened(true);
        }
    });
    let weak = app.as_weak();
    app.global::<CustomTheme>().on_pick(move |role| {
        if let Some(app) = weak.upgrade() {
            app.global::<CustomTheme>().set_role(role.clamp(0, 4));
            refresh_hex(&app);
        }
    });
    let weak = app.as_weak();
    app.global::<CustomTheme>().on_hex_edited(move |value| {
        if let Some(app) = weak.upgrade() {
            let theme = app.global::<CustomTheme>();
            theme.set_hex(value.clone());
            if let Some(color) = parse_hex(&value) {
                let mut palette = colors(theme.get_draft());
                palette[theme.get_role().clamp(0, 4) as usize] = color;
                theme.set_draft(model(palette));
                theme.set_error("".into());
            } else {
                theme.set_error("Use six hex digits, for example #A688EF.".into());
            }
        }
    });
    let weak = app.as_weak();
    app.global::<CustomTheme>()
        .on_channel_edited(move |channel, value| {
            if !(0..=2).contains(&channel) || !value.is_finite() {
                return;
            }
            if let Some(app) = weak.upgrade() {
                let theme = app.global::<CustomTheme>();
                let mut palette = colors(theme.get_draft());
                let index = theme.get_role().clamp(0, 4) as usize;
                let c = palette[index];
                let mut rgb = [c.red(), c.green(), c.blue()];
                rgb[channel as usize] = value.round().clamp(0., 255.) as u8;
                palette[index] = Color::from_rgb_u8(rgb[0], rgb[1], rgb[2]);
                theme.set_draft(model(palette));
                refresh_hex(&app);
            }
        });
    let weak = app.as_weak();
    app.global::<CustomTheme>().on_preset(move |index| {
        if let Some(app) = weak.upgrade() {
            app.global::<CustomTheme>().set_draft(model(
                PRESETS[index.clamp(0, 2) as usize].map(|s| parse_hex(s).unwrap()),
            ));
            refresh_hex(&app);
        }
    });
    let weak = app.as_weak();
    let apply_path = path.clone();
    app.global::<CustomTheme>().on_applied(move || {
        if let Some(app) = weak.upgrade() {
            let theme = app.global::<CustomTheme>();
            if !theme.get_error().is_empty() {
                return;
            }
            let palette = colors(theme.get_draft());
            match save(&apply_path, "custom", palette) {
                Ok(()) => {
                    apply(&app, "custom", palette);
                    theme.set_opened(false);
                    app.set_theme_status("Custom theme saved.".into());
                }
                Err(_) => theme.set_error("Could not save your theme. Please try again.".into()),
            }
        }
    });
    let weak = app.as_weak();
    app.global::<CustomTheme>().on_dismissed(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<CustomTheme>().set_opened(false);
        }
    });
    let weak = app.as_weak();
    let select_path = path.clone();
    app.global::<CustomTheme>().on_selected(move || {
        if let Some(app) = weak.upgrade() {
            let palette = colors(app.global::<CustomTheme>().get_palette());
            if save(&select_path, "custom", palette).is_ok() {
                apply(&app, "custom", palette);
                app.set_theme_status("".into());
            } else {
                app.set_theme_status("Could not save your theme. Please try again.".into());
            }
        }
    });
    let weak = app.as_weak();
    app.global::<CustomTheme>()
        .on_builtin_selected(move |index| {
            if let Some(app) = weak.upgrade() {
                let mode = match index {
                    1 => "light",
                    2 => "matugen",
                    _ => "dark",
                };
                let palette = colors(app.global::<CustomTheme>().get_palette());
                if save(&path, mode, palette).is_ok() {
                    apply(&app, mode, palette);
                    app.set_theme_status("".into());
                } else {
                    app.set_theme_status("Could not save your theme. Please try again.".into());
                }
            }
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_color_input() {
        assert_eq!(hex(parse_hex(" #ab09FF ").unwrap()), "#AB09FF");
        for s in ["#123", "#gg0000", "ffffff", "#１２３４５６"] {
            assert!(parse_hex(s).is_none());
        }
    }
    #[test]
    fn validates_preferences() {
        assert!(decode(r##"{"mode":"custom","colors":["#123456"]}"##).is_none());
        assert!(decode("invalid").is_none());
    }
    #[test]
    fn button_text_has_contrast() {
        assert_eq!(
            on_accent(Color::from_rgb_u8(255, 255, 255)),
            Color::from_rgb_u8(0, 0, 0)
        );
        assert_eq!(
            on_accent(Color::from_rgb_u8(0, 0, 0)),
            Color::from_rgb_u8(255, 255, 255)
        );
    }
    #[test]
    fn preference_roundtrip() {
        let dir = std::env::temp_dir().join(format!("flint-theme-test-{}", std::process::id()));
        let path = dir.join("theme.json");
        let palette = PRESETS[2].map(|s| parse_hex(s).unwrap());
        save(&path, "custom", palette).unwrap();
        assert_eq!(
            decode(&std::fs::read_to_string(&path).unwrap()),
            Some(("custom".into(), palette))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
