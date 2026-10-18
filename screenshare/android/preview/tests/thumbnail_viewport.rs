extern crate self as screenshare;
#[path = "../../../src/thumbnail.rs"]
pub mod thumbnail;
const TEST_BUDGET: usize = thumbnail::ANDROID_BYTES;
include!("../../../tests/support/thumbnail_viewport.rs");
