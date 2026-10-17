//! Single original/metadata lane, with one replaceable pending request.
use super::*;
use std::sync::{Condvar, Mutex};
struct Request {
    path: PathBuf,
    position: f32,
    generation: u64,
    seek: bool,
    cancel: Arc<AtomicBool>,
}
struct State {
    pending: Option<Request>,
    active: Option<Arc<AtomicBool>>,
    shutdown: bool,
}
pub(super) struct Loader {
    state: Arc<(Mutex<State>, Condvar)>,
    thread: RefCell<Option<std::thread::JoinHandle<()>>>,
}
impl Loader {
    pub fn new(sender: mpsc::SyncSender<Event>) -> Self {
        let state = Arc::new((
            Mutex::new(State {
                pending: None,
                active: None,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let shared = state.clone();
        let thread = std::thread::spawn(move || loop {
            let request = {
                let (lock, wake) = &*shared;
                let mut state = lock.lock().unwrap();
                while state.pending.is_none() && !state.shutdown {
                    state = wake.wait(state).unwrap();
                }
                if state.shutdown {
                    break;
                }
                let request = state.pending.take().unwrap();
                state.active = Some(request.cancel.clone());
                request
            };
            let loaded = if kind(&request.path) == "image" {
                still_original(&request.path)
                    .or_else(|_| original_frame_cancel(&request.path, 0.0, &request.cancel))
                    .map(|frame| {
                        (
                            Info {
                                duration: 0.0,
                                audio: false,
                                fps: 30.0,
                            },
                            Some(frame),
                        )
                    })
            } else if request.seek {
                original_frame_cancel(&request.path, request.position, &request.cancel).map(
                    |frame| {
                        (
                            Info {
                                duration: 0.0,
                                audio: false,
                                fps: 30.0,
                            },
                            Some(frame),
                        )
                    },
                )
            } else {
                probe_cancel(&request.path, &request.cancel).and_then(|info| {
                    if kind(&request.path) == "video" {
                        original_frame_cancel(&request.path, 0.0, &request.cancel)
                            .map(|frame| (info, Some(frame)))
                    } else {
                        Ok((info, None))
                    }
                })
            };
            let mut event = if request.seek {
                match loaded {
                    Ok((_, Some(frame))) => Event::Frame(request.generation, frame.bytes),
                    _ => {
                        shared.0.lock().unwrap().active = None;
                        continue;
                    }
                }
            } else {
                Event::Loaded(request.generation, loaded)
            };
            loop {
                if request.cancel.load(Ordering::Acquire) {
                    break;
                }
                match sender.try_send(event) {
                    Ok(()) | Err(mpsc::TrySendError::Disconnected(_)) => break,
                    Err(mpsc::TrySendError::Full(value)) => {
                        event = value;
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
            shared.0.lock().unwrap().active = None;
        });
        Self {
            state,
            thread: RefCell::new(Some(thread)),
        }
    }
    pub fn cancel(&self) {
        let mut state = self.state.0.lock().unwrap();
        if let Some(cancel) = &state.active {
            cancel.store(true, Ordering::Release);
        }
        state.pending = None;
    }
    pub fn submit(&self, path: PathBuf, position: f32, generation: u64, seek: bool) {
        let mut state = self.state.0.lock().unwrap();
        if state.shutdown {
            return;
        }
        if let Some(cancel) = &state.active {
            cancel.store(true, Ordering::Release);
        }
        state.pending = Some(Request {
            path,
            position,
            generation,
            seek,
            cancel: Arc::new(AtomicBool::new(false)),
        });
        self.state.1.notify_one();
    }
    pub fn shutdown(&self) {
        self.cancel();
        self.state.0.lock().unwrap().shutdown = true;
        self.state.1.notify_one();
        if let Some(thread) = self.thread.borrow_mut().take() {
            let _ = thread.join();
        }
    }
}
impl Drop for Loader {
    fn drop(&mut self) {
        self.shutdown();
    }
}
