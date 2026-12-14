//! Capture selectors are arguments, never shell commands. Resolve monitor geometry
//! at start rather than persisting stale pixel coordinates in preferences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub rect: Rect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
pub const ALL_MONITORS: &str = "all-monitors";

pub fn default_monitor(sources: &[Source]) -> Option<&Source> {
    sources.iter().min_by_key(|s| {
        let r = s.rect;
        ((r.x, r.y) != (0, 0), r.x, r.y, &s.id)
    })
}

pub fn monitor_rect(sources: &[Source], selector: &str) -> Option<Rect> {
    match selector {
        "" if cfg!(target_os = "linux") => default_monitor(sources).map(|s| s.rect),
        "" | ALL_MONITORS => union(sources),
        id => sources.iter().find(|s| s.id == id).map(|s| s.rect),
    }
}
pub fn xrandr(text: &str) -> Vec<Source> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            if words.next()? != "connected" {
                return None;
            }
            let mode = words
                .find(|word| word.contains('x') && (word.contains('+') || word.contains('-')))?;
            let offset_at = mode.find(['+', '-'])?;
            let (size, offsets) = mode.split_at(offset_at);
            let (width, height) = size.split_once('x')?;
            let y_at = offsets[1..].find(['+', '-'])? + 1;
            let (x, y) = offsets.split_at(y_at);
            Some(Source {
                id: format!("monitor:{name}"),
                name: format!("{name} ({size})"),
                rect: Rect {
                    x: x.parse().ok()?,
                    y: y.parse().ok()?,
                    width: width.parse().ok()?,
                    height: height.parse().ok()?,
                },
            })
        })
        .collect()
}
pub fn union(sources: &[Source]) -> Option<Rect> {
    let first = sources.first()?.rect;
    let mut left = i64::from(first.x);
    let mut top = i64::from(first.y);
    let mut right = left + i64::from(first.width);
    let mut bottom = top + i64::from(first.height);
    for source in sources {
        let r = source.rect;
        left = left.min(r.x.into());
        top = top.min(r.y.into());
        right = right.max(i64::from(r.x) + i64::from(r.width));
        bottom = bottom.max(i64::from(r.y) + i64::from(r.height));
    }
    Some(Rect {
        x: left.try_into().ok()?,
        y: top.try_into().ok()?,
        width: (right - left).try_into().ok()?,
        height: (bottom - top).try_into().ok()?,
    })
}
#[cfg(target_os = "linux")]
fn niri_outputs(value: &serde_json::Value) -> Vec<Source> {
    let Some(outputs) = value.as_object() else { return vec![] };
    outputs.iter().filter_map(|(name, output)| {
        let mode = &output["modes"][output["current_mode"].as_u64()? as usize];
        let width = u32::try_from(mode["width"].as_u64()?).ok()?;
        let height = u32::try_from(mode["height"].as_u64()?).ok()?;
        if width == 0 || height == 0 { return None; }
        let model = output["model"].as_str().filter(|s| !s.is_empty()).unwrap_or(name);
        Some(Source { id: format!("monitor:{name}"), name: format!("{model} · {name} ({width} × {height})"),
            rect: Rect { x: output["logical"]["x"].as_i64().unwrap_or(0) as i32,
                y: output["logical"]["y"].as_i64().unwrap_or(0) as i32, width, height } })
    }).collect()
}
#[cfg(target_os = "linux")]
fn hyprland_outputs(value: &serde_json::Value) -> Vec<Source> {
    let Some(outputs) = value.as_array() else { return vec![] };
    outputs.iter().filter_map(|output| {
        if output["disabled"].as_bool() == Some(true) { return None; }
        let name = output["name"].as_str()?;
        let width = u32::try_from(output["width"].as_u64()?).ok()?;
        let height = u32::try_from(output["height"].as_u64()?).ok()?;
        if width == 0 || height == 0 { return None; }
        Some(Source { id: format!("monitor:{name}"), name: format!("{name} ({width} × {height})"),
            rect: Rect { x: output["x"].as_i64().unwrap_or(0) as i32,
                y: output["y"].as_i64().unwrap_or(0) as i32, width, height } })
    }).collect()
}
#[cfg(target_os = "linux")]
#[path = "wayland_outputs.rs"]
pub(crate) mod wayland_outputs;

pub fn monitors() -> Vec<Source> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let source = if std::env::var_os("NIRI_SOCKET").is_some() {
                crate::process::command("niri").args(["msg", "--json", "outputs"]).output().ok()
                    .filter(|o| o.status.success()).and_then(|o| serde_json::from_slice(&o.stdout).ok()).map(|value| niri_outputs(&value))
            } else if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                crate::process::command("hyprctl").args(["-j", "monitors"]).output().ok()
                    .filter(|o| o.status.success()).and_then(|o| serde_json::from_slice(&o.stdout).ok()).map(|value| hyprland_outputs(&value))
            } else { None };
            // Desktop launchers may inherit WAYLAND_DISPLAY without the compositor IPC socket.
            return source.filter(|outputs| !outputs.is_empty()).unwrap_or_else(wayland_outputs::discover);
        }
        crate::process::command("xrandr")
            .args(["--query"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| xrandr(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    }
    #[cfg(windows)]
    {
        let script="Add-Type -AssemblyName System.Windows.Forms; @([System.Windows.Forms.Screen]::AllScreens | ForEach-Object { @{id=('monitor:'+$_.DeviceName);name=$_.DeviceName;x=$_.Bounds.X;y=$_.Bounds.Y;width=$_.Bounds.Width;height=$_.Bounds.Height} }) | ConvertTo-Json -Compress";
        let output = crate::process::command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output();
        output
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice::<Vec<serde_json::Value>>(&o.stdout).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| {
                Some(Source {
                    id: v["id"].as_str()?.into(),
                    name: v["name"].as_str()?.into(),
                    rect: Rect {
                        x: v["x"].as_i64()?.try_into().ok()?,
                        y: v["y"].as_i64()?.try_into().ok()?,
                        width: v["width"].as_u64()?.try_into().ok()?,
                        height: v["height"].as_u64()?.try_into().ok()?,
                    },
                })
            })
            .collect()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        vec![]
    }
}
pub fn window_id(value: &str) -> Result<u64, String> {
    value
        .strip_prefix("window:")
        .and_then(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        .filter(|v| *v > 0)
        .ok_or_else(|| "Invalid window capture ID.".into())
}
pub fn windows() -> Vec<(String, String)> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return vec![];
        }
        let Some(output) = crate::process::command("wmctrl")
            .args(["-l"])
            .output()
            .ok()
            .filter(|o| o.status.success())
        else {
            return vec![];
        };
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let id = words.next()?;
                words.next()?;
                words.next()?;
                let name = words.collect::<Vec<_>>().join(" ");
                let id = format!("window:{id}");
                window_id(&id).ok()?;
                Some((id, format!("Window: {name}")))
            })
            .take(256)
            .collect()
    }
    #[cfg(windows)]
    {
        // Resolve a stable process window handle again at publication time.
        let script = "@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle } | ForEach-Object { @{id=('window:0x'+$_.MainWindowHandle.ToString('x'));name=$_.MainWindowTitle} }) | ConvertTo-Json -Compress";
        crate::process::command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice::<Vec<serde_json::Value>>(&o.stdout).ok())
            .unwrap_or_default()
            .into_iter()
            .take(256)
            .filter_map(|v| Some((v["id"].as_str()?.into(), v["name"].as_str()?.into())))
            .collect()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        vec![]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_monitor_bounds_include_all_outputs() {
        let monitors=xrandr("DP-1 connected primary 1920x1080+0+0\nDP-2 connected 2560x1440+1920+0\nDP-3 disconnected\n");
        assert_eq!(monitors.len(), 2);
        assert_eq!(monitors[1].id, "monitor:DP-2");
        let left = xrandr("DP-1 connected 1920x1080-1920+0");
        assert_eq!(left[0].rect.x, -1920);
        assert_eq!(
            union(&monitors),
            Some(Rect {
                x: 0,
                y: 0,
                width: 4480,
                height: 1440
            })
        );
        assert!(window_id("window:0x120003").is_ok());
        assert!(window_id("window:0x1; rm").is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn default_is_one_output_even_with_a_monitor_to_the_left() {
        let sources = xrandr("HDMI-1 connected 1920x1080-1920+0\nDP-1 connected 2560x1440+0+0");
        assert_eq!(monitor_rect(&sources, ""), Some(sources[1].rect));
        assert_eq!(monitor_rect(&sources, ALL_MONITORS), union(&sources));
        assert_eq!(monitor_rect(&sources, "monitor:HDMI-1"), Some(sources[0].rect));
        assert_eq!(monitor_rect(&sources, "monitor:missing"), None);
        assert_eq!(monitor_rect(&[], ""), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn wayland_parsers_keep_only_active_named_outputs() {
        let niri = serde_json::json!({"DP-1":{"model":"Display","current_mode":0,"modes":[{"width":1920,"height":1080}],"logical":{"x":0,"y":0}},"HDMI-A-1":{"current_mode":null,"modes":[],"logical":null}});
        let found = niri_outputs(&niri);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "monitor:DP-1");
        assert_eq!(found[0].rect.width, 1920);
        let hypr = serde_json::json!([{"name":"DP-2","width":2560,"height":1440,"x":1920,"y":0},{"name":"DP-3","disabled":true,"width":1920,"height":1080}]);
        let found = hyprland_outputs(&hypr);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "monitor:DP-2");
    }
}
