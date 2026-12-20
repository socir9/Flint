//! OS trust verification is independent of manifest hashes and ZIP inventories.
use crate::{
    Error, Result,
    config::{self, Profile, WindowsPublisher},
};
use std::path::Path;

/// Authenticate both Windows executables before reporting a downloaded package as ready.
/// The immutable, hash-verified ZIP is scanned first; no executable is run here.
#[cfg(windows)]
pub fn verify_windows_download(staged: &crate::download::Staged) -> Result<()> {
    use cap_std::fs::OpenOptionsExt;
    use sha2::{Digest, Sha256};
    use std::{
        io::{Read, Write},
        os::windows::io::AsRawHandle,
    };
    // Keep the same read-only, write/delete-denying handle across both passes.
    let mut package = staged.open_verified_package()?;
    let inventory =
        crate::archive::inspect(&mut package, crate::manifest::Distribution::WindowsZip)?;
    let public = config::public()?;
    if public.profile == Profile::Fixture {
        return Ok(());
    }
    let policy = public
        .windows_publisher
        .as_ref()
        .ok_or_else(|| Error::new("authority", "No Windows publisher policy"))?;
    std::io::Seek::rewind(&mut package)?;
    let scratch = format!("authority-{}", uuid::Uuid::new_v4());
    let directory = crate::fs::create_dir(&staged.dir, &scratch)?;
    let mut archive =
        zip::ZipArchive::new(package).map_err(|_| Error::new("archive", "Invalid Windows ZIP"))?;
    let mut pinned = Vec::with_capacity(2);
    let names = crate::layout::windows_names(|name| inventory.files.iter().any(|f| f.path == name));
    for name in names {
        let mut entry = archive
            .by_name(name)
            .map_err(|_| Error::new("archive", "Windows executable missing"))?;
        let mut file = directory
            .open_with(
                name,
                crate::fs::options().read(true).write(true).create_new(true),
            )?
            .into_std();
        std::io::copy(&mut entry, &mut file)?;
        file.flush()?;
        file.sync_all()?;
        // WinTrust cannot inspect a file with an outstanding write handle.
        // Reopen read-only, deny mutation/deletion and bind bytes to the verified ZIP.
        drop(file);
        let mut options = crate::fs::options();
        options.read(true).share_mode(1);
        let mut file = directory.open_with(name, &options)?.into_std();
        let expected = inventory
            .files
            .iter()
            .find(|entry| entry.path == name)
            .ok_or_else(|| Error::new("authority", "Verified executable inventory missing"))?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        let mut size = 0;
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            size += count as u64;
            hash.update(&buffer[..count]);
        }
        if size != expected.size || format!("{:x}", hash.finalize()) != expected.sha256 {
            return Err(Error::new(
                "authority",
                "Staged executable identity changed",
            ));
        }
        let mut path = vec![0u16; 32768];
        let length = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW(
                file.as_raw_handle(),
                path.as_mut_ptr(),
                path.len() as u32,
                0,
            )
        } as usize;
        if length == 0 || length >= path.len() {
            return Err(Error::new(
                "authority",
                "Cannot bind staged executable path",
            ));
        }
        let path = std::path::PathBuf::from(
            String::from_utf16(&path[..length])
                .map_err(|_| Error::new("authority", "Invalid staged path"))?,
        );
        pinned.push((path, file));
    }
    verify_pair(&pinned[0].0, &pinned[1].0, policy, public.profile)?;
    // A repeat check must not accumulate another pair of large executables.
    // Clean only this successful verifier's scratch files, never the package.
    drop(pinned);
    for name in names {
        let _ = directory.remove_file(name);
    }
    drop(directory);
    let _ = staged.dir.remove_dir(&scratch);
    Ok(())
}

#[cfg(windows)]
fn verify_pair(
    app: &Path,
    helper: &Path,
    policy: &WindowsPublisher,
    profile: Profile,
) -> Result<()> {
    std::thread::scope(|scope| {
        let check = |file: &Path| verify_windows_file_for_profile(file, policy, profile);
        let worker = std::thread::Builder::new().spawn_scoped(scope, move || check(app))?;
        let helper_result = check(helper);
        worker
            .join()
            .map_err(|_| Error::new("authority", "Application verifier failed"))??;
        helper_result
    })
}

pub fn verify_windows_package(root: &Path) -> Result<()> {
    let config = config::public()?;
    match config.profile {
        Profile::Fixture => Ok(()),
        Profile::Development => Err(Error::new(
            "authority",
            "Development builds cannot install production updates",
        )),
        Profile::Production | Profile::PrivateSelfSigned => {
            let policy = config
                .windows_publisher
                .as_ref()
                .ok_or_else(|| Error::new("authority", "Production publisher is not configured"))?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                let [app, helper] = crate::layout::installed(root).map(|name| root.join(name));
                // Pin both files while the two independent OS checks run.
                let pin = |path: &Path| {
                    std::fs::OpenOptions::new()
                        .read(true)
                        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
                        .custom_flags(
                            windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT,
                        )
                        .open(path)
                };
                let _app = pin(&app)?;
                let _helper = pin(&helper)?;
                verify_pair(&app, &helper, policy, config.profile)
            }
            #[cfg(not(windows))]
            verify_windows_file_for_profile(&root.join("orbitchat.exe"), policy, config.profile)
        }
    }
}

/// This public entry point always applies the strict production policy.
pub fn verify_windows_file(file: &Path, policy: &WindowsPublisher) -> Result<()> {
    verify_windows_file_for_profile(file, policy, Profile::Production)
}

#[cfg(not(windows))]
pub fn verify_windows_file_for_profile(
    _file: &Path,
    _policy: &WindowsPublisher,
    _profile: Profile,
) -> Result<()> {
    Err(Error::new(
        "platform",
        "Authenticode requires Windows OS verification",
    ))
}

#[cfg(windows)]
pub fn verify_windows_file_for_profile(
    file: &Path,
    policy: &WindowsPublisher,
    profile: Profile,
) -> Result<()> {
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    if !matches!(profile, Profile::Production | Profile::PrivateSelfSigned)
        || policy.name.is_empty()
        || policy.name.trim() != policy.name
        || policy.name.len() > 256
        || policy.name.chars().any(char::is_control)
        || policy.thumbprints.is_empty()
        || policy.thumbprints.len() > 8
        || policy
            .thumbprints
            .iter()
            .any(|thumb| thumb.len() != 40 || !thumb.bytes().all(|byte| byte.is_ascii_hexdigit()))
        || (profile == Profile::Production && !policy.require_timestamp)
    {
        return Err(Error::new(
            "authority",
            "Incomplete production publisher policy",
        ));
    }
    use std::os::windows::fs::MetadataExt;
    fn hash(file: &Path) -> Result<Vec<u8>> {
        let meta = fs::symlink_metadata(file)?;
        if !meta.is_file()
            || meta.file_attributes() & 0x400 != 0
            || meta.len() == 0
            || meta.len() > 512 * 1024 * 1024
        {
            return Err(Error::new("authority", "Unsafe native executable"));
        }
        let mut input = fs::File::open(file)?.take(meta.len() + 1);
        let mut digest = Sha256::new();
        let mut size = 0;
        let mut buffer = [0; 65536];
        loop {
            let count = input.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            size += count as u64;
            digest.update(&buffer[..count]);
        }
        if size != meta.len() {
            return Err(Error::new(
                "authority",
                "Native executable changed during hashing",
            ));
        }
        Ok(digest.finalize().to_vec())
    }
    // Reject a reparse-point source before resolving its canonical drive path.
    let before = hash(file)?;
    let file = file.canonicalize()?;
    if before != hash(&file)? {
        return Err(Error::new(
            "authority",
            "Native executable identity changed",
        ));
    }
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
        .env("ORBITCHAT_VERIFY_NATIVE_PROFILE", profile.as_str())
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
        || (policy.require_timestamp && !signature.timestamp)
        || !policy
            .thumbprints
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&signature.thumbprint))
        || before != hash(&file)?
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
 $private=$env:ORBITCHAT_VERIFY_NATIVE_PROFILE -ceq 'private-self-signed'
 if(-not $private -and $env:ORBITCHAT_VERIFY_NATIVE_PROFILE -cne 'production'){exit 1}
 $signature=Microsoft.PowerShell.Security\Get-AuthenticodeSignature -LiteralPath $file
 if($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or -not $signature.SignerCertificate){exit 1}
 $certificate=$signature.SignerCertificate
 $sameIssuer=[Convert]::ToBase64String($certificate.SubjectName.RawData) -ceq [Convert]::ToBase64String($certificate.IssuerName.RawData)
 if(-not $private -and ($sameIssuer -or -not $signature.TimeStamperCertificate)){exit 1}
 if($private){
  # A private profile trusts one pinned leaf, never every self-signed certificate.
  if(-not $sameIssuer -or $certificate.PublicKey.Oid.Value -ne '1.2.840.113549.1.1.1' -or $certificate.SignatureAlgorithm.Value -ne '1.2.840.113549.1.1.11'){exit 1}
  $now=[DateTime]::UtcNow
  if($now -lt $certificate.NotBefore.ToUniversalTime() -or $now -gt $certificate.NotAfter.ToUniversalTime()){exit 1}
  $rsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPublicKey($certificate)
  try {if(-not $rsa -or $rsa.KeySize -lt 3072){exit 1}}finally{if($rsa){$rsa.Dispose()}}
  $eku=@($certificate.Extensions | Where-Object {$_.Oid.Value -eq '2.5.29.37'})
  if($eku.Count -ne 1 -or $eku[0].EnhancedKeyUsages.Count -ne 1 -or $eku[0].EnhancedKeyUsages[0].Value -ne '1.3.6.1.5.5.7.3.3'){exit 1}
  $usage=@($certificate.Extensions | Where-Object {$_.Oid.Value -eq '2.5.29.15'});$basic=@($certificate.Extensions | Where-Object {$_.Oid.Value -eq '2.5.29.19'})
  if($usage.Count -ne 1 -or $usage[0].KeyUsages -ne [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature -or $basic.Count -ne 1 -or $basic[0].CertificateAuthority){exit 1}
  $raw=[Convert]::ToBase64String($certificate.RawData)
  foreach($name in @('Root','TrustedPublisher')){
   $store=[Security.Cryptography.X509Certificates.X509Store]::new($name,[Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser)
   try {
    $store.Open([Security.Cryptography.X509Certificates.OpenFlags]::ReadOnly -bor [Security.Cryptography.X509Certificates.OpenFlags]::OpenExistingOnly)
    $matching=@($store.Certificates | Where-Object {$_.Thumbprint -ceq $certificate.Thumbprint -and [Convert]::ToBase64String($_.RawData) -ceq $raw -and -not $_.HasPrivateKey})
    if($matching.Count -ne 1){exit 1}
   }finally{$store.Close()}
  }
  # Windows validates the certificate's own signature against its own public key.
  Microsoft.PowerShell.Utility\Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OrbitChatPrivateCertificateSignature {
 [DllImport("crypt32.dll", SetLastError=true)]
 [return: MarshalAs(UnmanagedType.Bool)]
 public static extern bool CryptVerifyCertificateSignatureEx(IntPtr provider, uint encoding, uint subjectType, IntPtr subject, uint issuerType, IntPtr issuer, uint flags, IntPtr extra);
}
'@
  if(-not [OrbitChatPrivateCertificateSignature]::CryptVerifyCertificateSignatureEx([IntPtr]::Zero,1,2,$certificate.Handle,2,$certificate.Handle,0,[IntPtr]::Zero)){exit 1}
 }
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
 Microsoft.PowerShell.Utility\Add-Type -AssemblyName System.Security
 $cms=[Security.Cryptography.Pkcs.SignedCms]::new();$cms.Decode($blob)
 if($cms.SignerInfos.Count -ne 1 -or $cms.SignerInfos[0].DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1'){exit 1}
 # The CMS signature digest and the PE digest in SpcIndirectDataContent must both
 # use SHA256. Parse bounded DER; do not infer the inner algorithm from the signer.
 if($cms.ContentInfo.ContentType.Value -ne '1.3.6.1.4.1.311.2.1.4'){exit 1}
 function Read-DerValue([byte[]]$bytes,[ref]$position,[int]$limit,[byte]$tag){
  $at=[int]$position.Value
  if($at -lt 0 -or $limit -gt $bytes.Length -or $at+2 -gt $limit -or $bytes[$at] -ne $tag){throw 'Invalid DER tag'}
  $at++;$length=[int]$bytes[$at];$at++
  if($length -ge 128){
   $count=$length -band 127
   if($count -eq 0 -or $count -gt 4 -or $at+$count -gt $limit -or $bytes[$at] -eq 0){throw 'Invalid DER length'}
   $length=0L
   for($i=0;$i -lt $count;$i++){$length=($length*256)+$bytes[$at];$at++}
   if($length -lt 128){throw 'Noncanonical DER length'}
  }
  if($length -gt $limit-$at){throw 'DER exceeds content bound'}
  $end=$at+[int]$length;$position.Value=$end
  [pscustomobject]@{start=$at;end=$end;length=[int]$length}
 }
 $content=$cms.ContentInfo.Content;$position=0
 $outer=Read-DerValue $content ([ref]$position) $content.Length 0x30
 if($position -ne $content.Length){exit 1}
 $position=$outer.start
 $data=Read-DerValue $content ([ref]$position) $outer.end 0x30
 $digest=Read-DerValue $content ([ref]$position) $outer.end 0x30
 if($position -ne $outer.end){exit 1}
 $position=$digest.start
 $algorithm=Read-DerValue $content ([ref]$position) $digest.end 0x30
 $octets=Read-DerValue $content ([ref]$position) $digest.end 0x04
 if($position -ne $digest.end -or $octets.length -ne 32){exit 1}
 $position=$algorithm.start
 $oid=Read-DerValue $content ([ref]$position) $algorithm.end 0x06
 $sha256Oid=[byte[]]@(0x60,0x86,0x48,0x01,0x65,0x03,0x04,0x02,0x01)
 if($oid.length -ne $sha256Oid.Length){exit 1}
 for($i=0;$i -lt $sha256Oid.Length;$i++){if($content[$oid.start+$i] -ne $sha256Oid[$i]){exit 1}}
 if($position -lt $algorithm.end){$nullValue=Read-DerValue $content ([ref]$position) $algorithm.end 0x05;if($nullValue.length -ne 0){exit 1}}
 if($position -ne $algorithm.end){exit 1}
 if(-not $cms.SignerInfos[0].Certificate -or [Convert]::ToBase64String($cms.SignerInfos[0].Certificate.RawData) -cne [Convert]::ToBase64String($certificate.RawData)){exit 1}
 $cms.CheckSignature($true)
 $stamp=@($cms.SignerInfos[0].UnsignedAttributes | Where-Object {$_.Oid.Value -eq '1.3.6.1.4.1.311.3.3.1'})
 $timestamp=[bool]$signature.TimeStamperCertificate -and $stamp.Count -eq 1
 if($stamp.Count -gt 1 -or (-not $private -and -not $timestamp)){exit 1}
 @{name=$certificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName,$false);thumbprint=$certificate.Thumbprint;timestamp=$timestamp}|ConvertTo-Json -Compress
}catch{exit 1}
"#;
