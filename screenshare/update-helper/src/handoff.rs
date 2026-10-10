//! A detached worker cannot mutate until its coordinator explicitly commits.
//! Closing either control pipe leaves the verified installation untouched.
use orbitchat_update_core::{Error, Result};
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Commit,
    Cancel,
}

fn read_decision(input: impl Read + Send + 'static, timeout: Duration) -> Result<Decision> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        // Read at most one bounded line, including a mandatory final newline.
        let mut bytes = Vec::new();
        let result = BufReader::new(input.take(9))
            .read_until(b'\n', &mut bytes)
            .map_err(Error::from)
            .and_then(|_| match bytes.as_slice() {
                b"commit\n" => Ok(Decision::Commit),
                b"cancel\n" | b"" => Ok(Decision::Cancel),
                _ => Err(Error::new("handoff", "Invalid bounded handoff decision")),
            });
        let _ = send.send(result);
    });
    receive
        .recv_timeout(timeout)
        .map_err(|_| Error::new("handoff", "Handoff decision timed out or disconnected"))?
}

/// Called inside the existing verified-owner readiness callback: even an owner
/// that has already exited cannot release this gate without an explicit commit.
pub fn await_commit() -> Result<()> {
    match read_decision(std::io::stdin(), Duration::from_secs(120))? {
        Decision::Commit => Ok(()),
        Decision::Cancel => Err(Error::new("handoff", "Handoff was cancelled before commit")),
    }
}

struct GatedChild {
    child: Child,
    armed: bool,
}
impl GatedChild {
    fn spawn(command: &mut Command) -> Result<Self> {
        Ok(Self {
            child: command
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
            armed: true,
        })
    }
    fn id(&self) -> u32 {
        self.child.id()
    }
    fn wait_ready(
        &mut self,
        mut ready: impl FnMut(u32) -> Result<bool>,
        timeout: Duration,
    ) -> Result<()> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.child.try_wait()?.is_some() {
                return Err(Error::new(
                    "handoff",
                    "Gated updater exited before acknowledgement",
                ));
            }
            if ready(self.id())? {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(Error::new("handoff", "Gated updater did not acknowledge"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn stop(&mut self) -> Result<()> {
        if !self.armed {
            return Err(Error::new("handoff", "Cannot cancel a committed updater"));
        }
        // This child is provably pre-mutation: no complete commit line was sent.
        // Retain the process handle until confirmed stopped; never kill by PID.
        if self.child.try_wait()?.is_none() {
            self.child.kill()?;
        }
        self.child.wait()?;
        drop(self.child.stdin.take());
        self.armed = false;
        Ok(())
    }
    fn commit(&mut self) -> Result<()> {
        let mut pipe = self
            .child
            .stdin
            .take()
            .ok_or_else(|| Error::new("handoff", "Gated updater has no commit channel"))?;
        pipe.write_all(b"commit\n")?;
        // ChildStdin is an unbuffered OS pipe. The complete line is the commit
        // point: after it is delivered, never kill a possibly mutating worker.
        self.armed = false;
        let _ = pipe.flush();
        drop(pipe);
        Ok(())
    }
}
impl Drop for GatedChild {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.stop();
        }
    }
}

/// The caller has already dropped its transaction/store locks. Cleanup runs
/// only after the exact child is confirmed stopped and may reacquire those locks.
pub fn coordinate(
    command: &mut Command,
    ready: impl FnMut(u32) -> Result<bool>,
    cleanup: impl FnOnce(u32) -> Result<()>,
) -> Result<bool> {
    coordinate_with_control(
        command,
        ready,
        cleanup,
        std::io::stdin(),
        &mut std::io::stdout().lock(),
    )
}

fn coordinate_with_control(
    command: &mut Command,
    ready: impl FnMut(u32) -> Result<bool>,
    cleanup: impl FnOnce(u32) -> Result<()>,
    input: impl Read + Send + 'static,
    output: &mut impl Write,
) -> Result<bool> {
    let mut child = GatedChild::spawn(command)?;
    let decision = (|| {
        child.wait_ready(ready, Duration::from_secs(90))?;
        writeln!(output, "{}", serde_json::json!({"status":"handoff-ready"}))?;
        output.flush()?;
        read_decision(input, Duration::from_secs(30))
    })();
    match decision {
        Ok(Decision::Commit) => {
            if let Err(error) = child.commit() {
                child.stop()?;
                cleanup(child.id())?;
                return Err(error);
            }
            Ok(true)
        }
        decision => {
            child.stop()?;
            cleanup(child.id())?;
            decision.map(|_| false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, path::Path, process::Command};

    // Removing the commit gate must let this process fixture mutate before the
    // parent authorizes it, making the owner-exit/cancel tests fail.
    #[test]
    fn worker_fixture() {
        let Some(root) = std::env::var_os("ORBITCHAT_HANDOFF_TEST_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        if std::env::var("ORBITCHAT_HANDOFF_TEST_ROLE").as_deref() == Ok("owner") {
            std::fs::write(root.join("owner-ready"), b"ready").unwrap();
            let mut byte = [0];
            let _ = std::io::Read::read(&mut std::io::stdin(), &mut byte);
            return;
        }
        let owner: u32 = std::env::var("ORBITCHAT_HANDOFF_TEST_OWNER")
            .unwrap()
            .parse()
            .unwrap();
        let worker_lock = std::fs::File::create(root.join("worker.lock")).unwrap();
        worker_lock.lock().unwrap();
        let result =
            crate::process::wait_owner_ready(owner, &std::env::current_exe().unwrap(), || {
                std::fs::write(root.join("worker-ready"), b"ready")?;
                await_commit()
            });
        if result.is_ok() {
            std::fs::write(root.join("mutated"), b"authorized mutation").unwrap();
        }
    }

    fn command(root: &Path, role: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "process::handoff::tests::worker_fixture",
                "--nocapture",
            ])
            .env("ORBITCHAT_HANDOFF_TEST_ROOT", root)
            .env("ORBITCHAT_HANDOFF_TEST_ROLE", role)
            .env("DISABLE_TELEMETRY", "1");
        crate::process::hidden(&mut command);
        command
    }

    fn owner(root: &Path) -> GatedChild {
        let mut child = GatedChild::spawn(&mut command(root, "owner")).unwrap();
        child
            .wait_ready(
                |_| Ok(root.join("owner-ready").exists()),
                Duration::from_secs(10),
            )
            .unwrap();
        child
    }

    fn worker(root: &Path, owner: u32) -> GatedChild {
        let mut command = command(root, "worker");
        command.env("ORBITCHAT_HANDOFF_TEST_OWNER", owner.to_string());
        let mut child = GatedChild::spawn(&mut command).unwrap();
        child
            .wait_ready(
                |_| Ok(root.join("worker-ready").exists()),
                Duration::from_secs(10),
            )
            .unwrap();
        child
    }

    fn wait_finished(child: &mut GatedChild) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while child.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "owned child did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn owner_exit_cannot_mutate_until_explicit_commit() {
        let root = tempfile::tempdir().unwrap();
        let mut owner = owner(root.path());
        let mut worker = worker(root.path(), owner.id());
        owner.stop().unwrap();
        // The owner is verifiably gone while the real worker remains gated.
        assert!(owner.child.try_wait().unwrap().is_some());
        let deadline = Instant::now() + Duration::from_millis(250);
        while Instant::now() < deadline {
            assert!(worker.child.try_wait().unwrap().is_none());
            assert!(!root.path().join("mutated").exists());
            std::thread::sleep(Duration::from_millis(10));
        }
        worker.commit().unwrap();
        wait_finished(&mut worker);
        assert_eq!(
            std::fs::read(root.path().join("mutated")).unwrap(),
            b"authorized mutation"
        );
    }

    #[test]
    fn cancellation_stops_and_waits_for_only_the_gated_worker() {
        let root = tempfile::tempdir().unwrap();
        let mut owner = owner(root.path());
        let mut worker = worker(root.path(), owner.id());
        worker.stop().unwrap();
        assert!(worker.child.try_wait().unwrap().is_some());
        assert!(owner.child.try_wait().unwrap().is_none());
        owner.stop().unwrap();
        assert!(!root.path().join("mutated").exists());
    }

    #[test]
    fn closed_commit_pipe_cannot_mutate_after_owner_exit() {
        let root = tempfile::tempdir().unwrap();
        let mut owner = owner(root.path());
        let mut worker = worker(root.path(), owner.id());
        owner.stop().unwrap();
        drop(worker.child.stdin.take());
        wait_finished(&mut worker);
        assert!(!root.path().join("mutated").exists());
    }

    #[test]
    fn coordinator_cancel_and_eof_confirm_cleanup_before_returning() {
        for input in [b"cancel\n".as_slice(), b""] {
            let root = tempfile::tempdir().unwrap();
            let mut owner = owner(root.path());
            let mut command = command(root.path(), "worker");
            command.env("ORBITCHAT_HANDOFF_TEST_OWNER", owner.id().to_string());
            let mut cleaned = false;
            let mut output = Vec::new();
            let committed = coordinate_with_control(
                &mut command,
                |_| Ok(root.path().join("worker-ready").exists()),
                |_| {
                    // Cleanup must run after wait, when the real worker's lock
                    // is released; a fire-and-forget kill is insufficient.
                    let lock = std::fs::OpenOptions::new()
                        .write(true)
                        .open(root.path().join("worker.lock"))?;
                    lock.try_lock()
                        .map_err(|error| Error::new("handoff", error.to_string()))?;
                    cleaned = true;
                    Ok(())
                },
                Cursor::new(input.to_vec()),
                &mut output,
            )
            .unwrap();
            assert!(!committed);
            assert!(cleaned);
            assert!(owner.child.try_wait().unwrap().is_none());
            owner.stop().unwrap();
            assert!(!root.path().join("mutated").exists());
            let ready: serde_json::Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(ready["status"], "handoff-ready");
        }
    }

    #[test]
    fn coordinator_commit_releases_worker_without_cancellation_cleanup() {
        let root = tempfile::tempdir().unwrap();
        let mut owner = owner(root.path());
        let mut command = command(root.path(), "worker");
        command.env("ORBITCHAT_HANDOFF_TEST_OWNER", owner.id().to_string());
        let mut output = Vec::new();
        let committed = coordinate_with_control(
            &mut command,
            |_| {
                if !root.path().join("worker-ready").exists() {
                    return Ok(false);
                }
                owner.stop()?;
                Ok(true)
            },
            |_| panic!("a committed worker must not run cancellation cleanup"),
            Cursor::new(b"commit\n".to_vec()),
            &mut output,
        )
        .unwrap();
        assert!(committed);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !root.path().join("mutated").exists() {
            assert!(Instant::now() < deadline, "committed worker did not mutate");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            std::fs::read(root.path().join("mutated")).unwrap(),
            b"authorized mutation"
        );
        // Observe worker completion through its OS lock before removing its
        // owned temporary directory, including on Windows.
        loop {
            let lock = std::fs::OpenOptions::new()
                .write(true)
                .open(root.path().join("worker.lock"))
                .unwrap();
            if lock.try_lock().is_ok() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "committed worker retained its lock"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn decision_requires_exact_bounded_newline_and_eof_cancels() {
        for (bytes, expected) in [
            (b"commit\n".as_slice(), Decision::Commit),
            (b"cancel\n".as_slice(), Decision::Cancel),
            (b"".as_slice(), Decision::Cancel),
        ] {
            assert_eq!(
                read_decision(Cursor::new(bytes.to_vec()), Duration::from_secs(1)).unwrap(),
                expected
            );
        }
        for bytes in [
            b"commit".as_slice(),
            b"COMMIT\n",
            b"commit \n",
            b"12345678901234567890\n",
        ] {
            assert!(read_decision(Cursor::new(bytes.to_vec()), Duration::from_secs(1)).is_err());
        }
    }

    #[test]
    fn unresponsive_decision_reader_has_a_deadline() {
        struct Blocked(std::sync::mpsc::Receiver<()>);
        impl Read for Blocked {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                let _ = self.0.recv();
                Ok(0)
            }
        }
        let (release, wait) = std::sync::mpsc::channel();
        let error = read_decision(Blocked(wait), Duration::from_millis(20)).unwrap_err();
        assert_eq!(error.code, "handoff");
        drop(release);
    }
}
