//! Resolve bundled vendor media tools and keep background workers windowless.
/// Short-lived preview only: never use this deadline for sustained playback.
/// File-backed output avoids a reader thread stuck on an inherited pipe. The
/// child guard kills and reaps on every error, cancellation and unwind.
pub fn run_preview(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
    cancel: &std::sync::atomic::AtomicBool,
    limit: usize,
) -> Result<Vec<u8>, String> {
    use std::{
        io::{Read, Seek, SeekFrom},
        process::Stdio,
        sync::atomic::Ordering,
        time::{Duration, Instant},
    };
    if cancel.load(Ordering::Acquire) {
        return Err("Preview cancelled".into());
    }
    let mut output = tempfile::tempfile().map_err(|e| e.to_string())?;
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(output.try_clone().map_err(|e| e.to_string())?);
    struct Reap(std::process::Child);
    impl Drop for Reap {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Reap(command.spawn().map_err(|e| e.to_string())?);
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("Preview cancelled".into());
        }
        if Instant::now() >= deadline {
            return Err("Preview timed out".into());
        }
        if output.metadata().map_err(|e| e.to_string())?.len() > limit as u64 {
            return Err("Preview output exceeds memory limit".into());
        }
        if let Some(status) = child.0.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err("Preview failed".into());
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    output.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    output
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Preview output exceeds memory limit".into());
    }
    Ok(bytes)
}
const PLAYBACK_DEMUXERS: &str =
    "mov,matroska,webm,avi,mpeg,mpegts,mpegvideo,m4v,ogg,flv,asf,mp3,wav,flac,aac,aiff,amr";

/// A playlist can be disguised as an attachment. Restrict its demuxer as well
/// as its protocol because demuxers can open nested inputs.
pub fn local_media_command(name: &str) -> std::process::Command {
    let mut command = command(name);
    // Local previews can decode still images, and ffplay consumes raw PCM.
    let demuxers = format!(
        "{PLAYBACK_DEMUXERS},ac3,apng,bmp_pipe,gif,gif_pipe,jpeg_pipe,png_pipe,tiff_pipe,webp_pipe,s16le"
    );
    command.args([
        "-protocol_whitelist",
        "file,pipe",
        "-format_whitelist",
        &demuxers,
    ]);
    command
}

/// Only the app-created capability URL can become a network media input. The
/// explicit demuxer list excludes playlists and formats which follow nested URLs.
pub fn playback_command(name: &str, path: &std::path::Path) -> std::process::Command {
    if !is_ram_playback(path.to_string_lossy().as_ref()) {
        return local_media_command(name);
    }
    let mut cmd = command(name);
    cmd.args([
        "-protocol_whitelist",
        "http,tcp",
        "-format_whitelist",
        PLAYBACK_DEMUXERS,
        "-rw_timeout",
        "15000000",
    ]);
    cmd
}

pub fn is_ram_playback(value: &str) -> bool {
    screenshare::network::api::is_ram_playback(value)
}

/// Metadata and first-frame output for streamed media must not use a disk spool.
pub fn run_ram_preview(command: &mut std::process::Command, timeout: std::time::Duration,
    cancel: &std::sync::atomic::AtomicBool, limit: usize) -> Result<Vec<u8>, String> {
    use std::{io::Read, process::Stdio, sync::atomic::Ordering, time::{Duration,Instant}};
    if cancel.load(Ordering::Acquire) {return Err("Preview cancelled".into());}
    command.stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped());
    let mut child=command.spawn().map_err(|_|"Could not start media decoder")?;
    let stdout=child.stdout.take().ok_or("Media decoder pipe unavailable")?;
    let reader=std::thread::spawn(move || {
        let mut bytes=Vec::new();
        stdout.take(limit as u64+1).read_to_end(&mut bytes).map(|_|bytes)
    });
    let deadline=Instant::now()+timeout;
    let status=loop {
        if cancel.load(Ordering::Acquire) || Instant::now()>=deadline {break Err("Media preparation cancelled or timed out");}
        match child.try_wait() {
            Ok(Some(status))=>break if status.success(){Ok(())}else{Err("Media decoder failed")},
            Ok(None)=>std::thread::sleep(Duration::from_millis(10)),
            Err(_)=>break Err("Media decoder unavailable"),
        }

    };
    let _=child.kill(); let _=child.wait();
    let bytes=reader.join().map_err(|_|"Media reader failed")?.map_err(|_|"Media reader failed")?;
    status?;
    if bytes.len()>limit {return Err("Media decoder output limit".into());}
    Ok(bytes)
}

pub fn command(name: &str) -> std::process::Command {
    let filename = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let adjacent = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join(&filename)))
        .filter(|p| p.is_file());
    let command = std::process::Command::new(adjacent.unwrap_or_else(|| name.into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(0x08000000);
        return command;
    }
    #[cfg(not(windows))]
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn stage_c_cancel_kills_and_reaps_without_pipe_readers() {
        use std::{
            sync::{
                atomic::{AtomicBool, Ordering},
                Arc,
            },
            time::{Duration, Instant},
        };
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("pid");
        let cancel = Arc::new(AtomicBool::new(false));
        let trigger = cancel.clone();
        let file = pidfile.clone();
        let task = std::thread::spawn(move || {
            let mut cmd = std::process::Command::new("python3");
            cmd.args([
                "-c",
                "import os,sys,time;open(sys.argv[1],'w').write(str(os.getpid()));time.sleep(30)",
            ])
            .arg(file);
            run_preview(&mut cmd, Duration::from_secs(5), &trigger, 4096)
        });
        let deadline = Instant::now() + Duration::from_secs(2);
        let pid = loop {
            if let Ok(text) = std::fs::read_to_string(&pidfile) {
                if text.trim().parse::<u32>().is_ok() {
                    break text;
                }
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        };
        let start = Instant::now();
        cancel.store(true, Ordering::Release);
        assert!(task.join().unwrap().unwrap_err().contains("cancelled"));
        assert!(start.elapsed() < Duration::from_millis(300));
        assert!(
            !std::path::Path::new("/proc").join(pid.trim()).exists(),
            "child survived or was not reaped"
        );
    }

    #[test]
    fn stage_c_output_limit_and_precancel() {
        use std::{sync::atomic::AtomicBool, time::Duration};
        let mut cmd = command("ffmpeg");
        cmd.args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=s=128x128",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ]);
        assert!(run_preview(
            &mut cmd,
            Duration::from_secs(3),
            &AtomicBool::new(false),
            16
        )
        .unwrap_err()
        .contains("limit"));
        let mut absent = std::process::Command::new("this-command-must-never-start");
        assert!(run_preview(
            &mut absent,
            Duration::from_secs(1),
            &AtomicBool::new(true),
            16
        )
        .unwrap_err()
        .contains("cancelled"));
    }

    #[cfg(unix)]
    #[test]
    fn stage_c_fifo_deadline_and_next_file() {
        use std::{
            io::Write,
            sync::{atomic::AtomicBool, Arc},
            time::{Duration, Instant},
        };
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("blocked.mp4");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        let playlist = dir.path().join("fixture.mpd");
        std::fs::write(&playlist, format!(r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011" type="static" minBufferTime="PT1S" mediaPresentationDuration="PT1S"><Period duration="PT1S"><AdaptationSet mimeType="video/mp4"><Representation id="1" bandwidth="1000"><BaseURL>{}</BaseURL><SegmentBase indexRange="0-100"><Initialization range="0-100"/></SegmentBase></Representation></AdaptationSet></Period></MPD>"#, fifo.display())).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        // Nonblocking rescue writer bounds the RED reproduction too; never leaves a child.
        let rescue = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            use std::os::unix::fs::OpenOptionsExt;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(fifo)
            {
                let _ = file.write_all(b"invalid local fixture");
            }
        });
        let started = Instant::now();
        let mut cmd = local_media_command("ffprobe");
        cmd.args(["-v", "error"]).arg(&playlist);
        let result = run_preview(&mut cmd, Duration::from_millis(100), &cancel, 4096);
        let elapsed = started.elapsed();
        rescue.join().unwrap();
        assert!(result.is_err());
        assert!(
            elapsed < Duration::from_millis(300),
            "blocked for {elapsed:?}"
        );
        let mut valid = command("ffmpeg");
        valid.args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=s=16x16",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ]);
        assert!(
            !run_preview(&mut valid, Duration::from_secs(3), &cancel, 4096)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn local_media_rejects_playlists_before_opening_nested_inputs() {
        let directory = tempfile::tempdir().unwrap();
        let playlist = directory.path().join("attachment.mp4");
        std::fs::write(&playlist, r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011" type="static" minBufferTime="PT1S" mediaPresentationDuration="PT1S">
<Period duration="PT1S"><AdaptationSet mimeType="video/mp4"><Representation id="1" bandwidth="1000">
<BaseURL>http://127.0.0.1:9/segment.mp4</BaseURL><SegmentBase indexRange="0-100"><Initialization range="0-100"/></SegmentBase>
</Representation></AdaptationSet></Period></MPD>"#).unwrap();
        for tool in ["ffprobe", "ffmpeg"] {
            let mut command = local_media_command(tool);
            command.args(["-v", "error", "-i"]).arg(&playlist);
            if tool == "ffmpeg" {
                command.args(["-f", "null", "-"]);
            }
            let output = command.output().unwrap();
            assert!(!output.status.success());
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(
                error.contains("Format not on whitelist"),
                "{tool}: {error}"
            );
            assert!(
                !error.contains("Connection refused"),
                "{tool} attempted a connection"
            );
        }
    }
}
