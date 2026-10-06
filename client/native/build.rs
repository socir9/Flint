#[path = "build/windows-version-resource.rs"]
mod windows_version_resource;

fn main() {
    windows_version_resource::compile("orbitchat", "OrbitChat desktop client")
        .expect("compile the OrbitChat Windows version resource");
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new()
            .with_style("fluent".into())
            .embed_resources(if cfg!(feature = "desktop") {
                slint_build::EmbedResourcesKind::EmbedFiles
            } else {
                slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer
            }),
    )
    .expect("compile the supplied OrbitChat Slint UI");
}
