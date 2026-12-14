//! Slint 1.18's winit backend ignores DroppedFile. Forward it to the same chat
//! callback as Qt's DropArea, without enabling drops on other views or overlays.
use crate::AppWindow;
use slint::{
    winit_030::{winit, EventResult, WinitWindowAccessor},
    ComponentHandle,
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

#[derive(Default)]
struct PendingDrop {
    conversation: slint::SharedString,
    paths: Vec<PathBuf>,
}

#[derive(Default)]
struct Bridge {
    pending: RefCell<PendingDrop>,
    timer: slint::Timer,
}

fn allows_drop(app: &AppWindow, position: slint::LogicalPosition) -> bool {
    let region = app.get_chat_file_drop_region();
    app.get_page() == 1
        && !app.get_login_visible()
        && region.enabled
        && position.x >= region.x
        && position.y >= region.y
        && position.x < region.x + region.width
        && position.y < region.y + region.height
}

impl Bridge {
    fn event(
        self: &Rc<Self>,
        app: &AppWindow,
        event: &winit::event::WindowEvent,
        position: Option<slint::LogicalPosition>,
    ) -> EventResult {
        let winit::event::WindowEvent::DroppedFile(path) = event else {
            return EventResult::Propagate;
        };
        let Some(position) = position.filter(|p| allows_drop(app, *p)) else {
            return EventResult::PreventDefault;
        };
        let mut pending = self.pending.borrow_mut();
        let conversation = app.get_chat_active_id();
        if pending.conversation != conversation {
            pending.paths.clear();
            pending.conversation = conversation;
        }
        pending.paths.push(path.clone());
        drop(pending);

        // Winit emits one event per file. Defer processing until this event batch
        // finishes so the attachment worker doesn't reject file 2 as picker-busy.
        let weak = Rc::downgrade(self);
        let app = app.as_weak();
        self.timer
            .start(slint::TimerMode::SingleShot, Duration::ZERO, move || {
                let (Some(bridge), Some(app)) = (weak.upgrade(), app.upgrade()) else {
                    return;
                };
                let pending = std::mem::take(&mut *bridge.pending.borrow_mut());
                if app.get_chat_active_id() != pending.conversation || !allows_drop(&app, position)
                {
                    return;
                }
                let mut data = slint::DataTransfer::default();
                data.set_file_paths(&pending.paths);
                app.invoke_chat_drop_files(data);
            });
        EventResult::PreventDefault
    }
}

fn cursor_position(window: &slint::Window) -> Option<slint::LogicalPosition> {
    use windows::Win32::{
        Foundation::{HWND, POINT},
        Graphics::Gdi::ScreenToClient,
        UI::WindowsAndMessaging::GetCursorPos,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window.with_winit_window(|native| {
        let RawWindowHandle::Win32(handle) = native.window_handle().ok()?.as_raw() else {
            return None;
        };
        let mut point = POINT::default();
        // Both APIs operate in client physical pixels for this DPI-aware window.
        unsafe {
            GetCursorPos(&mut point).ok()?;
            if !ScreenToClient(HWND(handle.hwnd.get() as *mut _), &mut point).as_bool() {
                return None;
            }
        }
        let scale = window.scale_factor();
        Some(slint::LogicalPosition::new(
            point.x as f32 / scale,
            point.y as f32 / scale,
        ))
    })?
}

pub fn setup(app: &AppWindow) {
    let bridge = Rc::new(Bridge::default());
    let weak = app.as_weak();
    app.window().on_winit_window_event(move |window, event| {
        let Some(app) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let position = matches!(event, winit::event::WindowEvent::DroppedFile(_))
            .then(|| cursor_position(window))
            .flatten();
        bridge.event(&app, event, position)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::{
        platform::{
            software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
            Platform, WindowAdapter,
        },
        Model,
    };
    use std::time::Instant;

    struct Headless(Rc<MinimalSoftwareWindow>);
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }

    fn frame(window: &MinimalSoftwareWindow) {
        let mut pixels = vec![slint::Rgb8Pixel::default(); 960 * 740];
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 960);
        });
        slint::platform::update_timers_and_animations();
    }

    #[test]
    fn windows_drop_events_attach_all_files_and_respect_chat_target() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let app = AppWindow::new().unwrap();
        let _chat = crate::chat::setup(&app);
        window.set_size(slint::LogicalSize::new(960., 740.));
        app.set_page(1);
        app.set_login_visible(false);
        app.show().unwrap();
        frame(&window);
        let region = app.get_chat_file_drop_region();
        assert!(
            region.enabled && region.width > 100. && region.height > 100.,
            "drop region: enabled={} x={} y={} width={} height={}, active={}, page={}, login={}",
            region.enabled,
            region.x,
            region.y,
            region.width,
            region.height,
            app.get_chat_active_id(),
            app.get_page(),
            app.get_login_visible()
        );
        let inside = slint::LogicalPosition::new(region.x + 20., region.y + 20.);
        let bridge = Rc::new(Bridge::default());
        let dir = tempfile::tempdir().unwrap();
        let paths = [
            dir.path().join("pierwszy załącznik.txt"),
            dir.path().join("second.txt"),
        ];
        for path in &paths {
            std::fs::write(path, b"owned test file").unwrap();
        }
        let first = winit::event::WindowEvent::DroppedFile(paths[0].clone());
        let second = winit::event::WindowEvent::DroppedFile(paths[1].clone());

        bridge.event(&app, &first, None);
        bridge.event(&app, &first, Some(slint::LogicalPosition::new(10., 200.)));
        assert!(bridge.pending.borrow().paths.is_empty());
        app.set_login_visible(true);
        bridge.event(&app, &first, Some(inside));
        app.set_login_visible(false);
        app.set_page(2);
        bridge.event(&app, &first, Some(inside));
        app.set_page(1);
        app.set_call_open(true);
        frame(&window);
        bridge.event(&app, &first, Some(inside));
        app.set_call_open(false);
        app.set_chat_editing(true);
        frame(&window);
        bridge.event(&app, &first, Some(inside));
        app.set_chat_editing(false);
        frame(&window);
        assert!(bridge.pending.borrow().paths.is_empty());

        // Switching views before the deferred batch is handled must not attach.
        bridge.event(&app, &first, Some(inside));
        app.set_page(2);
        slint::platform::update_timers_and_animations();
        assert_eq!(app.get_chat_draft_attachments().row_count(), 0);
        app.set_page(1);
        frame(&window);

        bridge.event(&app, &first, Some(inside));
        bridge.event(&app, &second, Some(inside));
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.get_chat_draft_attachments().row_count() != 2 {
            assert!(
                Instant::now() < deadline,
                "both native DroppedFile events must reach the draft"
            );
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.get_chat_status().contains("Press Send"));
        app.hide().unwrap();
    }
}
