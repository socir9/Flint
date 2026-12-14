use super::{policy::*, *};
use std::{
    collections::HashMap,
    mem::ManuallyDrop,
    sync::mpsc as sync,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::*,
        System::{
            Com::{StructuredStorage::*, *},
            Diagnostics::ToolHelp::*,
            Variant::VT_BLOB,
        },
    },
};
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Completion(sync::SyncSender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
    fn ActivateCompleted(
        &self,
        _: Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        let _ = self.0.try_send(());
        Ok(())
    }
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Input {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    pending: StreamPcm,
}
impl Drop for Input {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
struct Activation {
    operation: IActivateAudioInterfaceAsyncOperation,
    completed: sync::Receiver<()>,
    started: Instant,
}

unsafe fn activate(pid: u32) -> windows::core::Result<Activation> {
    let mut activation = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // Borrowed stack BLOB must never be freed by PropVariantClear.
    let params = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: std::mem::size_of_val(&activation) as u32,
                        pBlobData: (&mut activation as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = sync::sync_channel(1);
    let callback: IActivateAudioInterfaceCompletionHandler = Completion(tx).into();
    let operation = ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&*params),
        &callback,
    )?;
    Ok(Activation {
        operation,
        completed: rx,
        started: Instant::now(),
    })
}

unsafe fn open(operation: &IActivateAudioInterfaceAsyncOperation) -> windows::core::Result<Input> {
    let mut result = HRESULT(0);
    let mut interface = None;
    operation.GetActivateResult(&mut result, &mut interface)?;
    result.ok()?;
    let client: IAudioClient = interface
        .ok_or_else(|| Error::from_hresult(HRESULT(0x80004005u32 as i32)))?
        .cast()?;
    let format = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: 2,
        nSamplesPerSec: 48000,
        nAvgBytesPerSec: 192000,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
        600_000, // 60 ms of WASAPI capacity, drained every 10 ms.
        0,
        &format,
        None,
    )?;
    let capture = client.GetService()?;
    client.Start()?;
    Ok(Input {
        client,
        capture,
        pending: StreamPcm::default(),
    })
}
unsafe fn processes() -> windows::core::Result<HashMap<u32, Process>> {
    let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
    let mut entries = HashMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut next = Process32FirstW(snapshot, &mut entry);
    while next.is_ok() {
        let end = entry
            .szExeFile
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(entry.szExeFile.len());
        entries.insert(
            entry.th32ProcessID,
            Process {
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..end]),
            },
        );
        next = Process32NextW(snapshot, &mut entry);
    }
    let _ = CloseHandle(snapshot);
    Ok(entries)
}
unsafe fn streams() -> windows::core::Result<Vec<u32>> {
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut owners = Vec::new();
    for i in 0..devices.GetCount()? {
        let device = devices.Item(i)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for j in 0..sessions.GetCount()? {
            let session = sessions.GetSession(j)?;
            if session.GetState()? != AudioSessionStateActive {
                continue;
            }
            let session: IAudioSessionControl2 = session.cast()?;
            if let Ok(pid) = session.GetProcessId() {
                if pid != 0 {
                    owners.push(pid);
                }
            }
        }
    }
    Ok(roots(&owners, std::process::id(), &processes()?))
}
impl Input {
    unsafe fn read(&mut self) -> windows::core::Result<()> {
        while self.capture.GetNextPacketSize()? > 0 {
            let mut ptr = std::ptr::null_mut();
            let mut frames = 0;
            let mut flags = 0;
            self.capture
                .GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || ptr.is_null() {
                self.pending
                    .samples
                    .extend(std::iter::repeat_n(0, frames as usize * 2));
            } else {
                self.pending.samples.extend(std::slice::from_raw_parts(
                    ptr.cast::<i16>(),
                    frames as usize * 2,
                ));
            }
            self.capture.ReleaseBuffer(frames)?;
        }
        Ok(())
    }
}
pub fn capture(
    stop: CancellationToken,
    tx: mpsc::Sender<Vec<i16>>,
    ready: tokio::sync::oneshot::Sender<std::result::Result<(), String>>,
) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.is_err() {
        let _ = ready.send(Err("Could not initialize application audio capture.".into()));
        return;
    }
    let _com = Com;
    // Verify process-loopback support without capturing a private process.
    // An include-tree for this worker is only used as an activation probe and
    // dropped immediately; its buffer is never read or forwarded.
    let probe = unsafe { activate(std::process::id()) }.and_then(|activation| {
        activation
            .completed
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| Error::from_hresult(HRESULT(0x800705B4u32 as i32)))?;
        unsafe { open(&activation.operation) }
    });
    if probe.is_err() {
        let _ = ready.send(Err(
            "Application audio capture requires Windows build20348 or newer.".into(),
        ));
        return;
    }
    drop(probe);
    let mut wanted = match unsafe { streams() } {
        Ok(v) => v,
        Err(_) => {
            let _ = ready.send(Err("Could not enumerate application audio sessions.".into()));
            return;
        }
    };
    // Enumerating every endpoint, session and process can take longer than a
    // mixer tick. Only process IDs cross threads. All audio clients and pending
    // activations stay on the original COM thread.
    const REFRESH: Duration = Duration::from_millis(200);
    let (updates, sessions) = sync::sync_channel(1);
    let shutdown = stop.clone();
    std::thread::spawn(move || {
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.is_err() {
            return;
        }
        let _com = Com;
        while !shutdown.is_cancelled() {
            std::thread::sleep(REFRESH);
            if shutdown.is_cancelled() {
                break;
            }
            let started = Instant::now();
            let current = unsafe { streams() }.unwrap_or_default();
            if updates.send((started, current)).is_err() {
                break;
            }
        }
    });
    let mut inputs: HashMap<u32, Input> = HashMap::new();
    let mut opening: HashMap<u32, Activation> = HashMap::new();
    let mut last_scan = Instant::now();
    let mut refresh_inputs = true;
    let _ = ready.send(Ok(()));
    let mut clock = MixClock::new(Instant::now());
    while !stop.is_cancelled() && !tx.is_closed() {
        match sessions.try_recv() {
            Ok((started, current)) => {
                wanted = current;
                last_scan = started;
                refresh_inputs = true;
            }
            Err(sync::TryRecvError::Disconnected) => return,
            Err(sync::TryRecvError::Empty) => {}
        }
        // Never keep capturing an old allowlist if discovery hangs.
        if last_scan.elapsed() >= REFRESH * 2 {
            wanted.clear();
        }
        inputs.retain(|id, _| wanted.contains(id));
        opening.retain(|id, _| wanted.contains(id));
        if refresh_inputs {
            refresh_inputs = false;
            for &pid in &wanted {
                if !inputs.contains_key(&pid) && !opening.contains_key(&pid) {
                    if let Ok(activation) = unsafe { activate(pid) } {
                        opening.insert(pid, activation);
                    }
                }
            }
        }
        opening.retain(|&pid, activation| match activation.completed.try_recv() {
            Ok(()) => {
                if let Ok(input) = unsafe { open(&activation.operation) } {
                    inputs.insert(pid, input);
                }
                false
            }
            Err(sync::TryRecvError::Empty) => activation.started.elapsed() < Duration::from_secs(2),
            Err(sync::TryRecvError::Disconnected) => false,
        });
        inputs.retain(|_, input| unsafe { input.read() }.is_ok());
        let _ = tx.try_send(mix(inputs.values_mut().filter_map(|v| v.pending.ready())));
        std::thread::sleep(clock.advance(Instant::now()));
    }
}
