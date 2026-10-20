//! Type-check the production JNI boundary on Linux, including the static class
//! path used after Activity destruction. Actual JNI dispatch needs Android.
#[path = "../../src/native.rs"]
mod native;
mod mobile {
    pub fn back() {}
    pub fn end_call(_: &str) {}
}
#[test]
fn no_activity_fails_closed_for_import_and_media_requests() {
    assert!(native::request("importRelease", "/outside/file").is_err());
    assert!(native::request("pick", "*/*").is_err());
    assert!(native::wait("pick", "*/*").is_err());
    assert!(native::pick("*/*").is_err());
    assert!(native::frame("outside", 0, 1, 1).is_err());
    assert!(native::frame_pixels("outside", 0, 1, 1).is_err());
}
