//! No host desktop: run with QT_QPA_PLATFORM=offscreen. Requires the shipped Qt backend.
#![cfg(target_os = "linux")]
use slint::ComponentHandle;
use std::{cell::RefCell, ffi::CString, rc::Rc};
slint::include_modules!();

#[test]
#[ignore = "run explicitly with QT_QPA_PLATFORM=offscreen and Qt6 development tools"]
fn qt_native_file_drop_reaches_the_chat_and_respects_login() {
    assert_eq!(std::env::var("QT_QPA_PLATFORM").as_deref(), Ok("offscreen"),
        "Run this native test with QT_QPA_PLATFORM=offscreen; never open a host GUI");
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("drop.so");
    let flags = std::process::Command::new("pkg-config")
        .args(["--cflags", "--libs", "Qt6Widgets"]).output().unwrap();
    assert!(flags.status.success());
    let status = std::process::Command::new("c++")
        .args(["-shared", "-fPIC", "-std=c++17"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/native_file_drop.cpp"))
        .args(["-o"]).arg(&library)
        .args(std::str::from_utf8(&flags.stdout).unwrap().split_whitespace())
        .status().unwrap();
    assert!(status.success());
    let handle = unsafe { libc::dlopen(CString::new(library.to_str().unwrap()).unwrap().as_ptr(), libc::RTLD_NOW) };
    assert!(!handle.is_null());
    let function = unsafe { libc::dlsym(handle, c"flint_test_drop".as_ptr()) };
    assert!(!function.is_null());
    let send: unsafe extern "C" fn(*const libc::c_char) -> i32 = unsafe { std::mem::transmute(function) };
    slint::BackendSelector::new().backend_name("qt".into()).select().unwrap();
    let app = AppWindow::new().unwrap();
    app.window().set_size(slint::LogicalSize::new(960., 740.));
    app.set_page(1);
    app.set_chat_active_id("fixture".into());
    let received = Rc::new(RefCell::new(Vec::new()));
    let events = received.clone();
    app.on_chat_accepts_drop(|data| data.has_file_paths());
    app.on_chat_drop_files(move |data| {
        events.borrow_mut().extend(data.file_paths().unwrap().map(std::path::Path::to_path_buf));
        true
    });
    let file = dir.path().join("owned attachment.txt");
    std::fs::write(&file, b"owned fixture").unwrap();
    let path = CString::new(file.to_str().unwrap()).unwrap();
    app.set_login_visible(true);
    app.show().unwrap();
    assert_eq!(unsafe { send(path.as_ptr()) }, 0);
    assert!(received.borrow().is_empty());
    app.set_login_visible(false);
    assert_eq!(unsafe { send(path.as_ptr()) }, 1);
    assert_eq!(&*received.borrow(), &[file]);
    app.hide().unwrap();
    unsafe { libc::dlclose(handle); }
}
