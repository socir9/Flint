//! Share the bindings selected by build.rs across preview binaries and tests.
pub mod ui {
    slint::include_modules!();
}
