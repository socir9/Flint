fn main() {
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
