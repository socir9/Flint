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
pub fn monitors() -> Vec<Source> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return vec![];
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
}
