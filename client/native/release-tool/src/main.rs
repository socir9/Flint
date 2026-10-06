//! Credential-isolated metadata tool. Only public paths/options are argv.
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{SigningKey, pkcs8::DecodePrivateKey};
use orbitchat_update_core::{Error, Result, config};
use std::{collections::BTreeMap, fs, path::Path};
use zeroize::Zeroizing;
fn fail(message: &'static str) -> Error {
    Error::new("release", message)
}
fn main() {
    if let Err(error) = run() {
        eprintln!(
            "{}",
            serde_json::json!({"status":"error","code":error.code,"message":error.message})
        );
        std::process::exit(1)
    }
}
fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--build-info") {
        println!(
            "{}",
            serde_json::json!({"name":"OrbitChat release authority","version":env!("CARGO_PKG_VERSION"),"runtime":"Rust","javascript_runtime":false})
        );
        return Ok(());
    }
    let action = args.first().ok_or_else(|| fail("Missing release action"))?;
    let mut options = BTreeMap::new();
    for pair in args[1..].chunks(2) {
        if pair.len() != 2
            || !pair[0].starts_with("--")
            || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            return Err(fail("Invalid or duplicate release argument"));
        }
    }
    let get = |name: &str| {
        options
            .get(name)
            .copied()
            .ok_or_else(|| fail("Required public release argument missing"))
    };
    let config = config::parse_public(&fs::read(get("--config")?)?)?;
    let windows = options.get("--windows").map(Path::new);
    let arch = options.get("--arch").map(Path::new);
    match action.as_str() {
        "verify-manifest" => {
            let bytes = fs::read(get("--manifest")?)?;
            let verified = orbitchat_update_core::manifest::verify(
                &bytes,
                &config.trust()?.ok_or_else(|| fail("No public trust"))?,
                chrono::Utc::now(),
            )?;
            println!(
                "{}",
                serde_json::json!({"status":"verified","version":verified.payload().release_version,"manifest_sha256":orbitchat_release::sha256(&bytes)})
            );
        }
        "verify-windows-file" => {
            if options
                .keys()
                .any(|name| !matches!(*name, "--config" | "--file"))
            {
                return Err(fail("Unknown Windows verification argument"));
            }
            if !matches!(
                config.profile,
                config::Profile::Production | config::Profile::PrivateSelfSigned
            ) {
                return Err(fail(
                    "Trusted Windows bootstrap requires production/private policy",
                ));
            }
            let policy = config
                .windows_publisher
                .as_ref()
                .ok_or_else(|| fail("Missing Windows publisher"))?;
            let file = Path::new(get("--file")?);
            orbitchat_update_core::authority::verify_windows_file_for_profile(
                file,
                policy,
                config.profile,
            )?;
            println!(
                "{}",
                serde_json::json!({"status":"OS-valid","profile":config.profile.as_str(),"file":file,"bytes":fs::metadata(file)?.len(),"sha256":orbitchat_release::sha256(&fs::read(file)?)})
            );
        }
        "manifest" | "sign-fixture" | "refresh-manifest" => {
            if options.keys().any(|name| {
                !matches!(
                    *name,
                    "--config"
                        | "--windows"
                        | "--arch"
                        | "--version"
                        | "--minimum"
                        | "--key-id"
                        | "--hours"
                        | "--output"
                        | "--payload"
                        | "--key-source"
                        | "--previous-manifest"
                )
            }) {
                return Err(fail("Unknown signing argument"));
            }
            if action == "sign-fixture" && config.profile != config::Profile::Fixture {
                return Err(fail("Fixture payload signing is forbidden in production"));
            }
            // Single-threaded credential collection precedes verifier subprocesses.
            let material = Zeroizing::new(
                match options
                    .get("--key-source")
                    .copied()
                    .unwrap_or("environment")
                {
                    "stdin" => {
                        use std::io::Read;
                        let mut input = String::new();
                        std::io::stdin().take(16385).read_to_string(&mut input)?;
                        if input.len() > 16384 {
                            return Err(fail("Signing credential input exceeds bound"));
                        }
                        input
                    }
                    "environment" => std::env::var("ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64")
                        .map_err(|_| fail("Metadata signing credentials unavailable"))?,
                    _ => return Err(fail("Unknown signing credential source")),
                },
            );
            unsafe {
                std::env::remove_var("ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64");
            }
            let der = Zeroizing::new(
                STANDARD
                    .decode(material.as_bytes())
                    .map_err(|_| fail("Metadata signing material invalid"))?,
            );
            let key = SigningKey::from_pkcs8_der(&der)
                .map_err(|_| fail("Metadata signing material invalid"))?;
            let signed = if action == "manifest" {
                let version = get("--version")?
                    .parse()
                    .map_err(|_| fail("Invalid release version"))?;
                let minimum = get("--minimum")?
                    .parse()
                    .map_err(|_| fail("Invalid minimum version"))?;
                let hours = options
                    .get("--hours")
                    .map(|value| value.parse())
                    .unwrap_or_else(|| {
                        Ok(orbitchat_release::default_validity_hours(config.profile))
                    })
                    .map_err(|_| fail("Invalid validity window"))?;
                orbitchat_release::create_platforms(
                    &config,
                    &key,
                    get("--key-id")?,
                    orbitchat_release::ReleaseSpec {
                        version: &version,
                        minimum: &minimum,
                        hours,
                    },
                    windows,
                    arch,
                )?
            } else if action == "refresh-manifest" {
                orbitchat_release::refresh_manifest(
                    &config,
                    &key,
                    get("--key-id")?,
                    &fs::read(get("--previous-manifest")?)?,
                    options
                        .get("--hours")
                        .map(|value| value.parse())
                        .unwrap_or_else(|| {
                            Ok(orbitchat_release::default_validity_hours(config.profile))
                        })
                        .map_err(|_| fail("Invalid validity window"))?,
                )?
            } else {
                use ed25519_dalek::{Signer, pkcs8::EncodePublicKey};
                let id = get("--key-id")?;
                let public = key
                    .verifying_key()
                    .to_public_key_der()
                    .map_err(|_| fail("Signing material invalid"))?;
                if config.trust()?.unwrap().keys.get(id).map(Vec::as_slice)
                    != Some(public.as_bytes())
                {
                    return Err(fail("Fixture key does not match public trust"));
                }
                let payload: serde_json::Value =
                    serde_json::from_slice(&fs::read(get("--payload")?)?)
                        .map_err(|_| fail("Invalid fixture payload"))?;
                let signature =
                    key.sign(&orbitchat_update_core::manifest::canonical_json(&payload)?);
                serde_json::to_vec(&serde_json::json!({"keyId":id,"payload":payload,"signature":STANDARD.encode(signature.to_bytes())})).map_err(|_|fail("Invalid fixture envelope"))?
            };
            let output = Path::new(get("--output")?);
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output)?;
            use std::io::Write;
            file.write_all(&signed)?;
            file.sync_all()?;
            println!(
                "{}",
                serde_json::json!({"status":"signed","sha256":orbitchat_release::sha256(&signed),"profile":config.profile.as_str()})
            );
        }
        "publish" | "publish-rollback" | "publish-current" => {
            if options.keys().any(|name| {
                !matches!(
                    *name,
                    "--config"
                        | "--windows"
                        | "--arch"
                        | "--manifest"
                        | "--feed-dir"
                        | "--expected-current-sha256"
                )
            }) {
                return Err(fail("Unknown publication argument"));
            }
            let signed = fs::read(get("--manifest")?)?;
            if action == "publish-current" {
                orbitchat_release::publish_current(
                    &config,
                    &signed,
                    Path::new(get("--feed-dir")?),
                    get("--expected-current-sha256")?,
                )?;
            } else if action == "publish-rollback" {
                orbitchat_release::publish_rollback(
                    &config,
                    &signed,
                    Path::new(get("--feed-dir")?),
                    get("--expected-current-sha256")?,
                )?;
            } else {
                orbitchat_release::publish_platforms(
                    &config,
                    &signed,
                    windows,
                    arch,
                    Path::new(get("--feed-dir")?),
                    options.get("--expected-current-sha256").copied(),
                )?;
            }
            println!(
                "{}",
                serde_json::json!({"status":"published","profile":config.profile.as_str(),"manifest_sha256":orbitchat_release::sha256(&signed)})
            );
        }
        _ => return Err(fail("Unknown release action")),
    }
    Ok(())
}
