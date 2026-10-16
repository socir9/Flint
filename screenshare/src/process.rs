//! Resolve bundled vendor media tools and keep background workers windowless.
/// An attachment can contain a playlist even when its filename says MP4.
/// Local preview/playback must never follow network URLs embedded in that file.
pub fn local_media_command(name: &str) -> std::process::Command {
    let mut command = command(name);
    command.args(["-protocol_whitelist", "file,pipe"]);
    command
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

    #[test]
    fn local_media_enforces_explicit_protocol_policy_for_playlists() {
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
                error.contains("not on whitelist 'file,pipe'"),
                "{tool}: {error}"
            );
            assert!(
                !error.contains("Connection refused"),
                "{tool} attempted a connection"
            );
        }
    }
}
