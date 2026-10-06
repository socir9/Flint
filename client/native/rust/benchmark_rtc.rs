//! Owned benchmark peers reuse the production RTC and capture implementations.
//! The measured client and remote publisher are separate native processes.
use orbitchat::{
    media::{Frame, rtc::Call, video::Publisher},
    network::models::MediaToken,
};
use serde_json::json;
use std::{
    io::{Read, Write},
    path::Path,
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio_util::sync::CancellationToken;
pub struct Session {
    pub audio: Arc<AtomicUsize>,
    pub frames: Arc<AtomicUsize>,
    pub distinct: Arc<Mutex<std::collections::HashSet<Vec<u8>>>>,
    pub latest: Arc<Mutex<Option<Frame>>>,
    stop: CancellationToken,
    worker: Option<std::thread::JoinHandle<Result<(), String>>>,
}
impl Session {
    pub fn start(token: MediaToken, video: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let endpoint = url::Url::parse(&token.server_url)?;
        if !matches!(endpoint.host(),Some(url::Host::Ipv4(ip))if ip.is_loopback()) {
            return Err("RTC benchmark requires owned loopback LiveKit".into());
        }
        let frames = Arc::new(AtomicUsize::new(0));
        let latest = Arc::new(Mutex::new(None));
        let distinct = Arc::new(Mutex::new(std::collections::HashSet::new()));
        let (count, slot, hashes) = (frames.clone(), latest.clone(), distinct.clone());
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        let (ready, receiver) = std::sync::mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("owned-benchmark-rtc".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_stack_size(8 * 1024 * 1024)
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?;
                runtime.block_on(async move {
                    use libwebrtc::{audio_source::native::NativeAudioSource, prelude::*};
                    use livekit::{
                        options::TrackPublishOptions,
                        track::{LocalAudioTrack, LocalTrack, TrackSource},
                    };
                    let call = Call::join(
                        token,
                        false,
                        Arc::new(move |frame| {
                            if frame.validate() {
                                count.fetch_add(1, Ordering::SeqCst);
                                if let Ok(mut hashes) = hashes.lock()
                                    && hashes.len() < 64
                                {
                                    use sha2::{Digest, Sha256};
                                    hashes.insert(Sha256::digest(&frame.rgba).to_vec());
                                }
                                *slot.lock().unwrap() = Some(frame);
                            }
                        }),
                    )
                    .await?;
                    let source =
                        NativeAudioSource::new(AudioSourceOptions::default(), 48000, 1, 100);
                    let track = LocalAudioTrack::create_audio_track(
                        "owned-benchmark-PCM",
                        RtcAudioSource::Native(source.clone()),
                    );
                    call.room
                        .local_participant()
                        .publish_track(
                            LocalTrack::Audio(track),
                            TrackPublishOptions {
                                source: TrackSource::Microphone,
                                ..Default::default()
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                    let publisher = if video {
                        Some(
                            Publisher::camera(call.room.clone(), true, None, Arc::new(|_| {}))
                                .await?,
                        )
                    } else {
                        None
                    };
                    ready
                        .send(call.received_audio_samples.clone())
                        .map_err(|_| "Benchmark owner disappeared")?;
                    let mut tick = 0usize;
                    let mut timer = tokio::time::interval(Duration::from_millis(10));
                    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                    loop {
                        tokio::select! {_=cancel.cancelled()=>break,_=timer.tick()=>{}}
                        let samples = (0..480)
                            .map(|i| {
                                (((tick * 480 + i) as f64 * 440. * std::f64::consts::TAU / 48000.)
                                    .sin()
                                    * 6000.) as i16
                            })
                            .collect::<Vec<_>>();
                        tick += 1;
                        source
                            .capture_frame(&AudioFrame {
                                data: samples.into(),
                                sample_rate: 48000,
                                num_channels: 1,
                                samples_per_channel: 480,
                            })
                            .await
                            .map_err(|e| e.to_string())?;
                    }
                    if let Some(publisher) = publisher {
                        publisher.close().await;
                    }
                    call.close().await
                })
            })?;
        let audio = match receiver.recv_timeout(Duration::from_secs(30)) {
            Ok(audio) => audio,
            Err(_) => {
                stop.cancel();
                let error = worker
                    .join()
                    .ok()
                    .and_then(Result::err)
                    .unwrap_or_else(|| "Owned RTC peer failed to start".into());
                return Err(error.into());
            }
        };
        Ok(Self {
            audio,
            frames,
            distinct,
            latest,
            stop,
            worker: Some(worker),
        })
    }
    pub fn close(mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.stop.cancel();
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| "RTC benchmark worker panicked")??;
        }
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub struct Remote {
    child: Child,
    _config: tempfile::NamedTempFile,
}
impl Remote {
    pub fn start(token: MediaToken, video: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let mut config = tempfile::NamedTempFile::new()?;
        serde_json::to_writer(
            &mut config,
            &json!({"owned_benchmark":true,"video":video,"token":{"server_url":token.server_url,"participant_token":token.participant_token,"room_name":token.room_name,"resource_id":token.resource_id,"resource_type":token.resource_type,"publish_sources":token.publish_sources}}),
        )?;
        config.flush()?;
        let mut command = std::process::Command::new(std::env::current_exe()?);
        command
            .arg("--benchmark-peer")
            .arg(config.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        Ok(Self {
            child: command.spawn()?,
            _config: config,
        })
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if self.child.try_wait().ok().flatten().is_some() {
                break;
            }
            if std::time::Instant::now() >= deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
pub fn peer(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    if value["owned_benchmark"] != true {
        return Err("Owned peer configuration required".into());
    }
    let session = Session::start(
        serde_json::from_value(value["token"].clone())?,
        value["video"] == true,
    )?;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut byte = [0];
        let _ = std::io::stdin().read(&mut byte);
        let _ = sender.send(());
    });
    let _ = receiver.recv_timeout(Duration::from_secs(120));
    session.close()
}
