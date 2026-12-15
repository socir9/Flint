//! Pace screencopy requests, before the compositor reads back any pixels.
//! A filter on wf-recorder's output only reduces work downstream of that copy.
use super::{connect, dma, Displays};
use std::{
    fs::File,
    io::Write,
    net::Shutdown,
    os::{
        fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
        unix::{fs::FileExt, net::UnixStream},
    },
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer::WlBuffer,
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
    },
    Connection, Dispatch, EventQueue, QueueHandle, WEnum,
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{Event, Flags, ZwlrScreencopyFrameV1 as CopyFrame},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Manager,
};

delegate_noop!(Displays: ignore Manager);
delegate_noop!(Displays: ignore WlShm);
delegate_noop!(Displays: ignore WlShmPool);
delegate_noop!(Displays: ignore WlBuffer);

#[derive(Default)]
pub(super) struct Frame {
    layout: Option<(Format, u32, u32, u32)>,
    dma_layout: Option<(u32, u32, u32)>,
    described: bool,
    ready: bool,
    failed: bool,
    inverted: bool,
}

impl Dispatch<CopyFrame, ()> for Displays {
    fn event(
        state: &mut Self,
        _: &CopyFrame,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => {
                state.frame.layout = Some((format, width, height, stride));
            }
            Event::Buffer { .. } => state.frame.failed = true,
            Event::LinuxDmabuf {
                format,
                width,
                height,
            } => state.frame.dma_layout = Some((format, width, height)),
            Event::BufferDone => state.frame.described = true,
            Event::Flags {
                flags: WEnum::Value(flags),
            } => state.frame.inverted = flags.contains(Flags::YInvert),
            Event::Ready { .. } => state.frame.ready = true,
            Event::Failed => state.frame.failed = true,
            _ => {}
        }
    }
}

pub(crate) struct Worker {
    stop: mpsc::Sender<()>,
    writer: UnixStream,
    task: Option<thread::JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Wake the timer, the Wayland poll and any blocked FFmpeg write.
        let _ = self.stop.send(());
        let _ = self.writer.shutdown(Shutdown::Both);
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}

// This queue owns its connection. Watch the FFmpeg socket for hangup as
// well so cancellation never needs to interrupt a Wayland protocol read.
fn dispatch(
    queue: &mut EventQueue<Displays>,
    state: &mut Displays,
    stream: &UnixStream,
) -> Option<()> {
    dispatch_for(queue, state, stream.as_raw_fd(), Duration::from_secs(8))
}

pub(super) fn dispatch_for(
    queue: &mut EventQueue<Displays>,
    state: &mut Displays,
    cancel_fd: i32,
    timeout: Duration,
) -> Option<()> {
    queue.flush().ok()?;
    if let Some(read) = queue.prepare_read() {
        let mut fds = [
            libc::pollfd {
                fd: queue.as_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: cancel_fd, // poll ignores -1 during initial import
                events: 0,
                revents: 0,
            },
        ];
        // SAFETY: both descriptors and the two pollfd entries live through poll.
        let result = unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout.as_millis().max(1) as i32) };
        if result < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            return Some(());
        }
        if result <= 0 || fds[1].revents != 0 || fds[0].revents & libc::POLLIN == 0 {
            return None;
        }
        read.read().ok()?;
    }
    queue.dispatch_pending(state).ok()?;
    Some(())
}

impl Frame {
    fn supports_gpu(&self, version: u32, pixel: &str, layout: (u32, u32, u32)) -> bool {
        version >= 3 && self.described && pixel == "bgr0" && self.dma_layout == Some(layout)
    }

    fn read_gpu(&self, read: impl FnOnce() -> bool) -> bool {
        self.ready && !self.failed && read()
    }
}

fn next_deadline(previous: Instant, now: Instant, interval: Duration) -> Instant {
    let next = previous + interval;
    if next < now {
        now
    } else {
        next
    }
}

/// Unsupported transforms or pixel layouts use the existing recorder instead.
pub(crate) fn start(
    name: &str,
    fps: u64,
    ffmpeg: &mut std::process::Command,
) -> Option<(OwnedFd, Worker)> {
    let (mut queue, mut state, registry) = connect()?;
    let (&id, selected) = state
        .outputs
        .iter()
        .find(|(_, o)| o.name == name && o.normal)?;
    let output = selected.proxy.clone()?;
    let handle = queue.handle();
    let version = if state.dma.global.is_some() && state.capture_version >= 3 {
        3
    } else {
        1
    };
    let manager = registry.bind::<Manager, _, _>(state.screencopy?, version, &handle, ());
    let shm = registry.bind::<WlShm, _, _>(state.shm?, 1, &handle, ());
    let mut frame = manager.capture_output(1, &output, &handle, ());
    queue.roundtrip(&mut state).ok()?;
    let layout @ (format, width, height, stride) = state.frame.layout?;
    let pixel = match format {
        Format::Xrgb8888 | Format::Argb8888 => "bgr0",
        Format::Xbgr8888 | Format::Abgr8888 => "rgb0",
        _ => return None,
    };
    let size = stride.checked_mul(height)?;
    if state.frame.failed
        || width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || stride != width * 4
        || size > 64 * 1024 * 1024
    {
        return None;
    }
    let dma_layout = (gbm::Format::Xrgb8888 as u32, width, height);
    let mut gpu = if state.frame.supports_gpu(version, pixel, dma_layout) {
        dma::Target::create(&mut queue, &mut state, &registry, name, width, height)
    } else {
        None
    };
    // Keep a sparse SHM fallback in case the compositor cannot render into the GPU buffer.
    // SAFETY: the name is NUL terminated. A successful call returns a fresh
    // descriptor, owned exclusively by the File below.
    let fd = unsafe { libc::memfd_create(c"flint-screen".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    let file = unsafe { File::from_raw_fd(fd) };
    file.set_len(size.into()).ok()?;
    let pool = shm.create_pool(file.as_fd(), size as i32, &handle, ());
    let buffer = pool.create_buffer(
        0,
        width as i32,
        height as i32,
        stride as i32,
        format,
        &handle,
        (),
    );
    pool.destroy();
    let (reader, mut stream) = UnixStream::pair().ok()?;
    let writer = stream.try_clone().ok()?;
    let (stop, cancelled) = mpsc::channel();
    let interval = Duration::from_secs_f64(1.0 / fps as f64);
    let task = thread::Builder::new()
        .name("wayland-capture".into())
        .spawn(move || {
            // Lower only this Linux worker's priority, never the UI thread's.
            unsafe {
                libc::nice(5);
            }
            let mut bytes = vec![0; size as usize];
            let mut deadline = Instant::now();
            'capture: loop {
                if state.frame.failed
                    || state.frame.layout != Some(layout)
                    || !state.outputs.get(&id).is_some_and(|o| o.normal)
                {
                    break;
                }
                if !state.frame.supports_gpu(version, pixel, dma_layout) {
                    gpu = None;
                }
                frame.copy(gpu.as_ref().map_or(&buffer, |target| &target.buffer));
                while !state.frame.ready && !state.frame.failed {
                    if dispatch(&mut queue, &mut state, &stream).is_none() {
                        break 'capture;
                    }
                }
                frame.destroy();
                let valid = if let Some(target) = &gpu {
                    state.frame.read_gpu(|| target.read(&mut bytes))
                } else {
                    if state.frame.failed || file.read_exact_at(&mut bytes, 0).is_err() {
                        break;
                    }
                    true
                };
                if !valid {
                    // Retry the same output through SHM. Never emit stale pixels.
                    gpu = None;
                } else if state.frame.inverted {
                    for row in bytes.chunks_exact(stride as usize).rev() {
                        if stream.write_all(row).is_err() {
                            break 'capture;
                        }
                    }
                } else if stream.write_all(&bytes).is_err() {
                    break;
                }
                deadline = next_deadline(deadline, Instant::now(), interval);
                let delay = deadline.saturating_duration_since(Instant::now());
                if cancelled.recv_timeout(delay) != Err(mpsc::RecvTimeoutError::Timeout) {
                    break;
                }
                state.frame = Frame::default();
                frame = manager.capture_output(1, &output, &handle, ());
                while (version == 3 && !state.frame.described)
                    || (version < 3 && state.frame.layout.is_none())
                {
                    if state.frame.failed || dispatch(&mut queue, &mut state, &stream).is_none() {
                        break 'capture;
                    }
                }
            }
            let _ = stream.shutdown(Shutdown::Write);
        })
        .ok()?;
    ffmpeg.args([
        "-f",
        "rawvideo",
        "-pixel_format",
        pixel,
        "-video_size",
        &format!("{width}x{height}"),
        "-framerate",
        &fps.to_string(),
    ]);
    Some((
        reader.into(),
        Worker {
            stop,
            writer,
            task: Some(task),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incompatible_frames_and_failed_gpu_copies_use_shm_without_stale_pixels() {
        let layout = (gbm::Format::Xrgb8888 as u32, 1920, 1080);
        let mut frame = Frame {
            described: true,
            dma_layout: Some(layout),
            ..Frame::default()
        };
        assert!(frame.supports_gpu(3, "bgr0", layout));
        assert!(!frame.supports_gpu(1, "bgr0", layout));
        assert!(!frame.supports_gpu(3, "rgb0", layout));
        assert!(!frame.supports_gpu(3, "bgr0", (layout.0, 1280, 720)));
        assert!(!frame.read_gpu(|| panic!("not ready")));
        frame.ready = true;
        assert!(frame.read_gpu(|| true));
        assert!(!frame.read_gpu(|| false));
        frame.failed = true;
        assert!(!frame.read_gpu(|| panic!("failed copy")));
    }

    #[test]
    fn request_clock_skips_missed_frames_instead_of_catching_up() {
        let start = Instant::now();
        let interval = Duration::from_secs_f64(1.0 / 30.0);
        let mut deadline = start;
        for n in 1..=30 {
            deadline = next_deadline(
                deadline,
                deadline + Duration::from_secs_f64(1.0 / 144.0),
                interval,
            );
            assert_eq!(deadline, start + interval * n);
        }
        let resumed = start + Duration::from_secs(2);
        assert_eq!(next_deadline(deadline, resumed, interval), resumed);
    }
}
