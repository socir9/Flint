#[path = "packaging/windows-version-resource.rs"]
mod windows_version_resource;
fn main() {
    windows_version_resource::compile(
        "screenshare",
        "Flint desktop client",
        "packaging/windows-version-resource.rs",
    )
    .expect("Could not embed Windows application version");
    let config = slint_build::CompilerConfiguration::new().with_style("native".into());
    slint_build::compile_with_config("ui/app.slint", config)
        .expect("Failed to compile the Slint interface");
}
