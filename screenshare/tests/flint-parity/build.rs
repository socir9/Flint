use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-env-changed=FLINT_REFERENCE_ROOT");
    println!("cargo:rerun-if-env-changed=FLINT_CODEQL_EXTRACT");
    let reference = env::var_os("FLINT_REFERENCE_ROOT").map(PathBuf::from);
    let extraction = reference.is_none() && env::var("FLINT_CODEQL_EXTRACT").as_deref() == Ok("1");
    assert!(
        reference.is_some() || extraction,
        "Set FLINT_REFERENCE_ROOT to the extracted flint-gui.zip directory"
    );
    println!("cargo:rustc-env=FLINT_PARITY_EXTRACT_ONLY={extraction}");
    let client = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut layouts = vec![("desktop", &client, false), ("mobile", &client, true)];
    let mut controls = vec![("actual_zip", &client)];
    if let Some(reference) = &reference {
        layouts.extend([
            ("desktop_reference", reference, false),
            ("mobile_reference", reference, true),
        ]);
        controls.push(("reference_zip", reference));
    } else {
        // Give the extractor the real local UI types without requiring the external archive.
        // The resulting executable refuses every comparison, including --zip-controls.
        for (name, module) in [
            ("desktop_reference", "desktop"),
            ("mobile_reference", "mobile"),
            ("reference_zip", "actual_zip"),
        ] {
            fs::write(
                output.join(format!("{name}.rs")),
                format!("pub use crate::{module}::*;"),
            )
            .unwrap();
        }
    }
    for (name, root, mobile) in layouts {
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
    // Verify the new reference controls independently of production transport
    // additions and previous device-specific UI repairs.
    for (name, root) in controls {
        let root = root.to_string_lossy().replace('\\', "/");
        let source = format!(
            r#"
            import {{ IncomingCall, IncomingCallSize }} from "{root}/ui/incoming-call.slint";
            import {{ MessageAlignment }} from "{root}/ui/message-alignment.slint";
            import {{ Theme }} from "{root}/ui/widgets.slint";
            import {{ CustomTheme }} from "{root}/ui/theme-data.slint";
            export {{ Theme, CustomTheme }}
            export component ZipControls inherits Window {{
                in-out property <int> view;
                in-out property <float> size-percent: 100;
                default-font-family: "sans-serif"; background: Theme.background;
                if view == 0: MessageAlignment {{ x: 30px; y: 30px; width: parent.width - 60px; }}
                if view == 1: IncomingCallSize {{ x: 30px; y: 30px; width: parent.width - 60px; size-percent <=> root.size-percent; }}
                if view == 2: IncomingCall {{ width: parent.width; height: parent.height; size-percent: root.size-percent; preview: true; contact: {{id:"fixture", name:"Synthetic peer", avatar:@image-url("{root}/ui/avatars/alex.svg"), presence:"online", unread:0}}; }}
            }}"#
        );
        let path = output.join(format!("{name}.slint"));
        fs::write(&path, source).unwrap();
        slint_build::compile_with_config(
            &path,
            slint_build::CompilerConfiguration::new().with_style("native".into()),
        )
        .unwrap();
    }
}
