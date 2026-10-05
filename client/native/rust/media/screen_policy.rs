//! Routing contract only. These tests do not establish portal consent/capture acceptance.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    Portal,
    Screen,
    Window,
}
pub fn route(
    linux: bool,
    backend: &str,
    wayland_display: bool,
    session: &str,
    window: bool,
) -> Route {
    if linux && backend != "x11" && (wayland_display || session == "wayland") {
        Route::Portal
    } else if window {
        Route::Window
    } else {
        Route::Screen
    }
}
pub fn current(window: bool) -> Route {
    route(
        cfg!(target_os = "linux"),
        &std::env::var("WINIT_UNIX_BACKEND").unwrap_or_default(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        &std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        window,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portal_is_native_generic_capture_and_never_uses_a_preselected_host_source() {
        assert_eq!(route(true, "", true, "", false), Route::Portal);
        assert_eq!(route(true, "", false, "wayland", true), Route::Portal);
        assert_eq!(route(true, "x11", true, "wayland", false), Route::Screen);
        assert_eq!(route(false, "", true, "wayland", true), Route::Window);
        assert_eq!(route(true, "", false, "x11", true), Route::Window);
    }
}
