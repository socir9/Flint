//! Desktop history regression and opt-in measurements with Slint's software renderer.
//! The same fixture can run against the original UI with `--cfg flint_history_baseline`
//! passed to the final test crate using `cargo rustc --test chat-history-scale -- ...`.
#![allow(unexpected_cfgs)]

use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
        Platform, WindowAdapter,
    },
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

slint::include_modules!();

#[cfg(not(flint_history_baseline))]
#[path = "../src/chat/history_window.rs"]
mod history_window;

const WIDTH: usize = 1000;
const HEIGHT: usize = 740;

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    clock: Rc<Cell<Duration>>,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.clock.get()
    }
}

struct Fixture {
    app: AppWindow,
    window: Rc<MinimalSoftwareWindow>,
    clock: Rc<Cell<Duration>>,
    pixels: Vec<Rgb565Pixel>,
}

impl Fixture {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let clock = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(Headless {
            window: window.clone(),
            clock: clock.clone(),
        }))?;
        let app = AppWindow::new()?;
        #[cfg(not(flint_history_baseline))]
        history_window::setup(&app);
        app.set_login_visible(false);
        app.set_page(1);
        app.set_chat_active_id("history-scale".into());
        window.set_size(slint::LogicalSize::new(WIDTH as f32, HEIGHT as f32));
        Ok(Self {
            app,
            window,
            clock,
            pixels: vec![Rgb565Pixel::default(); WIDTH * HEIGHT],
        })
    }

    fn load(&self, model: Rc<VecModel<ChatMessage>>) {
        self.app.set_chat_messages(ModelRc::from(model));
        self.publish();
    }

    fn publish(&self) {
        self.app
            .set_chat_content_revision(self.app.get_chat_content_revision().wrapping_add(1));
    }

    fn publish_updates(&self, indices: &[i32]) {
        self.app.invoke_chat_history_published(ModelRc::new(VecModel::from(indices.to_vec())));
    }

    fn settle(&mut self) -> [f64; 6] {
        // Run deferred geometry updates without adding 80ms of wall time for animation.
        let mut frames = [0.0; 6];
        for (frame, advance) in frames.iter_mut().zip([1, 16, 16, 96, 16, 96]) {
            self.clock
                .set(self.clock.get() + Duration::from_millis(advance));
            slint::platform::update_timers_and_animations();
            self.window.request_redraw();
            let start = Instant::now();
            let rendered = self.window.draw_if_needed(|renderer| {
                renderer.render(&mut self.pixels, WIDTH);
            });
            assert!(rendered, "fixture requested a software frame");
            *frame = start.elapsed().as_secs_f64() * 1000.0;
            slint::platform::update_timers_and_animations();
        }
        frames
    }

    fn jump(&self, id: i32) {
        self.app.set_chat_jump_id(id);
        self.app
            .set_chat_jump_revision(self.app.get_chat_jump_revision().wrapping_add(1));
    }

    fn active_count(&self) -> usize {
        #[cfg(not(flint_history_baseline))]
        return self.app.get_chat_history_rows().row_count();
        #[cfg(flint_history_baseline)]
        return self.app.get_chat_messages().row_count();
    }

    fn measure(
        &mut self,
        operation: &str,
        rows: usize,
        change: impl FnOnce(&Self) -> Result<(), slint::PlatformError>,
    ) -> Result<(), slint::PlatformError> {
        let start = Instant::now();
        change(self)?;
        let frames = self.settle();
        let wall = start.elapsed().as_secs_f64() * 1000.0;
        let frames = frames
            .iter()
            .map(|frame| format!("{frame:.3}"))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "history-scale variant={} rows={rows} operation={operation} wall_ms={wall:.3} frame_ms={frames} active_rows={}",
            if cfg!(flint_history_baseline) { "baseline" } else { "virtual" },
            self.active_count(),
        );
        Ok(())
    }
}

fn message(id: i32) -> ChatMessage {
    let lines = if id % 17 == 0 {
        7
    } else {
        id.rem_euclid(5) + 1
    };
    let body = (0..lines)
        .map(|line| format!("Message {id}, line {line}: Synthetic desktop history."))
        .collect::<Vec<_>>()
        .join("\n");
    ChatMessage {
        id,
        body: body.into(),
        author: "Fixture".into(),
        time: "12:00".into(),
        outgoing: id % 3 == 0,
        grouped: id % 4 != 0,
        date_label: if id % 47 == 0 {
            "Monday".into()
        } else {
            "".into()
        },
        ..Default::default()
    }
}

fn history(first: i32, last: i32) -> Rc<VecModel<ChatMessage>> {
    Rc::new(VecModel::from(
        (first..=last).map(message).collect::<Vec<_>>(),
    ))
}

#[test]
#[cfg(not(flint_history_baseline))]
fn virtual_history_keeps_far_jump_and_prepend_anchor_bounded(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = Fixture::new()?;
    fixture.load(history(100, 1099));
    fixture.app.show()?;
    fixture.settle();
    let bottom = fixture.app.get_chat_scroll_position();
    assert!((bottom + fixture.app.get_chat_scroll_range()).abs() < 2.0);
    assert!((1..80).contains(&fixture.active_count()));

    let target = 417;
    assert!(!fixture
        .app
        .get_chat_history_rows()
        .iter()
        .any(|row| row.id == target));
    fixture.jump(target);
    fixture.settle();
    let jumped = fixture.app.get_chat_scroll_position();
    assert!(jumped > bottom + 4000.0);
    assert_eq!(fixture.app.get_chat_history_highlight(), target);
    assert!(fixture
        .app
        .get_chat_history_rows()
        .iter()
        .any(|row| row.id == target));
    assert!((1..80).contains(&fixture.active_count()));

    // Move again after the jump, so the prepend must preserve the reader's new position.
    fixture.app.set_chat_scroll_position(jumped - 37.0);
    fixture.settle();
    let position = fixture.app.get_chat_scroll_position();
    assert!((position - jumped + 37.0).abs() < 2.0);
    let rows = fixture.app.get_chat_history_rows();
    let window_origin = fixture.app.get_chat_history_top();
    let first = rows
        .row_data(0)
        .expect("jump must mount a history window")
        .id;
    // The prepended page is hundreds of rows away from the displayed window.
    fixture.load(history(91, 1099));
    fixture.app.set_chat_prepend_revision(1);
    fixture.settle();
    let next = fixture.app.get_chat_history_rows();
    assert_eq!(
        next.row_data(0).expect("history must remain visible").id,
        first
    );
    let next_position = fixture.app.get_chat_scroll_position();
    let next_origin = fixture.app.get_chat_history_top();
    assert!(next_position < position);
    assert!((position + window_origin - next_position - next_origin).abs() < 2.0);
    assert!((1..80).contains(&fixture.active_count()));
    Ok(())
}

#[test]
#[cfg(not(flint_history_baseline))]
fn nearby_scroll_keeps_rows_and_in_place_changes_reach_the_projection(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = Fixture::new()?;
    let model = history(1, 100);
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    fixture.settle();
    let mounted_ids = |app: &AppWindow| {
        app.get_chat_history_rows()
            .iter()
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    let initial_projection = fixture.app.get_chat_history_rows();
    let initial_ids = mounted_ids(&fixture.app);
    let bottom = fixture.app.get_chat_scroll_position();
    let step = fixture.app.get_chat_history_viewport_height() / 3.0;
    fixture.app.set_chat_scroll_position(bottom + step);
    fixture.settle();
    assert!((fixture.app.get_chat_scroll_position() - bottom - step).abs() < 2.0);
    assert!(fixture.app.get_chat_history_rows() == initial_projection);
    assert_eq!(
        mounted_ids(&fixture.app),
        initial_ids,
        "nearby scrolling keeps the delegates mounted"
    );

    let id = initial_ids[initial_ids.len() / 2];
    let index = usize::try_from(id - 1)?;
    let mut edited = model.row_data(index).unwrap();
    edited.author = "Edited author".into();
    model.set_row_data(index, edited.clone());
    fixture.publish();
    fixture.settle();
    assert!(fixture
        .app
        .get_chat_history_rows()
        .iter()
        .any(|row| row.id == id && row.author == edited.author));

    fixture.jump(40);
    fixture.settle();
    let mid_projection = fixture.app.get_chat_history_rows();
    let mid_ids = mounted_ids(&fixture.app);
    assert!(mid_ids.contains(&40));
    let index = 39;
    let mut edited = model.row_data(index).unwrap();
    edited.time = "12:01".into();
    model.set_row_data(index, edited.clone());
    model.push(message(101));
    fixture.settle();
    assert!(fixture.app.get_chat_history_rows() == mid_projection);
    assert_eq!(mounted_ids(&fixture.app), mid_ids);
    assert!(
        fixture
            .app
            .get_chat_history_rows()
            .iter()
            .any(|row| row.id == edited.id && row.time == edited.time),
        "a count change refreshes the projection independently of the content revision"
    );
    Ok(())
}

#[test]
#[cfg(not(flint_history_baseline))]
fn an_offscreen_edit_replaces_measured_geometry_and_keeps_the_anchor(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = Fixture::new()?;
    let model = history(1, 1000);
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    fixture.jump(40);
    fixture.settle();
    fixture.settle();
    assert!(fixture.app.get_chat_history_rows().iter().any(|row| row.id == 40));

    fixture.jump(650);
    fixture.settle();
    fixture.settle();
    assert!(!fixture.app.get_chat_history_rows().iter().any(|row| row.id == 40));
    let before_height = fixture.app.get_chat_history_height();
    let before_position = fixture.app.get_chat_scroll_position();
    let mut edited = model.row_data(39).unwrap();
    edited.body = "Additional line.\n".repeat(24).into();
    edited.edited = true;
    model.set_row_data(39, edited);
    fixture.publish_updates(&[39]);
    fixture.settle();

    let growth = fixture.app.get_chat_history_height() - before_height;
    assert!(growth > 250.0, "the resized row must update offscreen geometry: {growth}");
    assert!((fixture.app.get_chat_scroll_position() - before_position + growth).abs() < 2.0);
    assert!(fixture.app.get_chat_history_rows().iter().any(|row| row.id == 650));
    assert!(!fixture.app.get_chat_history_rows().iter().any(|row| row.id == 40));
    Ok(())
}

#[test]
fn same_geometry_visible_edit_retains_an_accepted_measurement()
    -> Result<(), Box<dyn std::error::Error>>
{
    let mut fixture = Fixture::new()?;
    let model = history(1, 100);
    let mut last = message(100);
    last.edited = true;
    last.body = format!("{}xx", "Same-width wrapped text. ".repeat(20)).into();
    model.set_row_data(99, last.clone());
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    let scope = fixture.app.get_chat_active_id();
    let width = fixture.app.get_chat_history_viewport_width();
    let slot = |app: &AppWindow| {
        let index = app.get_chat_history_rows().iter().position(|row| row.id == 100).unwrap();
        app.get_chat_history_heights().row_data(index).unwrap()
    };
    let rendered = slot(&fixture.app);
    assert!(rendered > 100.0, "wrapped text must exceed the single-line estimate");
    let before = fixture.app.get_chat_history_height();
    // A mounted delegate must replace a stale slot with its actual measurement,
    // even if neither its text nor its rendered height has changed.
    fixture.app.invoke_chat_history_measured(scope, 100, width, rendered - 40.0);
    fixture.settle();
    let measured = fixture.app.get_chat_history_height();
    assert!((slot(&fixture.app) - rendered).abs() < 0.1);
    assert!((measured - before).abs() < 0.1, "stale slot left the row clipped");

    last.body = format!("{}xx", "Same-width wrapped test. ".repeat(20)).into();
    model.set_row_data(99, last);
    fixture.publish_updates(&[99]);
    fixture.settle();
    let after = fixture.app.get_chat_history_height();
    assert!(fixture.app.get_chat_history_rows().iter().any(|row| row.id == 100));
    assert!((after - measured).abs() < 0.1, "same-height content changed measured history geometry");
    let mut last = model.row_data(99).unwrap();
    last.body = format!("{}xx", "Same-width wrapped rest. ".repeat(20)).into();
    fixture.app.set_chat_scroll_position(fixture.app.get_chat_scroll_position() + 16.0);
    model.set_row_data(99, last);
    fixture.publish_updates(&[99]);
    fixture.settle();
    assert!(fixture.app.get_chat_history_rows().iter().any(|row| row.id == 100));
    assert!((fixture.app.get_chat_history_height() - measured).abs() < 0.1,
        "scrolling within the retained projection changed the accepted height");
    Ok(())
}

#[test]
#[cfg(not(flint_history_baseline))]
fn mounted_actions_are_rejected_after_scope_or_model_changes(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = Fixture::new()?;
    let model = history(1, 200);
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    let scope = fixture.app.get_chat_active_id();
    let id = fixture.app.get_chat_history_rows().row_data(0).unwrap().id;
    assert!(fixture
        .app
        .invoke_chat_history_action_valid(scope.clone(), id));

    model.push(message(201));
    assert!(
        fixture
            .app
            .invoke_chat_history_action_valid(scope.clone(), id),
        "a tail append preserves the identity of a held row"
    );
    let bottom = fixture.app.get_chat_scroll_position();
    fixture
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(800.0, 400.0),
            delta_x: 0.0,
            delta_y: 120.0,
        });
    fixture.settle();
    assert!(fixture.app.get_chat_scroll_position() > bottom + 30.0);

    // Reject a gesture before the deferred viewport consumes the change.
    fixture.load(history(1, 200));
    assert!(!fixture
        .app
        .invoke_chat_history_action_valid(scope.clone(), id));
    fixture.settle();
    let next = fixture.app.get_chat_history_rows().row_data(0).unwrap().id;
    assert!(fixture
        .app
        .invoke_chat_history_action_valid(scope.clone(), next));
    fixture.app.set_chat_active_id("other conversation".into());
    assert!(!fixture.app.invoke_chat_history_action_valid(scope, next));
    assert!(!fixture
        .app
        .invoke_chat_history_action_valid("other conversation".into(), next));
    assert_ne!(
        fixture.app.get_chat_history_scope(),
        fixture.app.get_chat_active_id(),
        "the old projection cannot be the view for another scope"
    );
    fixture.load(Rc::new(VecModel::default()));
    fixture.settle();
    assert_eq!(
        fixture.active_count(),
        0,
        "an empty conversation retains no old rows"
    );
    Ok(())
}

#[test]
#[ignore = "launch a fresh headless process per FLINT_HISTORY_BENCH_ROWS value (100, 1000, or 10000)"]
fn measure_desktop_history_scale() -> Result<(), Box<dyn std::error::Error>> {
    let count: i32 = std::env::var("FLINT_HISTORY_BENCH_ROWS")?.parse()?;
    assert!([100, 1_000, 10_000].contains(&count));
    let mut fixture = Fixture::new()?;
    let model = history(1, count);
    let rows = model.row_count();
    fixture.measure("cold_open", rows, |fixture| {
        fixture.load(model.clone());
        fixture.app.show()
    })?;
    fixture.measure("append", rows + 1, |fixture| {
        model.push(message(count + 1));
        fixture.publish_updates(&[]);
        Ok(())
    })?;
    fixture.measure("far_scroll", rows + 1, |fixture| {
        fixture
            .app
            .set_chat_scroll_position(-fixture.app.get_chat_scroll_range() * 0.60);
        Ok(())
    })?;
    let target = count / 4;
    fixture.measure("far_jump", rows + 1, |fixture| {
        fixture.jump(target);
        Ok(())
    })?;
    fixture.measure("edit", rows + 1, |fixture| {
        let mut row = message(target);
        row.body = "Edited message.\n".repeat(10).into();
        row.edited = true;
        model.set_row_data((target - 1) as usize, row);
        fixture.publish_updates(&[target - 1]);
        Ok(())
    })?;
    Ok(())
}

#[test]
#[cfg(not(flint_history_baseline))]
fn last_photo_stays_reachable_after_preview_and_model_refresh() -> Result<(), Box<dyn std::error::Error>> {
    let mut fixture = Fixture::new()?;
    let model = history(1, 100);
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    let before = fixture.app.get_chat_history_height();
    let mut photo = ChatMessage {
        id: 101, attachment: "photo.png".into(), attachment_kind: "image".into(),
        ..Default::default()
    };
    model.push(photo.clone());
    fixture.publish_updates(&[100]);
    fixture.settle();
    photo.attachment_path = "/tmp/photo.png".into();
    let mut buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(100, 400);
    buffer.make_mut_slice().fill(slint::Rgb8Pixel::new(0, 255, 0));
    photo.attachment_preview = slint::Image::from_rgb8(buffer);
    model.set_row_data(100, photo.clone());
    fixture.publish_updates(&[100]);
    fixture.settle();
    let height = fixture.app.get_chat_history_height();
    // Header, 6px padding on each side, portrait, row bottom and list spacing.
    let expected = 26.0 + 12.0 + 320.0 + 4.0 + 6.0;
    assert!((height - before - expected).abs() < 1.0, "portrait height {}", height - before);
    let visible_lines = fixture.pixels.chunks(WIDTH).filter(|line| {
        line.iter().any(|pixel| pixel.0 == 0x07e0)
    }).count();
    assert!(visible_lines >= 318, "only {visible_lines} lines of the 320px preview visible");
    photo.receipt = "Read".into();
    model.set_row_data(100, photo);
    fixture.publish();
    fixture.settle();
    assert!((fixture.app.get_chat_history_height() - height).abs() < 1.0,
        "an inline receipt must not change row height");
    assert!((fixture.app.get_chat_scroll_position() + fixture.app.get_chat_scroll_range()).abs() < 2.0);
    Ok(())
}

#[test]
#[cfg(not(flint_history_baseline))]
fn a_late_photo_preserves_the_visible_row_through_every_scroll_frame()
    -> Result<(), Box<dyn std::error::Error>>
{
    let mut fixture = Fixture::new()?;
    let image = |width, height, color| {
        let mut buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(width, height);
        buffer.make_mut_slice().fill(color);
        slint::Image::from_rgb8(buffer)
    };
    let model = history(1, 50);
    let mut photo = ChatMessage {
        id: 20, attachment: "late.jpg".into(), attachment_kind: "image".into(),
        ..Default::default()
    };
    model.set_row_data(19, photo.clone());
    model.set_row_data(20, ChatMessage {
        id: 21, attachment: "anchor.png".into(), attachment_kind: "image".into(),
        attachment_preview: image(150, 25, slint::Rgb8Pixel::new(0, 255, 0)),
        ..Default::default()
    });
    fixture.load(model.clone());
    fixture.app.show()?;
    fixture.settle();
    fixture.jump(21);
    fixture.settle();
    // Cancel the search anchor. The first photo straddles the top edge.
    fixture.app.set_chat_scroll_position(fixture.app.get_chat_scroll_position() - 24.0);
    fixture.settle();
    let marker = |fixture: &Fixture| {
        fixture.pixels.chunks(WIDTH)
            .position(|line| line.iter().filter(|pixel| pixel.0 == 0x07e0).count() > 100)
            .expect("reference image must remain on screen") as i32
    };
    let start = marker(&fixture);
    let frame = |fixture: &mut Fixture| {
        fixture.clock.set(fixture.clock.get() + Duration::from_millis(8));
        slint::platform::update_timers_and_animations();
        fixture.window.request_redraw();
        fixture.window.draw_if_needed(|renderer| {
            renderer.render(&mut fixture.pixels, WIDTH);
        });
        marker(fixture)
    };
    // Other rows entering the overscan may change the total history height.
    // Check this photo's slot independently of those new measurements.
    let slot = |app: &AppWindow| {
        let index = app.get_chat_history_rows().iter().position(|row| row.id == 20).unwrap();
        app.get_chat_history_heights().row_data(index).unwrap()
    };
    let before = slot(&fixture.app);
    fixture.app.set_chat_scroll_position(fixture.app.get_chat_scroll_position() - 72.0);
    let mut positions = Vec::new();
    for tick in 0..18 {
        if tick == 2 {
            photo.attachment_path = "late.jpg".into();
            photo.attachment_preview = image(160, 90, slint::Rgb8Pixel::new(255, 0, 0));
            model.set_row_data(19, photo.clone());
            fixture.publish_updates(&[19]);
        }
        positions.push(frame(&mut fixture));
    }
    assert!(positions.windows(2).all(|p| (-23..=1).contains(&(p[1] - p[0]))),
        "layout correction interrupted wheel animation: {positions:?}");
    assert!((marker(&fixture) - start + 72).abs() <= 1, "{start}: {positions:?}");
    let after = slot(&fixture.app);
    assert!((before - 330.0).abs() < 1.0 && (after - 204.0).abs() < 1.0,
        "expected the photo to shrink from 288 to 162 px plus padding and header: {before} -> {after}");
    assert!(fixture.pixels.iter().any(|pixel| pixel.0 == 0xf800), "missing landscape preview");
    photo.attachment_preview = slint::Image::default();
    model.set_row_data(19, photo);
    fixture.app.set_chat_media_revision(1);
    for _ in 0..6 {
        assert!((frame(&mut fixture) - start + 72).abs() <= 1, "eviction shifted the row");
    }
    Ok(())
}
