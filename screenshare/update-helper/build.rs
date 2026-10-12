#[path = "../packaging/windows-version-resource.rs"]
mod windows_version_resource;

fn main() {
    windows_version_resource::compile(
        "orbitchat-update",
        "OrbitChat native updater",
        "../packaging/windows-version-resource.rs",
    )
    .expect("compile the OrbitChat updater Windows version resource");
}
