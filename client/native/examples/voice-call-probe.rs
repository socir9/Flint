//! Operator-owned, two-process synthetic call acceptance. JSON grants arrive on
//! stdin and are never printed. The production capture/mix path uses fake devices.
use futures_util::StreamExt;
use libwebrtc::audio_stream::native::{NativeAudioStream, NativeAudioStreamOptions};
use livekit::{Room, RoomEvent, RoomOptions, options::TrackPublishOptions, track::*};
use orbitchat::{media::audio::CallAudio, preferences::Preferences};
use serde_json::{Value, json};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio_util::sync::CancellationToken;

async fn barrier(room: &Room, peer: &AtomicUsize, phase: usize) -> Result<(), &'static str> {
    room.local_participant()
        .publish_data(livekit::DataPacket {
            payload: vec![phase as u8],
            topic: Some("orbit-synthetic-voice".into()),
            reliable: true,
            ..Default::default()
        })
        .await
        .map_err(|_| "Synthetic phase signaling failed")?;
    tokio::time::timeout(Duration::from_secs(12), async {
        while peer.load(Ordering::SeqCst) < phase {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .map_err(|_| "Synthetic peer barrier timed out")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    std::io::stdin().take(16_384).read_to_string(&mut input)?;
    let config: Value = serde_json::from_str(&input)?;
    let room_name = config["room"].as_str().ok_or("Missing owned room")?;
    if !room_name.starts_with("orbit-synthetic-") {
        return Err("Only an owned synthetic room is allowed".into());
    }
    let url = config["server_url"]
        .as_str()
        .ok_or("Missing signaling endpoint")?;
    let endpoint = url::Url::parse(url)?;
    if !(endpoint.scheme() == "wss"
        || endpoint.scheme() == "ws"
            && matches!(endpoint.host_str(), Some("localhost" | "127.0.0.1")))
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.query().is_some()
        || endpoint.fragment().is_some()
    {
        return Err("Synthetic signaling needs TLS or owned loopback".into());
    }
    let token = config["token"].as_str().ok_or("Missing owned grant")?;
    let mut options = RoomOptions::default();
    options.join_retries = 0;
    options.connect_timeout = Duration::from_secs(15);
    let (room, mut events) = Room::connect(url, token, options)
        .await
        .map_err(|_| "Synthetic call connection failed")?;
    if room.name() != room_name {
        room.close().await.ok();
        return Err("Wrong owned room".into());
    }
    let audio = CallAudio::new(
        &Preferences {
            noise_suppression: false,
            ..Default::default()
        },
        true,
    )?;
    let output = audio.remote.clone();
    let received = Arc::new(AtomicU64::new(0));
    let count = received.clone();
    let peer_phase = Arc::new(AtomicUsize::new(0));
    let phase = peer_phase.clone();
    let stop = CancellationToken::new();
    let cancel = stop.clone();
    let receive = tokio::spawn(async move {
        let mut streams = tokio::task::JoinSet::new();
        while let Some(event) =
            tokio::select! { _=cancel.cancelled()=>None, value=events.recv()=>value }
        {
            match event {
                RoomEvent::DataReceived { payload, topic, .. }
                    if topic.as_deref() == Some("orbit-synthetic-voice") && payload.len() == 1 =>
                {
                    phase.fetch_max(payload[0] as usize, Ordering::SeqCst);
                }
                RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Audio(track),
                    publication,
                    ..
                } => {
                    let output = output.clone();
                    let count = count.clone();
                    let stop = cancel.clone();
                    let id = publication.sid().to_string();
                    streams.spawn(async move {
                        let mut stream = NativeAudioStream::with_options(
                            track.rtc_track(),
                            48_000,
                            1,
                            NativeAudioStreamOptions {
                                queue_size_frames: Some(10),
                            },
                        );
                        while let Some(frame) =
                            tokio::select! {_=stop.cancelled()=>None,frame=stream.next()=>frame}
                        {
                            count.fetch_add(
                                frame
                                    .data
                                    .iter()
                                    .filter(|sample| sample.unsigned_abs() > 100)
                                    .count() as u64,
                                Ordering::SeqCst,
                            );
                            output.push(&id, &frame.data);
                        }
                        stream.close();
                    });
                }
                _ => {}
            }
        }
        streams.shutdown().await;
    });
    let track = LocalAudioTrack::create_audio_track(
        "owned-native-capture",
        libwebrtc::prelude::RtcAudioSource::Native(audio.source.clone()),
    );
    room.local_participant()
        .publish_track(
            LocalTrack::Audio(track.clone()),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                ..Default::default()
            },
        )
        .await
        .map_err(|_| "Synthetic publish failed")?;
    audio.mute(false)?;
    tokio::time::timeout(Duration::from_secs(15), async {
        while room.remote_participants().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .map_err(|_| "No synthetic peer joined")?;
    // Both have a publication before phase messages, avoiding a lost initial
    // data-channel packet when the second native process is still connecting.
    tokio::time::sleep(Duration::from_millis(600)).await;
    barrier(&room, &peer_phase, 1).await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let initial = received.load(Ordering::SeqCst);
    if initial < 4_800 {
        return Err("Peer received no actual nonzero PCM".into());
    }
    track.mute();
    audio.mute(true)?;
    barrier(&room, &peer_phase, 2).await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let muted = received.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(700)).await;
    if received.load(Ordering::SeqCst) != muted {
        return Err("Muted peer transmitted audible PCM".into());
    }
    barrier(&room, &peer_phase, 3).await?;
    audio.mute(false)?;
    track.unmute();
    barrier(&room, &peer_phase, 4).await?;
    tokio::time::timeout(Duration::from_secs(5), async {
        while received.load(Ordering::SeqCst) < muted + 4_800 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .map_err(|_| "Unmute did not restore PCM")?;
    for _ in 0..40 {
        track.mute();
        audio.mute(true)?;
        audio.mute(false)?;
        track.unmute();
    }
    audio.select_device("input", "")?;
    audio.mute(false)?;
    audio.select_device("output", "")?;
    barrier(&room, &peer_phase, 5).await?;
    let switched = received.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(700)).await;
    if received.load(Ordering::SeqCst) <= switched || audio.error().is_some() {
        return Err("Synthetic device replacement stopped PCM".into());
    }
    let metrics = audio.capture_metrics();
    if metrics.samples == 0 || metrics.nonzero_samples == 0 || metrics.delivered_frames == 0 {
        return Err("No capture evidence".into());
    }
    barrier(&room, &peer_phase, 6).await?;
    track.mute();
    audio.mute(true)?;
    stop.cancel();
    tokio::time::timeout(Duration::from_secs(5), room.close())
        .await
        .map_err(|_| "Synthetic leave timed out")?
        .map_err(|_| "Synthetic leave failed")?;
    tokio::time::timeout(Duration::from_secs(2), receive)
        .await
        .map_err(|_| "Synthetic receiver did not stop")??;
    println!(
        "{}",
        json!({"result":"PASS","platform":std::env::consts::OS,"physical_devices":false,
        "received_nonzero_samples":received.load(Ordering::SeqCst),"captured_samples":metrics.samples,
        "captured_nonzero_samples":metrics.nonzero_samples,"delivered_frames":metrics.delivered_frames,
        "mute_unmute":true,"rapid_mute_cycles":40,"synthetic_input_output_replacement":true,"leave":true})
    );
    Ok(())
}
