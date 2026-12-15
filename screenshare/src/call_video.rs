use crate::{backend, AppWindow};
use screenshare::rtc::Rtc;
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    sync::{Arc, Weak},
    time::Duration,
};

pub(crate) fn setup(app: &AppWindow, hub: Arc<backend::Hub>) {
    let weak = app.as_weak();
    let timer = Timer::default();
    app.on_call_video_visibility_changed(move |visible| {
        let Some(app) = weak.upgrade() else { return };
        if !visible {
            timer.stop();
            app.set_call_remote_frame(slint::Image::default());
            return;
        }

        let mut last_rtc: Option<Weak<Rtc>> = None;
        let weak = weak.clone();
        let hub = hub.clone();
        // The desktop can receive 120 fps. Only update the image for a new frame.
        let period = if cfg!(target_os = "android") {
            Duration::from_millis(16)
        } else {
            Duration::from_secs_f64(1.0 / 120.0)
        };
        timer.start(TimerMode::Repeated, period, move || {
            let Some(app) = weak.upgrade() else { return };
            let rtc = hub.rtc();
            let current = rtc.as_ref().map(Arc::downgrade);
            let same = match (&last_rtc, &current) {
                (Some(old), Some(new)) => old.ptr_eq(new),
                (None, None) => true,
                _ => false,
            };
            if !same {
                app.set_call_remote_frame(slint::Image::default());
                last_rtc = current;
            }
            if let Some(rtc) = rtc {
                #[cfg(target_os = "android")]
                rtc.poll_video();
                #[cfg(target_os = "android")]
                let frame = rtc.remote.lock().unwrap().take();
                #[cfg(not(target_os = "android"))]
                let frame = rtc.take_remote_frame();
                if let Some(frame) = frame {
                    app.set_call_remote_frame(backend::frame_image(frame));
                }
            }
        });
    });
}
