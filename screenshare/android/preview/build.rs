fn main() {
    println!("cargo:rerun-if-env-changed=FLINT_LAYOUT_DESKTOP");
    let desktop = std::env::var_os("FLINT_LAYOUT_DESKTOP").is_some();
    println!(
        "cargo:rustc-env=FLINT_LAYOUT_PLATFORM={}",
        if desktop { "desktop" } else { "android" }
    );
    slint_build::compile_with_config(
        if desktop {
            "../../ui/app.slint"
        } else {
            "../ui/app.slint"
        },
        slint_build::CompilerConfiguration::new().with_style("fluent".into()),
    )
    .expect("Android UI compilation failed");
}
