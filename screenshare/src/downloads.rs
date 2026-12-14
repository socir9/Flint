//! Save local chat attachments without blocking the UI thread.
use crate::AppWindow;
use slint::{ComponentHandle, Model};
#[cfg(not(windows))]
use std::process::Command;
use std::{
    cell::Cell,
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

pub struct Runtime {
    _timer: slint::Timer,
}

fn destination(name: &str) -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    {
        return Ok(rfd::FileDialog::new()
            .set_title("Save attachment")
            .set_file_name(
                Path::new(name)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
            )
            .save_file());
    }
    #[cfg(not(windows))]
    {
        let suggested = std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join("Downloads"))
            .filter(|path| path.is_dir())
            .unwrap_or_else(std::env::temp_dir)
            .join(
                Path::new(name)
                    .file_name()
                    .unwrap_or_else(|| std::ffi::OsStr::new("attachment")),
            );
        let (output, kde) = match Command::new("zenity")
            .args([
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                "--title=Download attachment",
            ])
            .arg(format!("--filename={}", suggested.display()))
            .output()
        {
            Ok(output) => (output, false),
            Err(_) => (
                Command::new("kdialog")
                    .arg("--getsavefilename")
                    .arg(&suggested)
                    .arg("*")
                    .args(["--title", "Download attachment"])
                    .output()
                    .map_err(|_| {
                        "Could not open the save dialog. Install zenity or kdialog.".to_string()
                    })?,
                true,
            ),
        };
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        if !output.status.success() {
            return Err("The save dialog could not open. Please try again.".into());
        }
        let value = String::from_utf8(output.stdout)
            .map_err(|_| "Invalid destination filename.".to_string())?;
        let value = value.trim_end_matches(['\r', '\n']);
        if value.is_empty() {
            return Ok(None);
        }
        let path = PathBuf::from(value);
        if kde && path.exists() {
            let status = Command::new("kdialog")
                .arg("--warningyesno")
                .arg(format!("Replace {}?", path.display()))
                .status()
                .map_err(|_| "Could not confirm replacing the existing file.".to_string())?;
            if !status.success() {
                return Ok(None);
            }
        }
        Ok(Some(path))
    }
}

/// Stage the copy beside the destination so a failed copy preserves any old file.
fn save(source: &Path, target: &Path) -> Result<(), String> {
    let source_meta = fs::metadata(source).map_err(|e| format!("Attachment unavailable: {e}"))?;
    if !source_meta.is_file() {
        return Err("The attachment is not a file.".into());
    }
    if let Ok(_target_meta) = fs::metadata(target) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if source_meta.dev() == _target_meta.dev() && source_meta.ino() == _target_meta.ino() {
                return Ok(());
            }
        }
        if fs::canonicalize(source).ok() == fs::canonicalize(target).ok() {
            return Ok(());
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let directory = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (temporary, mut file) = loop {
        let path = directory.join(format!(
            ".flint-download-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => break (path, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not save attachment: {e}")),
        }
    };
    let result = (|| -> std::io::Result<()> {
        let mut input = fs::File::open(source)?;
        std::io::copy(&mut input, &mut file)?;
        file.sync_all()?;
        fs::rename(&temporary, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|e| format!("Could not save attachment: {e}"))
}

pub fn setup(app: &AppWindow) -> Runtime {
    let busy = Rc::new(Cell::new(false));
    let (sender, receiver) = mpsc::channel();
    let weak = app.as_weak();
    let pending = busy.clone();
    let download = move |id, index: i32| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if pending.get() {
            app.set_chat_status("A download is already in progress.".into());
            return;
        }
        let Some(message) = app
            .get_chat_messages()
            .iter()
            .find(|m| m.id == id && !m.attachment.is_empty())
        else {
            app.set_chat_status("This attachment is no longer available.".into());
            return;
        };
        let (path, name) = if index == 0 {
            (message.attachment_path.clone(), message.attachment.clone())
        } else {
            let Some(file) = message
                .extra_attachments
                .iter()
                .find(|file| file.index == index)
            else {
                app.set_chat_status("Attachment unavailable.".into());
                return;
            };
            (file.path, file.name)
        };
        let remote=path.is_empty();
        let path = PathBuf::from(path.as_str());
        let name = name.to_string();
        let conversation = app.get_chat_active_id().to_string();
        pending.set(true);
        app.set_chat_status("Choose where to save the attachment…".into());
        let sender = sender.clone();
        std::thread::spawn(move || {
            let result = destination(&name).and_then(|target| match target {
                Some(target) => if remote {Ok(Some(target))} else {save(&path, &target).map(|()| Some(target))},
                None => Ok(None),
            });
            let _ = sender.send((conversation, id, index, remote, result));
        });
    };
    let first = download.clone();
    app.on_chat_download_attachment(move |id| first(id, 0));
    app.on_chat_download_attachment_at(download);
    let weak = app.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            while let Ok((conversation, id, index, remote, result)) = receiver.try_recv() {
                busy.set(false);
                if let Some(app) = weak.upgrade() {
                    if app.get_chat_active_id() != conversation {
                        continue;
                    }
                    if remote {
                        if let Ok(Some(target))=&result {
                            app.invoke_chat_save_attachment_to(id,index,target.to_string_lossy().into_owned().into());
                            continue;
                        }
                    }
                    app.set_chat_status(match result {
                        Ok(Some(path)) => format!("Saved to {}", path.display()).into(),
                        Ok(None) => "Download cancelled.".into(),
                        Err(error) => error.into(),
                    });
                }
            }
        },
    );
    Runtime { _timer: timer }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_attachment_bytes_and_preserves_source() {
        let folder = std::env::temp_dir().join(format!("flint-save-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let source = folder.join("source.mp4");
        let target = folder.join("saved.mp4");
        fs::write(&source, b"attachment bytes\0\xff").unwrap();
        fs::write(&target, b"old file").unwrap();
        save(&source, &target).unwrap();
        assert_eq!(fs::read(&source).unwrap(), fs::read(&target).unwrap());
        save(&source, &source).unwrap();
        let alias = folder.join("alias.mp4");
        fs::hard_link(&source, &alias).unwrap();
        save(&source, &alias).unwrap();
        assert_eq!(fs::read(&source).unwrap(), b"attachment bytes\0\xff");
        assert!(save(&folder.join("missing"), &target).is_err());
        assert_eq!(fs::read(&target).unwrap(), fs::read(&source).unwrap());
        assert!(save(&source, &folder.join("missing-dir/file")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
