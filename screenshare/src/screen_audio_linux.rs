use super::{policy::*, *};
use std::{
    collections::{HashMap, VecDeque},
    io::Read,
    process::{Child, Stdio},
    time::{Duration, Instant},
};
fn processes() -> HashMap<u32, Process> {
    let mut result = HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let Some((_, tail)) = stat.rsplit_once(')') else {
                continue;
            };
            let Some(parent) = tail.split_whitespace().nth(1).and_then(|v| v.parse().ok()) else {
                continue;
            };
            let name = std::fs::read_link(entry.path().join("exe"))
                .ok()
                .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
                .or_else(|| {
                    std::fs::read_to_string(entry.path().join("comm"))
                        .ok()
                        .map(|s| s.trim().into())
                });
            if let Some(name) = name {
                result.insert(pid, Process { parent, name });
            }
        }
    }
    result
}
fn streams() -> Result<HashMap<u32, (u32, u32)>, String> {
    let output = crate::process::command("pactl")
        .args(["-f", "json", "list", "sink-inputs"])
        .output()
        .map_err(|_| "Screen audio requires pactl and parec (libpulse).")?;
    if !output.status.success() {
        return Err("Could not enumerate application audio. Check PulseAudio/PipeWire.".into());
    }
    let entries: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid application audio list.")?;
    let processes = processes();
    let own = std::process::id();
    let mut streams = HashMap::new();
    for entry in entries
        .as_array()
        .ok_or("Invalid application audio list.")?
    {
        let props = &entry["properties"];
        let Some(pid) = props["application.process.id"]
            .as_str()
            .and_then(|v| v.parse().ok())
        else {
            continue;
        };
        if private_app(props["application.process.binary"].as_str().unwrap_or(""))
            || private_app(props["application.name"].as_str().unwrap_or(""))
            || excluded(pid, own, &processes)
        {
            continue;
        }
        if let (Some(index), Some(sink)) = (entry["index"].as_u64(), entry["sink"].as_u64()) {
            streams.insert(index as u32, (pid, sink as u32));
        }
    }
    Ok(streams)
}
struct Input {
    identity: (u32, u32),
    child: Child,
    receiver: std::sync::mpsc::Receiver<Vec<i16>>,
    pending: VecDeque<i16>,
}
impl Drop for Input {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Input {
    fn new(index: u32, identity: (u32, u32)) -> Result<Self, String> {
        let output = crate::process::command("pactl")
            .args(["-f", "json", "list", "sinks"])
            .output()
            .map_err(|_| "Could not list audio outputs.")?;
        let sinks: serde_json::Value =
            serde_json::from_slice(&output.stdout).map_err(|_| "Could not list audio outputs.")?;
        let name = sinks
            .as_array()
            .into_iter()
            .flatten()
            .find(|v| v["index"].as_u64() == Some(identity.1 as u64))
            .and_then(|v| {
                v["monitor_source_name"]
                    .as_str()
                    .or_else(|| v["monitor_source"].as_str())
            })
            .ok_or("Application audio monitor unavailable.")?;
        let mut child = crate::process::command("parec")
            .args([
                "--raw",
                "--format=s16le",
                "--rate=48000",
                "--channels=2",
                "--latency-msec=20",
                "--process-time-msec=10",
            ])
            .arg(format!("--monitor-stream={index}"))
            .arg(format!("--device={name}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Screen audio requires parec (libpulse).")?;
        let mut stdout = child.stdout.take().unwrap();
        let (tx, receiver) = std::sync::mpsc::sync_channel(4);
        std::thread::spawn(move || {
            let mut bytes = vec![0; SAMPLES * 2];
            while stdout.read_exact(&mut bytes).is_ok() {
                let pcm = bytes
                    .chunks_exact(2)
                    .map(|v| i16::from_le_bytes([v[0], v[1]]))
                    .collect();
                match tx.try_send(pcm) {
                    Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
                    _ => {}
                }
            }
        });
        Ok(Self {
            identity,
            child,
            receiver,
            pending: VecDeque::new(),
        })
    }
}
pub fn capture(
    stop: CancellationToken,
    tx: mpsc::Sender<Vec<i16>>,
    ready: tokio::sync::oneshot::Sender<Result<(), String>>,
) {
    if !crate::process::command("parec")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let _ = ready.send(Err("Screen audio requires parec (libpulse).".into()));
        return;
    }
    let mut next = match streams() {
        Ok(v) => v,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let mut inputs: HashMap<u32, Input> = HashMap::new();
    let _ = ready.send(Ok(()));

    let (update_tx, update_rx) = std::sync::mpsc::channel();
    let (gone_tx, gone_rx) = std::sync::mpsc::channel();
    {
        let worker_stop = stop.clone();
        std::thread::spawn(move || {
            let mut known = std::collections::HashMap::new();
            let mut failures = 0;
            while !worker_stop.is_cancelled() {
                let started = Instant::now();
                while let Ok(id) = gone_rx.try_recv() {
                    known.remove(&id);
                }
                let current = match streams() {
                    Ok(current) => {
                        failures = 0;
                        current
                    }
                    Err(error) => {
                        failures += 1;
                        known.clear();
                        // Stop sharing after bounded retries. Empty updates
                        // pause audio immediately; no stale/private inputs or
                        // healthy-looking silent stream survive the failure.
                        if failures >= 3 {
                            let _ = update_tx.send(Err(error));
                            break;
                        }
                        if update_tx.send(Ok((HashMap::new(), Vec::new()))).is_err() {
                            break;
                        }
                        std::thread::sleep(
                            Duration::from_millis(200).saturating_sub(started.elapsed()),
                        );
                        continue;
                    }
                };
                known.retain(|id, identity| current.get(id) == Some(identity));
                let mut added = Vec::new();
                for (&index, &identity) in &current {
                    if !known.contains_key(&index) {
                        if let Ok(input) = Input::new(index, identity) {
                            known.insert(index, identity);
                            added.push((index, input));
                        }
                    }
                }
                if update_tx.send(Ok((current, added))).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200).saturating_sub(started.elapsed()));
            }
        });
    }
    while !stop.is_cancelled() && !tx.is_closed() {
        let tick = Instant::now();
        loop {
            match update_rx.try_recv() {
                Ok(Ok((current, added))) => {
                    next = current;
                    for (index, input) in added {
                        inputs.insert(index, input);
                    }
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        inputs.retain(|id, input| {
            let keep = next.get(id) == Some(&input.identity)
                && input.child.try_wait().is_ok_and(|v| v.is_none());
            if !keep {
                let _ = gone_tx.send(*id);
            }
            keep
        });
        for input in inputs.values_mut() {
            while let Ok(pcm) = input.receiver.try_recv() {
                input.pending.extend(pcm);
            }
        }
        let _ = tx.try_send(mix(inputs.values_mut().map(|i| &mut i.pending)));
        std::thread::sleep(Duration::from_millis(10).saturating_sub(tick.elapsed()));
    }
}
