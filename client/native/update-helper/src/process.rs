use orbitchat_update_core::{Error, Result};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
/// Only the already-supported renderer choice can cross an update restart.
pub fn restart_arguments(args: &[String]) -> Result<&[String]> {
    match args {
        [] => Ok(args),
        [flag, value] if flag == "--renderer" && matches!(value.as_str(), "gpu" | "software") => {
            Ok(args)
        }
        _ => Err(Error::new(
            "arguments",
            "Unsupported native restart arguments",
        )),
    }
}
/// Every child is owned by this invocation; only its own timed-out child can be
/// killed. Capture is bounded and no shell or inherited stdin is used.
pub fn output(command: &mut Command, timeout: Duration) -> Result<Vec<u8>> {
    run_output(command, Some(timeout))
}
/// Package-manager mutation must not be killed on an arbitrary health timeout.
pub fn output_wait(command: &mut Command) -> Result<Vec<u8>> {
    run_output(command, None)
}
fn bounded_read(mut reader: impl Read) -> std::io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    let mut truncated = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        let keep = count.min((64 * 1024usize).saturating_sub(bytes.len()));
        bytes.extend_from_slice(&buffer[..keep]);
        truncated |= keep < count;
    }
    Ok((bytes, truncated))
}
fn run_output(command: &mut Command, timeout: Option<Duration>) -> Result<Vec<u8>> {
    hidden(command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || bounded_read(stdout));
    let err = thread::spawn(move || bounded_read(stderr));
    let deadline = timeout.map(|timeout| Instant::now() + timeout);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = out.join();
            let _ = err.join();
            return Err(Error::new("timeout", "Native updater child timed out"));
        }
        thread::sleep(Duration::from_millis(25));
    };
    let (stdout, out_truncated) = out
        .join()
        .map_err(|_| Error::new("process", "Output reader panicked"))??;
    let (stderr, err_truncated) = err
        .join()
        .map_err(|_| Error::new("process", "Error reader panicked"))??;
    if !status.success() {
        return Err(Error::new(
            "startup",
            format!(
                "Native command failed ({status}): {}",
                String::from_utf8_lossy(&stderr)
            ),
        ));
    }
    if out_truncated || err_truncated {
        return Err(Error::new(
            "process",
            "Native command output exceeded limit",
        ));
    }
    Ok(stdout)
}
pub fn health(binary: &Path, version: &semver::Version) -> Result<()> {
    let bytes = output(
        Command::new(binary).arg("--build-info"),
        Duration::from_secs(30),
    )?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| {
        Error::new(
            "startup",
            "New native binary returned invalid build identity",
        )
    })?;
    if value["name"] != "OrbitChat"
        || value["runtime"] != "Rust"
        || value["version"] != version.to_string()
        || value["javascript_runtime"] != false
    {
        return Err(Error::new(
            "startup",
            "Native package build identity mismatch",
        ));
    }
    output(
        Command::new(binary).arg("--verify-ui"),
        Duration::from_secs(45),
    )?;
    output(
        Command::new(binary).arg("--verify-media"),
        Duration::from_secs(60),
    )?;
    Ok(())
}
#[cfg(windows)]
pub fn wait_owner(pid: u32, expected: &Path) -> Result<()> {
    wait_owner_ready(pid, expected, || Ok(()))
}
#[cfg(windows)]
pub fn wait_owner_ready(
    pid: u32,
    expected: &Path,
    ready: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0},
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    };
    // Open a stable process handle and verify its image before waiting. PID
    // recycling therefore cannot make us wait for or terminate another process.
    unsafe {
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if process.is_null() {
            return if GetLastError() == ERROR_INVALID_PARAMETER {
                ready()
            } else {
                Err(Error::new("process", "Cannot open updater owner process"))
            };
        }
        let result = (|| {
            let mut buffer = vec![0u16; 32768];
            let mut size = buffer.len() as u32;
            if QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size) == 0 {
                return Err(Error::new("process", "Cannot verify owner process image"));
            }
            let actual =
                std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
            if actual.canonicalize()? != expected.canonicalize()? {
                return Err(Error::new(
                    "process",
                    "Owner PID belongs to a different binary",
                ));
            }
            ready()?;
            if WaitForSingleObject(process, 120_000) != WAIT_OBJECT_0 {
                return Err(Error::new(
                    "busy",
                    "OrbitChat did not exit; installation was preserved",
                ));
            }
            Ok(())
        })();
        CloseHandle(process);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renderer_choice_survives_restart_without_accepting_other_commands() {
        for mode in ["gpu", "software"] {
            let args = vec!["--renderer".to_string(), mode.to_string()];
            let mut command = Command::new("owned-native-fixture");
            command.args(restart_arguments(&args).unwrap());
            assert_eq!(
                command
                    .get_args()
                    .map(|arg| arg.to_str().unwrap())
                    .collect::<Vec<_>>(),
                vec!["--renderer", mode]
            );
        }
        assert!(restart_arguments(&[]).is_ok());
        assert!(restart_arguments(&["--verify-api".into(), "outside".into()]).is_err());
    }
    fn fixture(root: &Path) -> std::path::PathBuf {
        let source = root.join("fixture.rs");
        std::fs::write(&source,r#"
fn main(){
 let args:Vec<_>=std::env::args().collect();let root=std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
 match args.get(1).map(String::as_str){
  Some("--build-info")=>println!("{{\"name\":\"OrbitChat\",\"runtime\":\"Rust\",\"version\":\"0.2.0\",\"javascript_runtime\":false}}"),
  Some("--verify-ui")=>{},
  Some("--verify-media")=>if root.join("fail-media").exists(){std::process::exit(9)},
  Some("--sleep")=>std::thread::sleep(std::time::Duration::from_secs(5)),
  Some("--flood")=>{for _ in 0..64{print!("{}","x".repeat(4096));}},
  _=>std::process::exit(8)
 }
}
"#).unwrap();
        let binary = root.join(if cfg!(windows) {
            "fixture.exe"
        } else {
            "fixture"
        });
        output(
            Command::new("rustc")
                .arg("--edition=2024")
                .arg(&source)
                .arg("-o")
                .arg(&binary),
            Duration::from_secs(60),
        )
        .unwrap();
        binary
    }
    #[test]
    fn real_native_child_identity_startup_failure_and_timeout() {
        let temp = tempfile::tempdir().unwrap();
        let binary = fixture(temp.path());
        health(&binary, &"0.2.0".parse().unwrap()).unwrap();
        assert!(health(&binary, &"0.3.0".parse().unwrap()).is_err());
        assert_eq!(
            output(Command::new(&binary).arg("--flood"), Duration::from_secs(3))
                .unwrap_err()
                .code,
            "process"
        );
        std::fs::write(temp.path().join("fail-media"), b"owned failure flag").unwrap();
        assert!(health(&binary, &"0.2.0".parse().unwrap()).is_err());
        let started = Instant::now();
        assert_eq!(
            output(
                Command::new(&binary).arg("--sleep"),
                Duration::from_millis(100)
            )
            .unwrap_err()
            .code,
            "timeout"
        );
        assert!(started.elapsed() < Duration::from_secs(3));
        #[cfg(windows)]
        {
            let mut command = Command::new(&binary);
            command.arg("--sleep");
            hidden(&mut command);
            let mut child = command.spawn().unwrap();
            let wrong = temp.path().join("wrong.exe");
            std::fs::write(&wrong, b"different image").unwrap();
            assert!(wait_owner(child.id(), &wrong).is_err());
            assert!(child.try_wait().unwrap().is_none());
            let mut acknowledged = false;
            wait_owner_ready(child.id(), &binary, || {
                acknowledged = true;
                child.kill().unwrap();
                Ok(())
            })
            .unwrap();
            assert!(acknowledged);
            child.wait().unwrap();
        }
    }
}
