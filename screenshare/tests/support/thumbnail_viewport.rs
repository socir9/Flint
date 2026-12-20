// Real Slint geometry and actual UI reference ownership, with a synthetic decoder.
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{
    rc::Rc,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use crate::{AppWindow, ChatAttachment, ChatMessage, TEST_BUDGET};
#[path = "../../src/thumbnail_ui.rs"]
mod thumbnail_ui;
struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
static DECODED: AtomicUsize = AtomicUsize::new(0);
fn decode(
    path: &std::path::Path,
    cancel: &AtomicBool,
) -> Result<screenshare::thumbnail::Frame, String> {
    if cancel.load(Ordering::Acquire) {
        return Err("cancelled".into());
    }
    DECODED.fetch_add(1, Ordering::SeqCst);
    let height = if path.to_string_lossy().contains("tall-") {
        320
    } else {
        640
    };
    Ok(screenshare::thumbnail::Frame {
        width: 640,
        height,
        bytes: vec![20; 640 * height as usize * 4],
    })
}
fn draw(window: &MinimalSoftwareWindow) {
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let mut pixels = vec![Rgb565Pixel::default(); 1000 * 740];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 1000);
    });
    slint::platform::update_timers_and_animations();
}
fn tick(window: &MinimalSoftwareWindow) {
    std::thread::sleep(Duration::from_millis(85));
    draw(window);
}
fn messages(count: i32) -> Vec<ChatMessage> {
    (0..count)
        .map(|id| ChatMessage {
            id,
            attachment: "owned.png".into(),
            attachment_path: format!("{id}.png").into(),
            attachment_kind: "image".into(),
            extra_attachments: ModelRc::new(VecModel::from(vec![ChatAttachment {
                index: 1,
                path: format!("{id}-extra.png").into(),
                name: "extra.png".into(),
                kind: "image".into(),
                ..Default::default()
            }])),
            ..Default::default()
        })
        .collect()
}
fn retained(app: &AppWindow) -> usize {
    app.get_chat_messages()
        .iter()
        .map(|m| {
            usize::from(m.attachment_preview.size().width > 0)
                + m.extra_attachments
                    .iter()
                    .filter(|a| a.preview.size().width > 0)
                    .count()
        })
        .sum()
}
#[test]
fn stage_c_real_viewport_500_rows_scroll_drafts_logout_and_ui_release() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let app = AppWindow::new().unwrap();
    window.set_size(slint::LogicalSize::new(1000.0, 740.0));
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("owned".into());
    let runtime = if TEST_BUDGET == screenshare::thumbnail::DESKTOP_BYTES {
        thumbnail_ui::setup(&app, decode)
    } else {
        thumbnail_ui::setup_with_budget(&app, decode, TEST_BUDGET)
    };
    for count in [0, 100, 500] {
        DECODED.store(0, Ordering::SeqCst);
        app.set_chat_messages(ModelRc::new(VecModel::from(messages(count))));
        app.set_chat_media_revision(app.get_chat_media_revision() + 1);
        app.show().unwrap();
        draw(&window);
        let start = Instant::now();
        for _ in 0..12 {
            tick(&window);
            if count == 0 || retained(&app) > 0 {
                break;
            }
        }
        eprintln!(
            "UI history={count} first_visible_ms={:.3} decoders={} UI_pixel_bytes={}",
            start.elapsed().as_secs_f64() * 1000.0,
            DECODED.load(Ordering::SeqCst),
            retained(&app) * 640 * 640 * 4
        );
        for _ in 0..3 {
            tick(&window);
        }
        let scans = runtime.metrics().scans;
        let cpu_start = cpu_ticks();
        let start = Instant::now();
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(85));
            slint::platform::update_timers_and_animations();
        }
        eprintln!(
            "IDLE history={count} CPU_ticks={} wall_ms={:.3} scans={} metrics={:?} HWM={}",
            cpu_ticks() - cpu_start,
            start.elapsed().as_secs_f64() * 1000.0,
            runtime.metrics().scans - scans,
            runtime.metrics(),
            peak_rss()
        );
        assert_eq!(
            scans,
            runtime.metrics().scans,
            "idle must not traverse messages"
        );
        assert!(runtime.metrics().retained_bytes <= TEST_BUDGET);
        if count > 0 {
            assert!(retained(&app) > 0, "geometry did not request visible rows");
            assert!(retained(&app) < 20);
            assert!(DECODED.load(Ordering::SeqCst) < 20);
        }
        assert!(app
            .get_chat_messages()
            .iter()
            .filter(|m| m.attachment_preview.size().width > 0)
            .all(|m| app.invoke_chat_media_priority(m.id) < 2));
    }
    {
        // A+C integration: every platform must report all forty card geometries.
        let extras = (1..=40)
            .map(|index| ChatAttachment {
                index,
                path: format!("tall-{index}.png").into(),
                kind: "image".into(),
                name: "extra.png".into(),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let mut tall = messages(1);
        tall[0].extra_attachments = ModelRc::new(VecModel::from(extras));
        app.set_chat_messages(ModelRc::new(VecModel::from(tall)));
        app.set_chat_media_revision(app.get_chat_media_revision() + 1);
        app.set_chat_scroll_revision(100);
        draw(&window);
        for _ in 0..6 {
            tick(&window);
        }
        let message = app.get_chat_messages().row_data(0).unwrap();
        assert!(
            message
                .extra_attachments
                .iter()
                .any(|file| file.index > 30 && file.preview.size().width > 0),
            "late attachments in a tall message must load"
        );
        assert!(message
            .extra_attachments
            .iter()
            .filter(|file| file.index < 10)
            .all(|file| file.preview.size().width == 0));
        // Eviction clears pixels in place, without changing card identity or its
        // learned landscape aspect ratio. A square fallback would grow the list.
        let range = app.get_chat_scroll_range();
        let mut evicted = message;
        let extras = evicted.extra_attachments.clone();
        for row in 0..extras.row_count() {
            let mut file = extras.row_data(row).unwrap();
            file.preview = slint::Image::default();
            extras.set_row_data(row, file);
        }
        evicted.attachment_preview = slint::Image::default();
        app.get_chat_messages().set_row_data(0, evicted);
        assert_eq!(retained(&app), 0);
        draw(&window);
        assert!(
            (app.get_chat_scroll_range() - range).abs() < 1.0,
            "eviction must retain learned attachment geometry: before={range}, after={}",
            app.get_chat_scroll_range()
        );
        app.set_chat_messages(ModelRc::new(VecModel::from(messages(500))));
        app.set_chat_media_revision(app.get_chat_media_revision() + 1);
        draw(&window);
    }
    // Move rapidly across the same real scroll range, then settle at the top.
    for factor in [0.1, 0.8, 0.2, 0.9, 0.0] {
        eprintln!("scroll {factor}");
        app.set_chat_scroll_position(-app.get_chat_scroll_range() * factor);
        draw(&window);
    }
    eprintln!("settle scroll");
    for _ in 0..8 {
        tick(&window);
    }
    assert!(retained(&app) > 0);
    assert!(retained(&app) < 20);
    let calls = DECODED.load(Ordering::SeqCst);
    for _ in 0..3 {
        tick(&window);
    }
    assert_eq!(
        calls,
        DECODED.load(Ordering::SeqCst),
        "idle must not decode again"
    );
    app.set_chat_draft_attachments(ModelRc::new(VecModel::from(vec![ChatAttachment {
        path: "draft.png".into(),
        kind: "image".into(),
        ..Default::default()
    }])));
    app.set_chat_media_revision(app.get_chat_media_revision() + 1);
    for _ in 0..4 {
        tick(&window);
    }
    assert!(
        app.get_chat_draft_attachments()
            .row_data(0)
            .unwrap()
            .preview
            .size()
            .width
            > 0
    );
    eprintln!("account switches");
    for epoch in 1..5 {
        app.set_chat_media_epoch(epoch);
        app.set_page(0);
        tick(&window);
        assert_eq!(retained(&app), 0);
        assert_eq!(
            app.get_chat_draft_attachments()
                .row_data(0)
                .unwrap()
                .preview
                .size()
                .width,
            0
        );
        app.set_page(1);
        app.set_chat_active_id(format!("conversation-{epoch}").into());
        draw(&window);
        tick(&window);
    }
    app.set_page(0);
    tick(&window);
    assert_eq!(retained(&app), 0);
    drop(runtime);
}

#[test]
fn projected_thumbnails_evict_canonical_pixels_after_indices_shift() {
    fn index(app: &AppWindow, id: i32) -> i32 {
        if app.get_page() != 1 {
            return -1;
        }
        app.get_chat_messages()
            .row_data(0)
            .map_or(-1, |first| id - first.id)
    }
    fn projected(app: &AppWindow) -> ModelRc<ChatMessage> {
        let id = if app.get_chat_media_revision() == 1 {
            130
        } else {
            997
        };
        let messages = app.get_chat_messages();
        ModelRc::new(VecModel::from(
            messages
                .row_data(index(app, id) as usize)
                .into_iter()
                .collect::<Vec<_>>(),
        ))
    }
    fn has_preview(app: &AppWindow, id: i32) -> bool {
        app.get_chat_messages()
            .row_data(index(app, id) as usize)
            .is_some_and(|row| row.attachment_preview.size().width > 0)
    }
    let tick = || {
        std::thread::sleep(Duration::from_millis(85));
        slint::platform::update_timers_and_animations();
    };
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window))).unwrap();
    let app = AppWindow::new().unwrap();
    app.set_login_visible(false);
    app.set_page(1);
    app.set_chat_active_id("projected".into());
    app.set_chat_messages(ModelRc::new(VecModel::from(messages(1000))));
    app.set_chat_media_revision(1);
    let _runtime = thumbnail_ui::setup_projected(
        &app,
        decode,
        thumbnail_ui::HistoryProjection {
            enabled: |_| true,
            rows: projected,
            index,
            changed: |_| {},
        },
    );
    let report = |id| {
        app.invoke_chat_media_interest("projected".into(), id, 0);
        app.invoke_chat_media_attachment_interest("projected".into(), id, 0, 0);
    };
    report(130);
    report(997);
    for _ in 0..12 {
        tick();
        if has_preview(&app, 130) {
            break;
        }
    }
    assert!(has_preview(&app, 130));
    assert!(
        !has_preview(&app, 997),
        "offscreen interest is outside the projected window"
    );

    let earlier = (-5..0).map(|id| ChatMessage {
        id,
        ..Default::default()
    });
    let full = earlier
        .chain(app.get_chat_messages().iter())
        .collect::<Vec<_>>();
    app.set_chat_messages(ModelRc::new(VecModel::from(full)));
    app.set_chat_media_revision(2);
    report(997);
    for _ in 0..12 {
        tick();
        if has_preview(&app, 997) {
            break;
        }
    }
    assert_eq!(index(&app, 130), 135);
    assert!(
        !has_preview(&app, 130),
        "eviction must follow ID to the displaced canonical row"
    );
    assert!(has_preview(&app, 997));

    // Hide the chat before the history index can reconcile a second prepend.
    // The replacement canonical model carries the already decoded image.
    let earlier = (-10..-5).map(|id| ChatMessage {
        id,
        ..Default::default()
    });
    let full = earlier
        .chain(app.get_chat_messages().iter())
        .collect::<Vec<_>>();
    app.set_chat_messages(ModelRc::new(VecModel::from(full)));
    app.set_page(0);
    app.set_chat_media_epoch(1);
    tick();
    assert_eq!(retained(&app), 0, "hidden, shifted previews must be evicted");
}

fn cpu_ticks() -> u64 {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|text| {
            let (_, tail) = text.rsplit_once(')')?;
            let fields: Vec<_> = tail.split_whitespace().collect();
            Some(fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?)
        })
        .unwrap_or(0)
}
fn peak_rss() -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap_or("NOT RUN")
        .to_string()
}
