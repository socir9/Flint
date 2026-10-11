use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-env-changed=FLINT_REFERENCE_ROOT");
    let reference = PathBuf::from(
        env::var_os("FLINT_REFERENCE_ROOT")
            .expect("Set FLINT_REFERENCE_ROOT to the extracted flint-gui.zip directory"),
    );
    let client = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, root, mobile) in [
        ("desktop", &client, false),
        ("desktop_reference", &reference, false),
        ("mobile", &client, true),
        ("mobile_reference", &reference, true),
    ] {
        let ui = root.join(if mobile {
            "android/ui/app.slint"
        } else {
            "ui/app.slint"
        });
        slint_build::compile_with_config(
            &ui,
            slint_build::CompilerConfiguration::new()
                .with_style(if mobile { "fluent" } else { "native" }.into()),
        )
        .unwrap();
        fs::copy(output.join("app.rs"), output.join(format!("{name}.rs"))).unwrap();
    }
}
