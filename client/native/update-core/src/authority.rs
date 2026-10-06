//! OS trust verification is independent of manifest hashes and ZIP inventories.
use crate::{
    Error, Result,
    config::{self, Profile, WindowsPublisher},
};
use std::path::Path;

pub fn verify_windows_package(root: &Path) -> Result<()> {
    let config = config::public()?;
    match config.profile {
        Profile::Fixture => Ok(()),
        Profile::Development => Err(Error::new(
            "authority",
            "Development builds cannot install production updates",
        )),
        Profile::Production => {
            let policy = config
                .windows_publisher
                .as_ref()
                .ok_or_else(|| Error::new("authority", "Production publisher is not configured"))?;
            for name in ["orbitchat.exe", "orbitchat-update.exe"] {
                verify_windows_file(&root.join(name), policy)?;
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn verify_windows_file(_file: &Path, _policy: &WindowsPublisher) -> Result<()> {
    Err(Error::new(
        "platform",
        "Authenticode requires Windows OS verification",
    ))
}

#[cfg(windows)]
pub fn verify_windows_file(file: &Path, policy: &WindowsPublisher) -> Result<()> {
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    if policy.name.is_empty() || policy.thumbprints.is_empty() || !policy.require_timestamp {
        return Err(Error::new(
            "authority",
            "Incomplete production publisher policy",
        ));
    }
    let meta = fs::symlink_metadata(file)?;
    use std::os::windows::fs::MetadataExt;
    if !meta.is_file() || meta.file_attributes() & 0x400 != 0 || meta.len() > 512 * 1024 * 1024 {
        return Err(Error::new("authority", "Unsafe native executable"));
    }
    let file = file.canonicalize()?;
    let before = Sha256::digest(fs::read(&file)?);
    // PowerShell's certificate provider does not accept extended-length drive
    // prefixes. Preserve the canonical local identity; never accept a UNC share.
    let display = file.to_string_lossy();
    let local = display.strip_prefix(r"\\?\").unwrap_or(&display);
    if local.as_bytes().get(1) != Some(&b':') || !local.as_bytes()[0].is_ascii_alphabetic() {
        return Err(Error::new(
            "authority",
            "Native signatures require a local drive path",
        ));
    }
    let mut system = vec![0u16; 32768];
    let count = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            system.as_mut_ptr(),
            system.len() as u32,
        )
    } as usize;
    if count == 0 || count >= system.len() {
        return Err(Error::new(
            "authority",
            "Windows system directory unavailable",
        ));
    }
    let powershell = std::path::PathBuf::from(String::from_utf16_lossy(&system[..count]))
        .join("WindowsPowerShell/v1.0/powershell.exe");
    let modules = powershell.parent().unwrap().join("Modules");
    let mut child = Command::new(powershell)
        .args(["-NoProfile", "-NonInteractive", "-Command", VERIFY])
        .env("PSModulePath", modules)
        .env("ORBITCHAT_VERIFY_NATIVE_FILE", local)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(65537).read_to_end(&mut bytes).map(|_| bytes)
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err(Error::new(
                "authority",
                "OS signature verification timed out",
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let bytes = reader
        .join()
        .map_err(|_| Error::new("authority", "OS verifier output failed"))??;
    if !status.success() || bytes.len() > 65536 {
        return Err(Error::new(
            "authority",
            "Native Authenticode trust/digest/timestamp verification failed",
        ));
    }
    #[derive(Deserialize)]
    struct Signature {
        name: String,
        thumbprint: String,
        timestamp: bool,
    }
    let signature: Signature = serde_json::from_slice(&bytes)
        .map_err(|_| Error::new("authority", "Invalid OS signature report"))?;
    if signature.name != policy.name
        || !signature.timestamp
        || !policy
            .thumbprints
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&signature.thumbprint))
        || before != Sha256::digest(fs::read(&file)?)
    {
        return Err(Error::new(
            "authority",
            "Native publisher, certificate or file identity changed",
        ));
    }
    Ok(())
}

#[cfg(windows)]
const VERIFY: &str = r#"
$ErrorActionPreference='Stop'; Set-StrictMode -Version Latest
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
try {
 $file=$env:ORBITCHAT_VERIFY_NATIVE_FILE
 $signature=Get-AuthenticodeSignature -LiteralPath $file
 if($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or -not $signature.SignerCertificate -or -not $signature.TimeStamperCertificate){exit 1}
 # Read one bounded embedded PKCS7; OS trust above verifies its certificate chain.
 $stream=[IO.File]::Open($file,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
 try {
  $reader=[IO.BinaryReader]::new($stream); $stream.Position=0x3c; $pe=$reader.ReadUInt32()
  if($pe -gt $stream.Length-256){exit 1};$stream.Position=$pe
  if($reader.ReadUInt32() -ne 0x4550){exit 1};$stream.Position=$pe+24;$magic=$reader.ReadUInt16()
  $directory=if($magic -eq 0x20b){$pe+24+112+32}elseif($magic -eq 0x10b){$pe+24+96+32}else{exit 1}
  $stream.Position=$directory;$offset=$reader.ReadUInt32();$size=$reader.ReadUInt32()
  if($offset -eq 0 -or $size -lt 8 -or $size -gt 1048576 -or $offset+$size -gt $stream.Length){exit 1}
  $stream.Position=$offset;$length=$reader.ReadUInt32();$revision=$reader.ReadUInt16();$type=$reader.ReadUInt16()
  if($revision -ne 0x200 -or $type -ne 2 -or $length -lt 8 -or $length -gt $size -or (($length+7) -band -8) -ne $size){exit 1}
  $blob=$reader.ReadBytes($length-8);if($blob.Length -ne $length-8){exit 1}
 }finally{$stream.Dispose()}
 Add-Type -AssemblyName System.Security
 $cms=[Security.Cryptography.Pkcs.SignedCms]::new();$cms.Decode($blob)
 if($cms.SignerInfos.Count -ne 1 -or $cms.SignerInfos[0].DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1'){exit 1}
 $stamp=@($cms.SignerInfos[0].UnsignedAttributes | Where-Object {$_.Oid.Value -eq '1.3.6.1.4.1.311.3.3.1'})
 if($stamp.Count -ne 1){exit 1}
 @{name=$signature.SignerCertificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName,$false);thumbprint=$signature.SignerCertificate.Thumbprint;timestamp=$true}|ConvertTo-Json -Compress
}catch{exit 1}
"#;
