//! Picker-free capture for compositors with wlr-screencopy (including Niri).
//! A recorder is bound to each named output; FFmpeg combines them into the
//! fixed-size I420 stream consumed by the call and local preview.
use crate::capture_sources::{default_monitor, wayland_outputs::paced, Source, ALL_MONITORS};
use std::{os::fd::{AsRawFd, FromRawFd, OwnedFd}, os::unix::process::CommandExt, process::{Child, Command, Stdio}};

#[derive(Default)]
pub struct Recorders {
    children: Vec<Child>,
    workers: Vec<paced::Worker>,
}
impl Drop for Recorders {
    fn drop(&mut self) {
        for recorder in &mut self.children { let _ = recorder.kill(); }
        for recorder in &mut self.children { let _ = recorder.wait(); }
    }
}

pub fn selected<'a>(sources: &'a [Source], selector: &str) -> Result<Vec<&'a Source>, String> {
    if sources.is_empty() {
        return Err("No active Wayland monitors found. Check the compositor and refresh sources.".into());
    }
    if selector.is_empty() {
        return Ok(default_monitor(sources).into_iter().collect());
    }
    if selector == ALL_MONITORS {
        let mut chosen: Vec<_> = sources.iter().collect();
        chosen.sort_by_key(|source| (source.rect.x, source.rect.y));
        return Ok(chosen);
    }
    sources.iter().find(|source| source.id == selector)
        .map(|source| vec![source])
        .ok_or_else(|| "Selected monitor disconnected. Refresh sources.".into())
}

pub fn command(sources: &[&Source], width: u32, height: u32, fps: u64) -> Result<(Command, Recorders), String> {
    command_with_recorder(sources, width, height, fps, "wf-recorder")
}

fn command_with_recorder(sources: &[&Source], width: u32, height: u32, fps: u64, recorder_program: &str) -> Result<(Command, Recorders), String> {
    if sources.is_empty() { return Err("Choose a monitor before sharing.".into()); }
    if sources.len() > 16 { return Err("Too many monitors to combine in one stream.".into()); }
    let fps = fps.clamp(1, 120);
    let mut recorders = Recorders::default();
    let mut command = crate::process::command("ffmpeg");
    command.args(["-nostdin", "-hide_banner", "-loglevel", "error",
        "-filter_threads", "2", "-filter_complex_threads", "2"]);
    let mut pass_fds = Vec::with_capacity(sources.len());
    // Sample the compositor's timestamps before pixel conversion. wf-recorder's
    // --framerate uses the fps filter, which fills a stall with duplicate frames.
    // Count time slots rather than waiting 1/fps after each frame (144 -> 60).
    // Allow a frame to arrive 10% of a slot early so sub-ms timestamp
    // jitter at matching refresh and stream rates doesn't drop it.
    let slot = |t: &str| format!("floor(({t}-start_t)*{fps}+0.1)");
    let mut filter = format!(
        "select='isnan(prev_selected_t)+gt({},{})'",
        slot("t"),
        slot("prev_selected_t")
    );
    if sources.len() == 1 {
        // Bound pipe traffic before rotation. Let the final scale/pad below
        // handle the actual orientation reported by the recorder.
        let edge = width.max(height);
        filter.push_str(&format!(",scale='min(iw,{edge})':'min(ih,{edge})':force_original_aspect_ratio=decrease:force_divisible_by=2:flags=fast_bilinear"));
    }
    for (index, source) in sources.iter().enumerate() {
        let name = source.id.strip_prefix("monitor:").ok_or("Invalid monitor selection.")?;
        let input = format!("pipe:{}", 3 + index);
        if recorder_program == "wf-recorder" {
            if let Some((reader, worker)) = paced::start(name, fps, &mut command) {
                pass_fds.push(capture_fd(reader.as_raw_fd())?);
                recorders.workers.push(worker);
                command.args(["-i", &input]);
                continue;
            }
        }
        let mut recorder = if recorder_program == "wf-recorder" { crate::process::command(recorder_program) } else { Command::new(recorder_program) };
        // Yield CPU to the compositor and game under load. Only the child
        // changes priority, and failure to lower priority is harmless.
        unsafe {
            recorder.pre_exec(|| {
                libc::nice(5);
                Ok(())
            });
        }
        let recorder = recorder
            .args(["--output", name, "--codec", "rawvideo", "--muxer", "nut", "--pixel-format", "yuv420p", "--no-damage", "--filter", &filter])
            .args(["--file", "pipe:1"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn().map_err(|_| "Could not start Wayland recorder. Install wf-recorder and check compositor capture support.")?;
        recorders.children.push(recorder);
        let stdout = recorders.children.last().unwrap().stdout.as_ref().unwrap();
        pass_fds.push(capture_fd(stdout.as_raw_fd())?);
        command.args(["-probesize", "32768", "-analyzeduration", "1", "-f", "nut", "-i", &input]);
    }
    let scale = format!("scale={width}:{height}:force_original_aspect_ratio=decrease:flags=fast_bilinear,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2");
    if sources.len() == 1 {
        command.args(["-vf", &scale]);
    } else {
        let resized = (0..sources.len())
            .map(|i| format!("[{i}:v]scale=-2:{height}:flags=fast_bilinear,format=yuv420p,setsar=1[t{i}];"))
            .collect::<String>();
        let inputs = (0..sources.len()).map(|i| format!("[t{i}]")).collect::<String>();
        // Mixed recorder clocks can make hstack emit on both sets of timestamps.
        // Apply the same slot limit to the composite before final conversion.
        command.args(["-filter_complex"])
            .arg(format!("{resized}{inputs}hstack=inputs={}:shortest=1,{filter},{scale}[out]", sources.len()))
            .args(["-map", "[out]"]);
    }
    // The recorder already sets cadence. Do not synthesize duplicate frames
    // to fill timestamp gaps after a compositor stall.
    command.args(["-an", "-fps_mode", "passthrough", "-threads:v", "1",
        "-pix_fmt", "yuv420p", "-f", "rawvideo", "pipe:1"]);
    unsafe {
        command.pre_exec(move || {
            libc::nice(5);
            for (index, fd) in pass_fds.iter().enumerate() {
                if libc::dup2(fd.as_raw_fd(), 3 + index as i32) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    Ok((command, recorders))
}

fn capture_fd(source: i32) -> Result<OwnedFd, String> {
    let fd = unsafe { libc::fcntl(source, libc::F_DUPFD_CLOEXEC, 256) };
    if fd < 0 { Err("Could not prepare Wayland capture pipes.".to_string()) }
    else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture_sources::Rect;
    #[test]
    fn both_selects_all_outputs_in_screen_order() {
        let sources = vec![
            Source { id:"monitor:DP-2".into(), name:"right".into(), rect:Rect{x:1920,y:0,width:1920,height:1080} },
            Source { id:"monitor:DP-1".into(), name:"left".into(), rect:Rect{x:0,y:0,width:1920,height:1080} },
        ];
        let default = selected(&sources, "").unwrap();
        assert_eq!(default.len(), 1);
        assert_eq!(default[0].id, "monitor:DP-1");
        let both = selected(&sources, ALL_MONITORS).unwrap();
        assert_eq!(both.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["monitor:DP-1", "monitor:DP-2"]);
        assert_eq!(selected(&sources, "monitor:DP-2").unwrap().len(), 1);
        assert!(selected(&sources, "monitor:missing").is_err());
    }
    #[test]
    fn high_refresh_capture_limits_stream_without_replaying_a_gap() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let recorder = folder.path().join("synthetic-high-refresh");
        // Reproduce wf-recorder's fps filter when --framerate is requested.
        std::fs::write(&recorder, br#"#!/bin/sh
filter=null
rate=144
while [ "$#" -gt 0 ]; do
    case "$1" in
        --output) if [ "$2" = DP-2 ]; then rate=60; fi ;;
        --framerate) filter="fps=$2" ;;
        --filter) filter="$2" ;;
    esac
    shift
done
exec ffmpeg -nostdin -v error -f lavfi -i "testsrc2=s=320x180:r=$rate:d=1" \
    -vf "settb=1/1000000,setpts=PTS+500*sin(N)+gte(T\,0.5)*500000,$filter" \
    -fps_mode passthrough -c:v rawvideo -pix_fmt yuv420p -f nut pipe:1
"#).unwrap();
        std::fs::set_permissions(&recorder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let outputs = ["DP-1", "DP-2"].map(|name| Source {
            id: format!("monitor:{name}"),
            name: name.into(),
            rect: Rect { x: 0, y: 0, width: 320, height: 180 },
        });
        for source in &outputs {
            let (mut command, _guard) =
                command_with_recorder(&[source], 160, 90, 60, recorder.to_str().unwrap()).unwrap();
            let output = command.output().unwrap();
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            assert_eq!(output.stdout.len(), 60 * 160 * 90 * 3 / 2, "{}", source.name);
        }
        // The individual clocks produce different timestamps even at the same target FPS.
        let (mut command, _guard) = command_with_recorder(
            &[&outputs[0], &outputs[1]], 160, 90, 60, recorder.to_str().unwrap(),
        ).unwrap();
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.stdout.len(), 60 * 160 * 90 * 3 / 2, "combined 144 Hz and 60 Hz");
    }

    #[test]
    fn recorder_timestamp_gap_does_not_duplicate_frames() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let recorder = folder.path().join("synthetic-gap");
        std::fs::write(&recorder, br#"#!/bin/sh
exec ffmpeg -nostdin -v error -f lavfi -i testsrc2=s=160x90:r=60 -frames:v 12 -vf 'setpts=PTS+gte(N\,6)*30' -fps_mode passthrough -c:v rawvideo -pix_fmt yuv420p -f nut pipe:1
"#).unwrap();
        std::fs::set_permissions(&recorder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let source = Source { id:"monitor:DP-1".into(), name:"left".into(), rect:Rect{x:0,y:0,width:160,height:90} };
        let (mut command, _guard) = command_with_recorder(&[&source], 160, 90, 60, recorder.to_str().unwrap()).unwrap();
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.stdout.len(), 12 * 160 * 90 * 3 / 2);
    }

    #[test]
    fn two_synthetic_outputs_make_one_raw_frame_without_a_picker() {
        use std::{io::Read, os::unix::fs::PermissionsExt};
        let folder = tempfile::tempdir().unwrap();
        let recorder = folder.path().join("synthetic-recorder");
        std::fs::write(&recorder, b"#!/bin/sh\nexec ffmpeg -nostdin -v error -f lavfi -i testsrc2=size=160x90:rate=2 -frames:v 2 -c:v rawvideo -pix_fmt yuv420p -f nut pipe:1\n").unwrap();
        std::fs::set_permissions(&recorder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let sources = [
            Source { id:"monitor:DP-1".into(), name:"left".into(), rect:Rect{x:0,y:0,width:90,height:160} },
            Source { id:"monitor:DP-2".into(), name:"right".into(), rect:Rect{x:90,y:0,width:90,height:160} },
        ];
        let refs: Vec<_> = sources.iter().collect();
        let (mut command, _recorders) = command_with_recorder(&refs, 320, 90, 2, recorder.to_str().unwrap()).unwrap();
        let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut frame = vec![0u8; 320 * 90 * 3 / 2];
        child.stdout.take().unwrap().read_exact(&mut frame).unwrap();
        assert!(frame.iter().any(|byte| *byte != 0));
        let _ = child.kill();
        let _ = child.wait();
    }
}
