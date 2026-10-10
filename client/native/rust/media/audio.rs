//! Application-owned PCM path. Never enables WebRTC's platform ADM: doing so
//! would render remote audio twice and bypass the application's output gain.
use super::processing::CaptureProcessor;
use gstreamer::{self as gst, prelude::*};
use gstreamer_app as app;
use libwebrtc::{audio_source::native::NativeAudioSource, prelude::*};
use std::time::{Duration, Instant};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const TICK: usize = 480;
const MAX_SAMPLES: usize = TICK * 10;
const MAX_DEVICE_SAMPLES: usize = 48_000;
// Bound application queue age independently of packet count. NetEq continues
// to own its adaptive network jitter buffer; this only drops stale decoded PCM.
const MAX_PCM_AGE: Duration = Duration::from_millis(100);

/// The UI can close PCM without a device/track lock or Tokio context. Only a
/// controller decision derived under this short lock can reopen it. No native
/// device or SDK operation runs while this lock is held.
pub struct TransmissionGate {
    closed: AtomicBool,
    revision: AtomicU64,
    decision: Mutex<()>,
}
impl Default for TransmissionGate {
    fn default() -> Self {
        Self {
            closed: AtomicBool::new(true),
            revision: AtomicU64::new(0),
            decision: Mutex::new(()),
        }
    }
}
impl TransmissionGate {
    pub fn new(closed: bool) -> Arc<Self> {
        Arc::new(Self {
            closed: AtomicBool::new(closed),
            ..Default::default()
        })
    }
    pub fn close(&self) {
        let _guard = self
            .decision
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        self.closed.store(true, Ordering::SeqCst);
        self.revision.fetch_add(1, Ordering::SeqCst);
    }
    pub fn refresh(&self, derive: impl FnOnce() -> bool) -> bool {
        let _guard = self
            .decision
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let closed = derive();
        if closed != self.closed.load(Ordering::SeqCst) {
            self.revision.fetch_add(1, Ordering::SeqCst);
        }
        self.closed.store(closed, Ordering::SeqCst);
        closed
    }
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
    fn revision(&self) -> u64 {
        self.revision.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Default)]
pub struct CaptureMetrics {
    pub samples: u64,
    pub nonzero_samples: u64,
    pub delivered_frames: u64,
    pub level: f32,
}

#[derive(Default)]
struct CaptureCounters {
    samples: AtomicU64,
    nonzero_samples: AtomicU64,
    delivered_frames: AtomicU64,
    level: AtomicU32,
}

#[derive(Clone)]
pub struct DeviceChoice {
    pub id: String,
    pub name: String,
}

fn element(name: &str) -> Result<gst::Element, String> {
    gst::ElementFactory::make(name)
        .build()
        .map_err(|_| format!("Required audio plugin is unavailable: {name}"))
}
fn class(kind: &str) -> Result<&'static str, String> {
    match kind {
        "input" => Ok("Audio/Source"),
        "output" => Ok("Audio/Sink"),
        "camera" => Ok("Video/Source"),
        _ => Err("Invalid device kind".into()),
    }
}
fn device_metadata_matches(
    kind: &str,
    device_class: &str,
    properties: Option<&gst::StructureRef>,
) -> bool {
    let Ok(required) = class(kind) else {
        return false;
    };
    if !required
        .split('/')
        .all(|part| device_class.split('/').any(|value| value == part))
    {
        return false;
    }
    if kind != "input" {
        return true;
    }
    // WASAPI publishes render-loopback endpoints as Audio/Source with the
    // speakers' display name. PulseAudio publishes output monitors as sources
    // too. Neither is a microphone; display-name heuristics cannot distinguish
    // these from valid headset/virtual capture devices.
    !properties.is_some_and(|properties| {
        properties
            .get::<bool>("wasapi2.device.loopback")
            .unwrap_or(false)
            || properties
                .get::<bool>("wasapi.device.loopback")
                .unwrap_or(false)
            || properties
                .get::<String>("device.class")
                .is_ok_and(|value| value == "monitor")
    })
}
fn device_id(device: &gst::Device, kind: &str) -> Option<String> {
    let props = device.properties();
    if !device_metadata_matches(kind, &device.device_class(), props.as_deref()) {
        return None;
    }
    // Ask the provider to construct its configured element without changing
    // state. This gives us the exact backend ID used for later capture/playout
    // (including PulseAudio names), never a WebRTC ADM ordinal.
    let configured = device.create_element(None).ok();
    let factory = configured
        .as_ref()
        .and_then(|element| element.factory())
        .map(|factory| factory.name().to_string())
        .unwrap_or_default();
    if let Some(element) = configured.as_ref() {
        if kind == "input" {
            // Also check the element produced by older/custom providers that
            // do not expose loopback metadata on their GstDevice.
            if element.find_property("loopback").is_some_and(|spec| {
                spec.value_type() == bool::static_type()
                    && element
                        .property_value("loopback")
                        .get::<bool>()
                        .unwrap_or(false)
            }) {
                return None;
            }
            if factory == "pulsesrc"
                && element
                    .property_value("device")
                    .get::<String>()
                    .is_ok_and(|value| value.ends_with(".monitor"))
            {
                return None;
            }
        }
        for key in ["device-path", "device"] {
            if let Some(spec) = element.find_property(key)
                && spec.value_type() == String::static_type()
                && let Ok(value) = element.property_value(key).get::<String>()
                && !value.is_empty()
            {
                return Some(format!("gst:{kind}:{factory}:{key}:{value}"));
            }
        }
    }
    let props = props?;
    for key in [
        "device.path",
        "device.id",
        "device.strid",
        "device.serial",
        "object.path",
        "node.name",
        "device.string",
    ] {
        if let Ok(value) = props.get::<String>(key)
            && !value.is_empty()
        {
            return Some(format!("gst:{kind}:{factory}:{key}:{value}"));
        }
    }
    None
}
fn devices(kind: &str) -> Result<Vec<(DeviceChoice, gst::Device)>, String> {
    super::pipeline::initialize()?;
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(class(kind)?), None);
    monitor.start().map_err(|_| "Device enumeration failed")?;
    let result = monitor
        .devices()
        .into_iter()
        .filter_map(|device| {
            let id = device_id(&device, kind)?;
            Some((
                DeviceChoice {
                    id,
                    name: device.display_name().to_string(),
                },
                device,
            ))
        })
        .collect();
    monitor.stop();
    Ok(result)
}
pub fn list_devices(kind: &str) -> Result<Vec<DeviceChoice>, String> {
    let mut list = devices(kind)?
        .into_iter()
        .map(|(choice, _)| choice)
        .collect::<Vec<_>>();
    list.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    list.dedup_by(|a, b| a.id == b.id);
    Ok(list)
}
pub fn validate_device(kind: &str, id: &str) -> Result<(), String> {
    class(kind)?;
    if id.is_empty() {
        return Ok(());
    }
    if !id.starts_with(&format!("gst:{kind}:")) {
        return Err(
            "Saved device uses an unavailable backend. Refresh and choose an available device or System default in settings".into(),
        );
    }
    if devices(kind)?.iter().any(|(choice, _)| choice.id == id) {
        Ok(())
    } else {
        Err("Selected device is no longer available. Choose an available device or System default in settings".into())
    }
}
pub fn device_element(kind: &str, id: Option<&str>) -> Result<gst::Element, String> {
    if let Some(id) = id.filter(|value| !value.is_empty()) {
        if !id.starts_with(&format!("gst:{kind}:")) {
            return Err(
                "Saved device uses an unavailable backend. Refresh and choose an available device or System default in settings"
                    .into(),
            );
        }
        let (_, device) = devices(kind)?
            .into_iter()
            .find(|(choice, _)| choice.id == id)
            .ok_or("Selected device is no longer available. Choose an available device or System default in settings")?;
        return device
            .create_element(None)
            .map_err(|_| "Selected device cannot be opened".into());
    }
    element(match kind {
        "input" => {
            if cfg!(windows) {
                "wasapi2src"
            } else {
                "pulsesrc"
            }
        }
        "output" => {
            if cfg!(windows) {
                "wasapi2sink"
            } else {
                "pulsesink"
            }
        }
        "camera" => {
            if cfg!(windows) {
                "mfvideosrc"
            } else {
                "v4l2src"
            }
        }
        _ => return Err("Invalid device kind".into()),
    })
}
fn caps() -> gst::Caps {
    gst::Caps::builder("audio/x-raw")
        .field("format", "S16LE")
        .field("layout", "interleaved")
        .field("rate", 48000i32)
        .field("channels", 1i32)
        .build()
}
pub(super) fn configure_latency(element: &gst::Element, buffer_us: i64) {
    for (name, value) in [("buffer-time", buffer_us), ("latency-time", 10_000i64)] {
        if let Some(spec) = element.find_property(name)
            && spec.value_type() == i64::static_type()
        {
            element.set_property(name, value);
        }
    }
}
struct Pipe(gst::Pipeline);
impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}
struct Output {
    pipe: Pipe,
    source: app::AppSrc,
}
impl Output {
    fn new(id: Option<&str>, synthetic: bool) -> Result<Self, String> {
        let pipe = Pipe(gst::Pipeline::new());
        let source = app::AppSrc::builder()
            .caps(&caps())
            .is_live(true)
            .format(gst::Format::Time)
            .do_timestamp(true)
            .max_bytes((MAX_SAMPLES * 2) as u64)
            .block(false)
            .build();
        source.set_leaky_type(app::AppLeakyType::Downstream);
        let convert = element("audioconvert")?;
        let resample = element("audioresample")?;
        let sink = if synthetic {
            element("fakesink")?
        } else {
            device_element("output", id)?
        };
        configure_latency(&sink, 30_000);
        let elements = [source.upcast_ref(), &convert, &resample, &sink];
        pipe.0
            .add_many(elements)
            .map_err(|_| "Could not build call playback")?;
        gst::Element::link_many(elements).map_err(|_| "Could not link call playback")?;
        pipe.0
            .set_state(gst::State::Playing)
            .map_err(|_| "Call output is unavailable")?;
        Ok(Self { pipe, source })
    }
    fn push(&self, samples: &[i16]) -> Result<(), String> {
        let bytes = samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect::<Vec<_>>();
        let mut buffer = gst::Buffer::from_mut_slice(bytes);
        buffer
            .get_mut()
            .unwrap()
            .set_duration(gst::ClockTime::from_mseconds(10));
        self.source
            .push_buffer(buffer)
            .map(|_| ())
            .map_err(|_| "Call audio playback failed".into())
    }
}
struct InputPacket {
    generation: u64,
    captured_at: Instant,
    pcm: Vec<i16>,
    privacy_revision: u64,
}
fn input(
    id: Option<&str>,
    sender: mpsc::Sender<InputPacket>,
    generation: Arc<AtomicU64>,
    synthetic: bool,
    privacy: Arc<TransmissionGate>,
) -> Result<Pipe, String> {
    let pipe = Pipe(gst::Pipeline::new());
    let source = if synthetic {
        let source = element("audiotestsrc")?;
        source.set_property("is-live", true);
        source.set_property("samplesperbuffer", TICK as i32);
        // Different platforms use independent diagnostic tones so a two-peer
        // synthetic call does not mistake an identical far-end tone for echo.
        source.set_property("freq", if cfg!(windows) { 330.0f64 } else { 550.0f64 });
        source
    } else {
        device_element("input", id)?
    };
    configure_latency(&source, 20_000);
    let convert = element("audioconvert")?;
    let resample = element("audioresample")?;
    let sink = app::AppSink::builder()
        .caps(&caps())
        .max_buffers(2)
        .drop(true)
        .sync(false)
        .build();
    sink.set_callbacks(
        app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let packet_generation = generation.load(Ordering::SeqCst);
                let privacy_revision = privacy.revision();
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if privacy.is_closed() {
                    return Ok(gst::FlowSuccess::Ok);
                }
                let data = sample
                    .buffer()
                    .ok_or(gst::FlowError::Error)?
                    .map_readable()
                    .map_err(|_| gst::FlowError::Error)?;
                if data.len() > MAX_DEVICE_SAMPLES * 2 || data.len() % 2 != 0 {
                    return Err(gst::FlowError::Error);
                }
                // Audio devices are not required to deliver 10 ms buffers.
                // Keep a bounded recent tail and let the worker split it into
                // the exact S16LE / mono / 48 kHz WebRTC frame contract.
                let data = &data[data.len().saturating_sub(MAX_SAMPLES * 2)..];
                let pcm = data
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|v| i16::from_le_bytes(*v))
                    .collect();
                if privacy.is_closed() || privacy.revision() != privacy_revision {
                    return Ok(gst::FlowSuccess::Ok);
                }
                let _ = sender.try_send(InputPacket {
                    generation: packet_generation,
                    captured_at: Instant::now(),
                    pcm,
                    privacy_revision,
                });
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    let elements = [&source, &convert, &resample, sink.upcast_ref()];
    pipe.0
        .add_many(elements)
        .map_err(|_| "Could not build microphone input")?;
    gst::Element::link_many(elements).map_err(|_| "Could not link microphone input")?;
    Ok(pipe)
}

fn gain(samples: &mut [i16], value: f32) {
    for sample in samples {
        *sample = (*sample as f32 * value)
            .round()
            .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    }
}
fn append_bounded(queue: &mut VecDeque<i16>, data: &[i16]) {
    for sample in data {
        if queue.len() == MAX_SAMPLES {
            queue.pop_front();
        }
        queue.push_back(*sample);
    }
}
#[derive(Clone, Default)]
struct RemoteQueue {
    packets: VecDeque<(Instant, VecDeque<i16>)>,
    samples: usize,
}
impl RemoteQueue {
    fn append(&mut self, at: Instant, data: Vec<i16>) {
        if data.is_empty() {
            return;
        }
        self.samples += data.len();
        self.packets.push_back((at, data.into()));
        while self.samples > MAX_SAMPLES {
            self.pop();
        }
    }
    fn expire(&mut self, now: Instant) {
        while self
            .packets
            .front()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) > MAX_PCM_AGE)
        {
            self.samples -= self.packets.pop_front().unwrap().1.len();
        }
    }
    fn pop(&mut self) -> Option<i16> {
        let sample = self.packets.front_mut()?.1.pop_front()?;
        self.samples -= 1;
        if self
            .packets
            .front()
            .is_some_and(|(_, data)| data.is_empty())
        {
            self.packets.pop_front();
        }
        Some(sample)
    }
}
fn mix(queues: &mut HashMap<String, RemoteQueue>, volume: f32) -> Vec<i16> {
    let now = Instant::now();
    for queue in queues.values_mut() {
        queue.expire(now);
    }
    (0..TICK)
        .map(|_| {
            let value: i32 = queues
                .values_mut()
                .map(|queue| i32::from(queue.pop().unwrap_or(0)))
                .sum();
            (value as f32 * volume)
                .round()
                .clamp(i16::MIN as f32, i16::MAX as f32) as i16
        })
        .collect()
}
enum RemotePcm {
    Samples(String, Instant, Vec<i16>),
    Remove(String),
}
#[derive(Clone)]
pub struct RemoteInput(mpsc::Sender<RemotePcm>);
impl RemoteInput {
    pub fn push(&self, id: &str, samples: &[i16]) {
        if samples.len() <= MAX_SAMPLES {
            let _ = self.0.try_send(RemotePcm::Samples(
                id.into(),
                Instant::now(),
                samples.to_vec(),
            ));
        }
    }
    pub async fn remove(&self, id: String) {
        let _ = self.0.send(RemotePcm::Remove(id)).await;
    }
}
pub struct CallAudio {
    input: Mutex<Pipe>,
    output: Arc<Mutex<Output>>,
    input_sender: mpsc::Sender<InputPacket>,
    pub source: NativeAudioSource,
    pub remote: RemoteInput,
    muted: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    input_gain: Arc<AtomicU32>,
    output_gain: Arc<AtomicU32>,
    noise_suppression: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    stop: CancellationToken,
    worker: tokio::task::JoinHandle<()>,
    synthetic: bool,
    counters: Arc<CaptureCounters>,
    privacy: Arc<TransmissionGate>,
}
impl CallAudio {
    pub fn new(
        preferences: &crate::preferences::Preferences,
        synthetic: bool,
    ) -> Result<Self, String> {
        Self::new_controlled(preferences, synthetic, TransmissionGate::new(false))
    }
    pub fn new_controlled(
        preferences: &crate::preferences::Preferences,
        synthetic: bool,
        privacy: Arc<TransmissionGate>,
    ) -> Result<Self, String> {
        super::pipeline::initialize()?;
        // GStreamer already paces capture and we submit exact 10 ms frames.
        // A second SDK timer/queue adds 20-40 ms and stalls the shared mixer
        // while its completion callback is awaited. Direct mode is documented
        // for this exact frame contract, without changing device/jitter buffers.
        let source = NativeAudioSource::new(
            AudioSourceOptions {
                echo_cancellation: false,
                noise_suppression: false,
                auto_gain_control: false,
            },
            48000,
            1,
            0,
        );
        let (sender, mut captured) = mpsc::channel::<InputPacket>(4);
        let (remote_sender, mut remote_receiver) = mpsc::channel::<RemotePcm>(32);
        let generation = Arc::new(AtomicU64::new(0));
        let muted = Arc::new(AtomicBool::new(true));
        let input = Mutex::new(input(
            preferences.input_device.as_deref(),
            sender.clone(),
            generation.clone(),
            synthetic,
            privacy.clone(),
        )?);
        let output = Arc::new(Mutex::new(Output::new(
            preferences.output_device.as_deref(),
            synthetic,
        )?));
        let input_gain = Arc::new(AtomicU32::new(preferences.input_volume.to_bits()));
        let output_gain = Arc::new(AtomicU32::new(preferences.output_volume.to_bits()));
        let noise_suppression = Arc::new(AtomicBool::new(preferences.noise_suppression));
        let noise_setting = noise_suppression.clone();
        let counters = Arc::new(CaptureCounters::default());
        let capture_counters = counters.clone();
        let worker_privacy = privacy.clone();
        let error = Arc::new(Mutex::new(None));
        let stop = CancellationToken::new();
        let (
            stop_worker,
            input_volume,
            output_volume,
            output_worker,
            mic_source,
            gate,
            stamp,
            failure,
        ) = (
            stop.clone(),
            input_gain.clone(),
            output_gain.clone(),
            output.clone(),
            source.clone(),
            muted.clone(),
            generation.clone(),
            error.clone(),
        );
        let worker = tokio::spawn(async move {
            let mut processor = CaptureProcessor::new(noise_setting.load(Ordering::Relaxed), true);
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(10));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut queues = HashMap::<String, RemoteQueue>::new();
            let mut pending = VecDeque::new();
            let mut pending_generation = 0;
            let mut pending_privacy_revision = 0;
            let mut pending_at: Option<Instant> = None;
            let result: Result<(), String> = async {
                loop { processor.configure(noise_setting.load(Ordering::Relaxed)); tokio::select! {
                    biased;
                    _ = stop_worker.cancelled() => break,
                    _ = tick.tick() => {
                        // Acquire a possibly switching output before selecting
                        // samples, so lock wait cannot make a mixed frame stale.
                        let output=output_worker.lock().map_err(|_| "Call output lock unavailable")?;
                        let pcm = mix(&mut queues, f32::from_bits(output_volume.load(Ordering::Relaxed)));
                        output.push(&pcm)?;drop(output);
                        // Reference is the mixed, clipped, volume-adjusted PCM
                        // actually submitted to the sole application output.
                        let mut reference = pcm;
                        processor.reverse(&mut reference)?;
                    },
                    Some(value) = remote_receiver.recv() => match value {
                        RemotePcm::Samples(id, at, data) => { if at.elapsed() <= MAX_PCM_AGE && (queues.contains_key(&id) || queues.len() < 16) { queues.entry(id).or_default().append(at,data); } },
                        RemotePcm::Remove(id) => { queues.remove(&id); },
                    },
                    Some(InputPacket { generation: packet_generation, captured_at, pcm: data, privacy_revision }) = captured.recv() => {
                        capture_counters.samples.fetch_add(data.len() as u64, Ordering::Relaxed);
                        capture_counters.nonzero_samples.fetch_add(data.iter().filter(|value| **value != 0).count() as u64, Ordering::Relaxed);
                        if gate.load(Ordering::SeqCst) || worker_privacy.is_closed() || privacy_revision!=worker_privacy.revision() || packet_generation != stamp.load(Ordering::SeqCst) || captured_at.elapsed() > MAX_PCM_AGE { capture_counters.level.store(0, Ordering::Relaxed); pending.clear();pending_at=None; continue; }
                        if pending_generation != packet_generation || pending_privacy_revision!=privacy_revision || pending_at.is_some_and(|at|at.elapsed()>MAX_PCM_AGE) { pending.clear(); pending_generation = packet_generation;pending_privacy_revision=privacy_revision; }
                        if pending.is_empty(){pending_at=Some(captured_at);}
                        append_bounded(&mut pending, &data);
                        while pending.len() >= TICK {
                            if captured_at.elapsed()>MAX_PCM_AGE || pending_at.is_some_and(|at|at.elapsed()>MAX_PCM_AGE){pending.clear();pending_at=None;break;}
                            let mut pcm = pending.drain(..TICK).collect::<Vec<_>>();
                            processor.process_frame(&mut pcm)?;
                            gain(&mut pcm, f32::from_bits(input_volume.load(Ordering::Relaxed)));
                            let rms = (pcm.iter().map(|sample| (*sample as f64 / 32768.).powi(2)).sum::<f64>() / TICK as f64).sqrt() as f32;
                            capture_counters.level.store(rms.to_bits(), Ordering::Relaxed);
                            if gate.load(Ordering::SeqCst) || worker_privacy.is_closed() || privacy_revision!=worker_privacy.revision() || packet_generation != stamp.load(Ordering::SeqCst) || captured_at.elapsed()>MAX_PCM_AGE || pending_at.is_some_and(|at|at.elapsed()>MAX_PCM_AGE) { pending.clear();pending_at=None;break; }
                            let frame = AudioFrame { data: pcm.into(), sample_rate: 48000, num_channels: 1, samples_per_channel: TICK as u32 };
                            tokio::select! { _ = stop_worker.cancelled() => return Ok(()), result = mic_source.capture_frame(&frame) => { result.map_err(|_| "Microphone PCM delivery failed")?; } }
                            pending_at=if pending.is_empty(){None}else{Some(captured_at)};
                            if capture_counters.delivered_frames.fetch_add(1, Ordering::Relaxed) == 0 {
                                crate::diagnostics::record("microphone_pcm", &[("sample_rate", crate::diagnostics::Value::Count(48_000)), ("channels", crate::diagnostics::Value::Count(1)), ("frame_samples", crate::diagnostics::Value::Count(TICK as u64)), ("synthetic", crate::diagnostics::Value::Bool(synthetic))]);
                            }
                        }
                    }
                }}
                Ok(())
            }.await;
            if let Err(message) = result {
                gate.store(true, Ordering::SeqCst);
                if let Ok(mut error) = failure.lock() {
                    *error = Some(message);
                }
            }
        });
        Ok(Self {
            input,
            output,
            input_sender: sender,
            source,
            remote: RemoteInput(remote_sender),
            muted,
            generation,
            input_gain,
            output_gain,
            noise_suppression,
            error,
            stop,
            worker,
            synthetic,
            counters,
            privacy,
        })
    }
    pub fn mute(&self, muted: bool) -> Result<(), String> {
        if !muted && self.worker.is_finished() {
            return Err("Call audio stopped after an error; rejoin the call".into());
        }
        if !muted && !self.muted.load(Ordering::SeqCst) {
            return Ok(());
        }
        self.muted.store(true, Ordering::SeqCst);
        self.counters.level.store(0, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.source.clear_buffer();
        // Muting gates transmission immediately. Keep an already-open capture
        // pipeline alive to avoid repeated native device teardown races and
        // renegotiation. Leave and device replacement still close it fully.
        if !muted {
            self.input.lock().map_err(|_| "Microphone unavailable")?.0
                .set_state(gst::State::Playing)
                .map_err(|_| "Microphone permission or device failed. Check the system microphone privacy settings and selected input.")?;
        }
        self.muted.store(muted, Ordering::SeqCst);
        Ok(())
    }
    pub fn volumes(&self, input: f32, output: f32) -> Result<(), String> {
        if ![input, output]
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
        {
            return Err("Invalid audio gain".into());
        }
        self.input_gain.store(input.to_bits(), Ordering::Relaxed);
        self.output_gain.store(output.to_bits(), Ordering::Relaxed);
        Ok(())
    }
    pub fn noise_suppression(&self, enabled: bool) {
        self.noise_suppression.store(enabled, Ordering::Relaxed);
    }
    pub fn select_device(&self, kind: &str, id: &str) -> Result<(), String> {
        validate_device(kind, id)?;
        match kind {
            "input" => {
                // A replacement remains stopped until the controller reasserts
                // its latest manual-mute/PTT state.
                self.mute(true)?;
                *self.input.lock().map_err(|_| "Microphone unavailable")? = input(
                    Some(id),
                    self.input_sender.clone(),
                    self.generation.clone(),
                    self.synthetic,
                    self.privacy.clone(),
                )?;
            }
            "output" => {
                *self.output.lock().map_err(|_| "Output unavailable")? =
                    Output::new(Some(id), self.synthetic)?;
            }
            _ => return Err("Invalid device kind".into()),
        }
        Ok(())
    }
    pub fn error(&self) -> Option<String> {
        if let Some(error) = self.error.lock().ok().and_then(|mut error| error.take()) {
            return Some(error);
        }
        let failed = |pipeline: &gst::Pipeline| {
            pipeline
                .bus()
                .and_then(|bus| bus.pop_filtered(&[gst::MessageType::Error]))
                .is_some()
        };
        if self.input.lock().ok().is_some_and(|input| failed(&input.0))
            || self
                .output
                .lock()
                .ok()
                .is_some_and(|output| failed(&output.pipe.0))
        {
            Some("Call audio device failed; select an available device and rejoin".into())
        } else {
            None
        }
    }
    pub fn capture_metrics(&self) -> CaptureMetrics {
        CaptureMetrics {
            samples: self.counters.samples.load(Ordering::Relaxed),
            nonzero_samples: self.counters.nonzero_samples.load(Ordering::Relaxed),
            delivered_frames: self.counters.delivered_frames.load(Ordering::Relaxed),
            level: if self.muted.load(Ordering::SeqCst) || self.privacy.is_closed() {
                0.
            } else {
                f32::from_bits(self.counters.level.load(Ordering::Relaxed))
            },
        }
    }
}
impl Drop for CallAudio {
    fn drop(&mut self) {
        self.muted.store(true, Ordering::SeqCst);
        self.stop.cancel();
        self.worker.abort();
        self.source.clear_buffer();
        if let Ok(input) = self.input.lock() {
            let _ = input.0.set_state(gst::State::Null);
        }
        if let Ok(output) = self.output.lock() {
            let _ = output.pipe.0.set_state(gst::State::Null);
        }
    }
}

#[cfg(test)]
#[path = "voice_latency_tests.rs"]
mod latency_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;
    use libwebrtc::audio_stream::native::NativeAudioStream;

    #[tokio::test]
    async fn capture_accepts_large_device_packets_and_delivers_nonzero_native_pcm() {
        let audio = CallAudio::new(&crate::preferences::Preferences::default(), true).unwrap();
        // A legitimate 200 ms source packet must be reframed, not turn the
        // entire input pipeline into GST_FLOW_ERROR. No physical device opens.
        for source in audio
            .input
            .lock()
            .unwrap()
            .0
            .iterate_sources()
            .into_iter()
            .flatten()
        {
            if source.find_property("samplesperbuffer").is_some() {
                source.set_property("samplesperbuffer", 9_600i32);
            }
        }
        let track = livekit::track::LocalAudioTrack::create_audio_track(
            "owned-capture-regression",
            RtcAudioSource::Native(audio.source.clone()),
        );
        let mut stream = NativeAudioStream::new(track.rtc_track(), 48_000, 1);
        audio.mute(false).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let frame = stream.next().await.unwrap();
                if frame.data.iter().any(|value| value.unsigned_abs() > 100) {
                    assert_eq!(
                        (
                            frame.sample_rate,
                            frame.num_channels,
                            frame.samples_per_channel
                        ),
                        (48_000, 1, 480)
                    );
                    break;
                }
                assert!(
                    audio.error().is_none(),
                    "Device-sized PCM packet killed capture"
                );
            }
        })
        .await
        .expect("Nonzero PCM never reached the actual native track");
        stream.close();
    }

    #[tokio::test]
    async fn mute_keeps_initialized_capture_without_device_teardown() {
        let audio = CallAudio::new(&crate::preferences::Preferences::default(), true).unwrap();
        audio.mute(false).unwrap();
        let pipeline = audio.input.lock().unwrap().0.clone();
        let _ = pipeline.state(gst::ClockTime::from_seconds(1));
        audio.mute(true).unwrap();
        assert!(audio.muted.load(Ordering::SeqCst));
        assert_eq!(
            pipeline.current_state(),
            gst::State::Playing,
            "Mute should gate PCM without closing/reopening native input"
        );
        for _ in 0..40 {
            audio.mute(false).unwrap();
            audio.mute(true).unwrap();
        }
        assert!(audio.error().is_none());
        drop(audio);
        assert_eq!(pipeline.current_state(), gst::State::Null);
    }

    #[tokio::test]
    async fn accepted_remote_pcm_is_not_replayed_after_a_mixer_stall() {
        let audio = CallAudio::new(&crate::preferences::Preferences::default(), true).unwrap();
        let (sender, mut observed) = mpsc::channel(64);
        let pad = audio
            .output
            .lock()
            .unwrap()
            .source
            .static_pad("src")
            .unwrap();
        let probe = pad
            .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data
                    && let Ok(data) = buffer.map_readable()
                    && data.len() >= 2
                {
                    let _ = sender.try_send(i16::from_le_bytes([data[0], data[1]]));
                }
                gst::PadProbeReturn::Ok
            })
            .unwrap();
        for _ in 0..3 {
            tokio::time::timeout(Duration::from_secs(2), observed.recv())
                .await
                .unwrap()
                .unwrap();
        }
        audio.remote.push("remote", &[1000; MAX_SAMPLES]);
        tokio::time::timeout(Duration::from_secs(2), async {
            while observed.recv().await.unwrap() != 1000 {}
        })
        .await
        .unwrap();
        // The first output proves the channel packet has already entered the
        // mixer's sample deque; the remaining 90 ms must expire during a stall.
        std::thread::sleep(Duration::from_millis(150));
        while observed.try_recv().is_ok() {}
        let next = tokio::time::timeout(Duration::from_secs(2), observed.recv())
            .await
            .unwrap()
            .unwrap();
        pad.remove_probe(probe);
        assert_eq!(
            next, 0,
            "Mixer replayed PCM accepted before the scheduling stall"
        );
    }

    #[tokio::test]
    async fn remote_backlog_discards_stale_pcm_after_scheduler_stall() {
        let audio = CallAudio::new(&crate::preferences::Preferences::default(), true).unwrap();
        let (sender, mut observed) = mpsc::channel(32);
        let pad = audio
            .output
            .lock()
            .unwrap()
            .source
            .static_pad("src")
            .unwrap();
        let probe = pad
            .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data
                    && let Ok(bytes) = buffer.map_readable()
                {
                    let nonzero = bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|v| i16::from_le_bytes(*v))
                        .find(|v| *v != 0);
                    if let Some(sample) = nonzero {
                        let _ = sender.try_send(sample);
                    }
                }
                gst::PadProbeReturn::Ok
            })
            .unwrap();
        audio.remote.push("remote", &[1_000; TICK]);
        // This current-thread test models a scheduling pause deterministically.
        std::thread::sleep(std::time::Duration::from_millis(150));
        audio.remote.push("remote", &[2_000; TICK]);
        let value = tokio::time::timeout(std::time::Duration::from_secs(2), observed.recv())
            .await
            .unwrap()
            .unwrap();
        pad.remove_probe(probe);
        assert_eq!(
            value, 2_000,
            "Playback replayed old buffered speech after a stall"
        );
    }
    #[tokio::test]
    async fn changing_noise_reduction_never_opens_a_muted_microphone() {
        let audio = CallAudio::new(&crate::preferences::Preferences::default(), true).unwrap();
        for setting in [false, true, false] {
            audio.noise_suppression(setting);
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            assert_eq!(audio.noise_suppression.load(Ordering::Relaxed), setting);
            assert!(audio.muted.load(Ordering::SeqCst));
            assert_eq!(
                audio.input.lock().unwrap().0.current_state(),
                gst::State::Null
            );
            assert!(audio.error().is_none());
        }
    }
    mod endpoint {
        use gstreamer::{self as gst, glib, subclass::prelude::*};

        #[derive(Default)]
        pub struct Endpoint;

        #[gst::glib::object_subclass]
        impl ObjectSubclass for Endpoint {
            const NAME: &'static str = "OrbitChatSyntheticAudioEndpoint";
            type Type = super::Endpoint;
            type ParentType = gst::Device;
        }
        impl ObjectImpl for Endpoint {}
        impl GstObjectImpl for Endpoint {}
        impl DeviceImpl for Endpoint {
            fn create_element(&self, _: Option<&str>) -> Result<gst::Element, gst::LoggableError> {
                Ok(gst::ElementFactory::make("identity").build().unwrap())
            }
        }
    }
    gst::glib::wrapper! {
        pub struct Endpoint(ObjectSubclass<endpoint::Endpoint>) @extends gst::Device, gst::Object;
    }

    fn endpoint(class: &str, properties: &gst::Structure) -> gst::Device {
        gst::glib::Object::builder::<Endpoint>()
            // A valid headset mic may include "Speakers" in its friendly name.
            .property("display-name", "Speakers and microphone headset")
            .property("device-class", class)
            .property("caps", gst::Caps::new_any())
            .property("properties", properties)
            .build()
            .upcast()
    }

    #[test]
    fn microphone_choices_reject_render_loopbacks_by_provider_metadata() {
        super::super::pipeline::initialize().unwrap();
        let microphone = gst::Structure::builder("wasapi2-proplist")
            .field("wasapi2.device.loopback", false)
            .field("device.id", "capture-endpoint")
            .build();
        let speaker_loopback = gst::Structure::builder("wasapi2-proplist")
            .field("wasapi2.device.loopback", true)
            .field("device.id", "render-endpoint")
            .build();
        let pulse_monitor = gst::Structure::builder("pulse-proplist")
            .field("device.class", "monitor")
            .field("device.id", "pulse-monitor")
            .build();
        let capture = endpoint("Audio/Source", &microphone);
        let loopback = endpoint("Audio/Source", &speaker_loopback);
        let monitor = endpoint("Audio/Source", &pulse_monitor);
        let render = endpoint("Audio/Sink", &microphone);
        assert_eq!(
            device_id(&capture, "input").as_deref(),
            Some("gst:input:identity:device.id:capture-endpoint")
        );
        assert!(device_id(&loopback, "input").is_none());
        assert!(device_id(&monitor, "input").is_none());
        assert!(device_id(&render, "input").is_none());
        assert!(device_id(&capture, "output").is_none());
        assert!(device_id(&render, "output").is_some());
        assert!(device_metadata_matches("output", "Audio/Sink", None));
        assert!(device_metadata_matches("camera", "Video/Source", None));
        assert!(!device_metadata_matches("input", "Video/Source", None));
        // Class components are not required to have the provider's usual order.
        assert!(device_metadata_matches("input", "Source/Audio", None));
    }

    #[test]
    fn mismatched_and_legacy_device_ids_are_rejected_without_enumerating_hardware() {
        assert!(validate_device("input", "webrtc-adm-id").is_err());
        assert!(validate_device("input", "gst:output:wasapi2sink:device:test").is_err());
        assert!(device_element("camera", Some("unavailable-camera")).is_err());
        assert!(validate_device("input", "").is_ok());
        assert!(validate_device("invalid", "").is_err());
    }
    #[test]
    fn pcm_gain_clips_and_zero_mutes_both_signs() {
        let mut pcm = [20000, -20000, 1000, -1000];
        gain(&mut pcm, 2.0);
        assert_eq!(pcm, [32767, -32768, 2000, -2000]);
        gain(&mut pcm, 0.0);
        assert_eq!(pcm, [0; 4]);
    }
    #[test]
    fn mixer_bounds_backlog_and_applies_gain_after_summing() {
        let mut queue = RemoteQueue::default();
        queue.append(Instant::now(), vec![20000; MAX_SAMPLES + 10]);
        assert_eq!(queue.samples, MAX_SAMPLES);
        let mut queues = HashMap::from([("a".into(), queue.clone()), ("b".into(), queue)]);
        assert_eq!(mix(&mut queues, 0.5), vec![20000; TICK]);
        assert_eq!(mix(&mut queues, 0.0), vec![0; TICK]);
    }
    #[tokio::test]
    async fn synthetic_remote_pcm_reaches_only_owned_output_with_configured_gain() {
        let audio = CallAudio::new(
            &crate::preferences::Preferences {
                output_volume: 0.25,
                ..Default::default()
            },
            true,
        )
        .unwrap();
        let (sender, mut observed) = mpsc::channel(32);
        let pad = audio
            .output
            .lock()
            .unwrap()
            .source
            .static_pad("src")
            .unwrap();
        let probe = pad
            .add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(gst::PadProbeData::Buffer(buffer)) = &info.data
                    && let Ok(data) = buffer.map_readable()
                {
                    let samples = data
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|v| i16::from_le_bytes(*v))
                        .collect::<Vec<_>>();
                    let _ = sender.try_send(samples);
                }
                gst::PadProbeReturn::Ok
            })
            .unwrap();
        audio.remote.push("remote-a", &vec![8000; MAX_SAMPLES]);
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                let frame = observed.recv().await.unwrap();
                if frame.iter().any(|v| *v != 0) {
                    assert!(frame.iter().all(|v| *v == 2000));
                    break;
                }
            }
        })
        .await
        .unwrap();
        audio.volumes(1.0, 0.0).unwrap();
        while observed.try_recv().is_ok() {}
        audio.remote.push("remote-a", &vec![8000; MAX_SAMPLES]);
        // Allow the one buffer that was already in flight at the gain change.
        for _ in 0..2 {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(1), observed.recv())
                .await
                .unwrap();
        }
        let silent = tokio::time::timeout(std::time::Duration::from_secs(1), observed.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(silent.iter().all(|v| *v == 0));
        assert!(audio.volumes(f32::NAN, 1.0).is_err());
        pad.remove_probe(probe);
        let pipeline = audio.output.lock().unwrap().pipe.0.clone();
        drop(audio);
        assert_eq!(pipeline.current_state(), gst::State::Null);
    }
}
