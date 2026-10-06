# Native Windows installation

The Windows desktop package uses one Inno Setup installer, built from the already
signed canonical Rust/Slint runtime ZIP. The updater feed continues to publish ZIP
distributions. Building Setup does not publish a feed or change production services.

The stable per-user AppId is `06A61DE5-408C-46E3-8688-98F6C342A80A`. The default root
is `%LOCALAPPDATA%\Programs\OrbitChat`; an explicit local `/DIR` is supported for
isolated acceptance. The complete managed payload lives in `runtime`. The signed
uninstaller, Inno logs, icon and four installer bootstrap files live in `uninstall`.
The bootstrap is the same native update helper plus its three canonical CRT files;
it contains no second updater. Embedded byte sizes and SHA256 values are checked
before copying it to the private Inno temporary directory and before execution.

Inno creates the current-user Installed Apps entry with native package version,
publisher, installation location and icon. Start Menu and optional Desktop
shortcuts target `runtime\orbitchat.exe`, use `OrbitChat.Native` as their AUMID,
and set the runtime working directory. Interactive launch is unchecked by default;
silent installation never launches the application. Existing native AppData
profiles, sessions and preferences remain outside the installation namespace.

Setup refuses a root-level legacy OrbitChat executable before any installation
mutation, including a parent which already contains a nested native marker.
Choose a fresh path or handle the older installation explicitly; Setup never
uninstalls the older client or adopts its directory ownership. Development and
final receipt requirements are recorded in
[local validation](windows-installer-validation.md) and
[independent review](windows-installer-review.md).

## Install, trust and remove

1. Verify and explicitly trust the supplied **public CER** on each controlled PC.
2. Run the signed `OrbitChat-Setup-0.1.0-x86_64.exe`, choose the local path and
   optional Desktop shortcut, and finish installation.
3. Launch OrbitChat from Start Menu. Remove it later through Installed Apps or
   the signed executable in the installation's `uninstall` directory.

For this private release, the expected subject is `CN=OrbitChat Private Release`
and the thumbprint is `2A249F8D5F61A1D1044DFEFF062749295B651F16`. Check both before
an operator explicitly imports the public certificate. No PFX or private key is
needed on a receiving PC, and Setup never imports certificates:

```powershell
$cer='<supplied OrbitChat public CER path>'
$certificate=[Security.Cryptography.X509Certificates.X509Certificate2]::new((Resolve-Path -LiteralPath $cer).Path)
if ($certificate.Subject -cne 'CN=OrbitChat Private Release' -or
    $certificate.Thumbprint -cne '2A249F8D5F61A1D1044DFEFF062749295B651F16') { throw 'Unexpected public certificate' }
# Explicit operator trust of this exact checked public certificate:
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\CurrentUser\Root
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\CurrentUser\TrustedPublisher
$certificate.Dispose()
$setup='<full signed OrbitChat-Setup-0.1.0-x86_64.exe path>'
$signature=Get-AuthenticodeSignature -LiteralPath $setup
if ($signature.Status -ne 'Valid' -or
    $signature.SignerCertificate.Thumbprint -cne '2A249F8D5F61A1D1044DFEFF062749295B651F16') { throw 'Untrusted Setup' }
& $setup
```

Silent installation never launches the application. From PowerShell:

```powershell
& '<full Setup.exe path>' /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=desktopicon
# /TASKS= omits the Desktop shortcut; Start Menu is always created.
& "$env:LOCALAPPDATA\Programs\OrbitChat\uninstall\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

Run Setup for the newer version over the existing installation to upgrade. Keep
the same installation root. Profiles/session/cache remain in their existing
AppData locations through setup upgrade and default uninstall. A retained empty
installation lock file may remain; it contains no application runtime or profile.
The native updater keeps downloading ZIPs from the embedded
`https://ghostdrive.zapto.org/native/` policy, replaces the `runtime` tree and
preserves its sibling signed uninstaller and shortcuts. Setup itself is a
bootstrap artifact, not an updater feed distribution.

For local installed updater acceptance, an explicit private diagnostic transports
the reviewed Ghostdrive HTTPS URLs to loopback port 48443 while keeping Ghostdrive
TLS/SNI and real signature/hash checks. It changes no host DNS, proxy, trust store,
firewall, production feed or server. Normal startup does not enable it; other
release profiles reject it. The local build harness defaults to one Cargo job;
Windows `CARGO_BUILD_JOBS` or the Arch wrapper's `ORBITCHAT_ARCH_BUILD_JOBS` can set
an explicit job budget for a machine with sufficient available memory.

## Build

Run from `client/native` using a clean committed source checkout:

```powershell
$env:DISABLE_TELEMETRY='1'
$env:SIGNING_CERTIFICATE_THUMBPRINT='<existing approved CurrentUser/My thumbprint>'
python scripts/build-windows-installer.py `
  --package '<canonical signed native-runtime ZIP>' `
  --public-trust '<reviewed public trust JSON>' `
  --output 'artifacts/windows-installer-<unique receipt identity>' `
  --source-sha '<current clean committed SHA>' `
  --authority-tool '<existing orbitchat-release.exe>'
```

The helper build identity must declare `installer_lifecycle: true`. Package version,
application/helper identities and embedded trust must agree; every payload file is
checked against the current native marker. The canonical Rust authority performs
Windows OS verification for the app, helper, Setup and signed uninstaller. Public
production retains CA/timestamp requirements; the explicit private profile retains
exact subject/leaf pins and public-only CurrentUser Root/TrustedPublisher trust.
No certificate is created or imported by this build or installer.

The existing Inno 6.2.2 compiler is pinned to SHA256
`29856cf82d9a993afd7da8f99fb89f24d65ce3271c5b042cf387257c8fd7660f` and the
OS-valid `Open Source Developer, Martijn Laan` certificate
`D08557D0054C36122483EB0EFC58D1B47D72630C`. Its PE version fields report `0.0.0.0`;
the receipt records that actual value and the reviewed distribution version
separately. An alternative `--compiler` path must match the same pin. No compiler
installation is performed by the wrapper.

Compiler signing callbacks copy one owned compiler executable into a temporary
directory with its canonical Setup/uninstaller filename and invoke
`windows-authenticode-sign.ps1 -SigningPurpose installer`. Only the existing
certificate thumbprint environment is forwarded. PFX, password and metadata-key
environment values are removed. Signed bytes are verified and copied back without
editing PE resources. Historical output directories are never replaced.

`installer-source-receipt.json` binds the installer source HEAD and template,
wrapper, callback and canonical signer bytes. `installer-payload-receipt.json`
separately records canonical ZIP/marker hashes, native build identities, signature
results, compiler identity and final Setup/uninstaller hashes. This wrapper does
not assert the payload producer's source SHA; retain its canonical release
provenance separately. `SHA256SUMS.txt`, compiler output and individual signing
receipts remain alongside the generated executables.

An explicit `--allow-dirty-source` produces a preparation receipt. The additional
`--compiler-smoke` permits a previously signed helper lacking lifecycle support
solely to prove compiler/signing integration. Such an output is marked smoke-only:
never install, distribute or treat it as lifecycle acceptance.

## Lifecycle and recovery

Inno holds `{app}\.orbitchat-install.lock` with an exclusive whole-file Windows
lock matching Rust `File::try_lock`. It passes the actual running Inno image from
`GetModuleFileNameW(0)` to the temporary signed helper. The helper verifies that
exact immediate parent image, its own signature and embedded publisher policy.
`SignedUninstaller=yes` also signs Inno's temporary self-copies; no shell is placed
between Inno and the helper. See the [Inno signed-uninstaller documentation](https://jrsoftware.org/ishelp/topic_setup_signeduninstaller.htm).

Before installing or upgrading, native preflight rejects unmanaged runtime files,
unknown directories, changed hashes, path aliases, links and reparse points. It
closes only exact-root application processes, allows a bounded graceful wait and
uses a verified owned process handle for forced shutdown if needed. An active
updater helper blocks the operation. There is no process-name-wide termination.

An existing validated runtime is atomically renamed to
`{app}\.installer-previous\runtime` on the same volume before extraction. The new
complete runtime is validated before the retained tree is cleaned using its own
current marker. Cancellation or failure before that validation retains the failed
new tree at `.installer-failed\runtime` when necessary and restores the complete
previous runtime. Existing retained namespaces block another installer transaction.

After successful new-runtime validation, a failure cleaning the previous tree
keeps the valid new runtime and preserves the retained namespace for inspection.
It is reported in the installer log; the installer does not delete unknown data or
roll back to a partially removed previous runtime. Preserve these directories
until the recorded failure is resolved. The initial implementation still requires
real failure/cancellation acceptance to confirm Inno's event/rollback ordering.

Uninstall calls native cleanup using the current runtime marker, including files
introduced by an updater N+1 release. Windows delete-access guards check every
owned file before removal. Unknown files, links, changed bytes, or held payload
files fail before native cleanup begins. Native cleanup removes only listed files,
the marker and their empty owned directories. Inno removes its own bootstrap,
uninstaller/logs, registry entry and shortcuts. No wildcard removes the whole app
directory or any user-data directory.

## Test Evidence

Evidence recorded during implementation is local and self-reported. Update this
report with final artifact identities and lifecycle commands before release.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"python -m unittest scripts/test_windows_installer.py -v","environment":"Local Windows; existing OS-verified pinned Inno Setup 6.2.2; DISABLE_TELEMETRY=1","result":"PASS","source":"self-reported","artifact":"tool console output","reason":"11 wrapper/callback/compiler tests passed; output-disabled actual production-template compilation creates no runnable installer."},
    {"platform":"Windows","kind":"automated","area":"client","command":"python -m unittest discover -s scripts -p 'test_*.py' -v","environment":"Local Windows; shared native CARGO_TARGET_DIR; DISABLE_TELEMETRY=1","result":"PASS","source":"self-reported","artifact":"tool console output","reason":"Exit 0: 32 passed, 2 skipped; skipped owned-process harness tests require a Linux guest."},
    {"platform":"Windows","kind":"automated","area":"client","command":"python scripts/build-windows-installer.py --package I:/OrbitChat-Releases/0.1.0-21bb4f9/Windows/OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip --public-trust I:/orbi chat/.worktrees/integration-current/client/native/artifacts/delivery-20261006-integration-21bb4f9/public-trust-deployment.json --output artifacts/installer-compiler-smoke-20261006-v4 --authority-tool I:/orbi chat/.worktrees/slint-rust-client/client/native/target/debug/orbitchat-release.exe --compiler-smoke --allow-dirty-source","environment":"Local Windows; existing approved CurrentUser/My CNG thumbprint environment; pinned Inno 6.2.2","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-compiler-smoke-20261006-v4","reason":"Exit 0: Setup and uninstaller OS-valid under exact private policy; exact source-receipt file SHA binding verified. Smoke-only old helper; neither executable was run."},
    {"platform":"Windows","kind":"manual","area":"integration","command":"Install/start/uninstall/reinstall/installer upgrade and installed updater N/N+1 rollback","environment":"Isolated signed private Windows acceptance","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Assigned implementation worker does not execute installers; root acceptance remains required."},
    {"platform":"Linux","kind":"automated","area":"client","command":"python -m unittest scripts/test_windows_installer.py -v","environment":"Not executed","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Windows installer implementation; portable validation cases have not been run on Linux."}
  ],
  "limitations": ["No hosted CI validation.","Initial stub checks, compiler quoting, system PowerShell module path, unsupported UTF8Decode, exact compiler uninstaller temporary filename checks, duplicate/unknown marker fields, and source-receipt byte hashing failed before corrections.","Failed smoke v1/v2 and earlier v3 artifacts are retained; v3 predates final source-drift and receipt-byte fixes. v4 is the final preparation compiler proof.","Final signed lifecycle evidence remains separate from this smoke-only artifact.","Rollback/cancellation, busy files, missing trust, unknown namespace, registry/shortcuts and N+1 uninstall require actual isolated acceptance."]
}
```

Final preparation smoke Setup SHA256:
`0cbe4a26bce265bf5b787ba2ca8574e7cebd9a137dba870e780ce1b04519d214`.
Uninstaller SHA256:
`1d74e5eb989ac862854b2f4e0e78fac3a97b5be76a4262488fdbac2551bbb9e5`.
These identify compiler/signing proof and must not be shipped as a tested installer.
