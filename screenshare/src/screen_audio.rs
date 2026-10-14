//! Consented system playback capture, separate from the call microphone.
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub struct Capture {
    pub samples: mpsc::Receiver<Vec<i16>>,
    pub done: tokio::sync::oneshot::Receiver<()>,
}

pub async fn start(stop: CancellationToken) -> Result<Capture, String> {
    let (tx, samples) = mpsc::channel(4);
    let (ready, started) = tokio::sync::oneshot::channel();
    let (finished, done) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        platform::capture(stop, tx, ready);
        let _ = finished.send(());
    });
    started.await.map_err(|_| "Screen audio capture stopped during startup.".to_string())??;
    Ok(Capture { samples, done })
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{mem::ManuallyDrop, sync::mpsc as sync, time::Duration};
    use windows::{core::*, Win32::{Media::Audio::*, System::{Com::{*, StructuredStorage::*}, Variant::VT_BLOB}}};

    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Completion(sync::SyncSender<()>);
    impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
        fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
            let _ = self.0.try_send(()); Ok(())
        }
    }
    struct Com;
    impl Drop for Com { fn drop(&mut self) { unsafe { CoUninitialize() } } }
    struct Running(IAudioClient);
    impl Drop for Running { fn drop(&mut self) { let _ = unsafe { self.0.Stop() }; } }

    unsafe fn open() -> windows::core::Result<IAudioClient> {
        let mut activation = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: std::process::id(), ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            }},
        };
        // Borrowed BLOB: never ask PropVariantClear to free this stack allocation.
        let params = ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
            vt: VT_BLOB, Anonymous: PROPVARIANT_0_0_0 { blob: BLOB {
                cbSize: std::mem::size_of_val(&activation) as u32,
                pBlobData: (&mut activation as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast(),
            }}, ..Default::default()
        })}});
        let (tx, rx) = sync::sync_channel(1);
        let callback: IActivateAudioInterfaceCompletionHandler = Completion(tx).into();
        let operation = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*params), &callback)?;
        rx.recv_timeout(Duration::from_secs(5)).map_err(|_| Error::from_hresult(HRESULT(0x800705B4u32 as i32)))?;
        let mut result = HRESULT(0); let mut interface = None;
        operation.GetActivateResult(&mut result, &mut interface)?; result.ok()?;
        let client: IAudioClient = interface.ok_or_else(|| Error::from_hresult(HRESULT(0x80004005u32 as i32)))?.cast()?;
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 48000, nAvgBytesPerSec: 192000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 200000, 0, &format, None)?;
        client.Start()?;
        Ok(client)
    }
    pub fn capture(stop: CancellationToken, tx: mpsc::Sender<Vec<i16>>, ready: tokio::sync::oneshot::Sender<std::result::Result<(), String>>) {
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.is_err() {
            let _ = ready.send(Err("Could not initialize screen audio capture.".into())); return;
        }
        let _com = Com;
        let opened = unsafe { open() };
        let client = match opened {
            Ok(client) => client,
            Err(error) => { let _ = ready.send(Err(format!("System audio capture unavailable ({:08x}); Windows build 20348 or newer is required.", error.code().0))); return; }
        };
        let running = Running(client);
        let capture: IAudioCaptureClient = match unsafe { running.0.GetService() } {
            Ok(value) => value, Err(_) => { let _ = ready.send(Err("System audio capture could not open its buffer.".into())); return; }
        };
        let _ = ready.send(Ok(()));
        while !stop.is_cancelled() && !tx.is_closed() {
            let result = unsafe { (|| -> windows::core::Result<()> {
                while capture.GetNextPacketSize()? > 0 {
                    let mut ptr = std::ptr::null_mut(); let mut frames = 0; let mut flags = 0;
                    capture.GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
                    let pcm = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || ptr.is_null() { vec![0; frames as usize * 2] }
                        else { std::slice::from_raw_parts(ptr.cast::<i16>(), frames as usize * 2).to_vec() };
                    capture.ReleaseBuffer(frames)?;
                    // Never queue seconds of stale audio when the encoder is busy.
                    let _ = tx.try_send(pcm);
                } Ok(())
            })() };
            if result.is_err() { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::{io::Read, process::Stdio};
    pub fn capture(stop: CancellationToken, tx: mpsc::Sender<Vec<i16>>, ready: tokio::sync::oneshot::Sender<std::result::Result<(), String>>) {
        let sink = crate::process::command("pactl").arg("get-default-sink").output().ok()
            .filter(|v| v.status.success()).and_then(|v| String::from_utf8(v.stdout).ok()).map(|v| v.trim().to_owned());
        let Some(sink) = sink.filter(|s| !s.is_empty()) else { let _ = ready.send(Err("Screen audio requires a PulseAudio/PipeWire output monitor.".into())); return; };
        let child = crate::process::command("ffmpeg").args(["-nostdin","-v","error","-f","pulse","-fragment_size","3840","-i"])
            .arg(format!("{sink}.monitor")).args(["-ac","2","-ar","48000","-f","s16le","pipe:1"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let mut child = match child { Ok(v) => v, Err(_) => { let _ = ready.send(Err("Could not start system playback capture.".into())); return; } };
        let mut stdout = child.stdout.take().unwrap();
        let (completed, done) = std::sync::mpsc::channel();
        let writer = tx.clone();
        std::thread::spawn(move || { let mut bytes = [0;1920]; while stdout.read_exact(&mut bytes).is_ok() {
            let pcm = bytes.chunks_exact(2).map(|v| i16::from_le_bytes([v[0],v[1]])).collect();
            if writer.is_closed() { break; } let _ = writer.try_send(pcm);
        } let _ = completed.send(()); });
        let _ = ready.send(Ok(()));
        while !stop.is_cancelled() && !tx.is_closed() && done.try_recv().is_err() { std::thread::sleep(std::time::Duration::from_millis(10)); }
        let _ = child.kill(); let _ = child.wait();
    }
}
