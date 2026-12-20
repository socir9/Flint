#[path = "../packaging/windows-version-resource.rs"]
mod windows_version_resource;

fn main() {
    windows_version_resource::compile(
        "orbitchat-update",
        "Flint native updater",
        "../packaging/windows-version-resource.rs",
    )
    .expect("compile the Flint updater Windows version resource");
}
