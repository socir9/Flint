extern crate self as screenshare;
use flint_mobile_layout_check::ui::{AppWindow, ChatAttachment, ChatMessage};
#[path = "../../../src/thumbnail.rs"]
pub mod thumbnail;
const TEST_BUDGET: usize = thumbnail::ANDROID_BYTES;
#[path = "../../../tests/support/thumbnail_viewport.rs"]
mod viewport;
