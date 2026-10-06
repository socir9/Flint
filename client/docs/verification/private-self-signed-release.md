# PRIVATE SELF-SIGNED RELEASE FOR TWO TRUSTED HOSTS

This is an explicitly private release profile, not a public CA release or fixture
trust. Public production remains timestamp-required and rejects self-signed leaves.
The private profile still requires actual OS-valid Authenticode, exact publisher
and certificate bytes/pins in both CurrentUser Root and TrustedPublisher, RSA3072,
SHA256, CodeSigning-only EKU, DigitalSignature-only KU, CA=false and current validity.
It never trusts all self-signed certificates or accepts unsigned application/helper.

## Signing computer and material

Provision with reviewed scripts on the signing computer:

```powershell
$privateDir=Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/20261006'
pwsh -NoProfile -File client/native/scripts/private-release-material.ps1 -Action initialize-key -Directory $privateDir
pwsh -NoProfile -File client/native/scripts/private-release-material.ps1 -Action create-certificate -Directory $privateDir
```

Creation refuses existing material, links, Git checkout paths and shared ACLs.
The real RSA private key is a non-exportable software CNG user key in CurrentUser/My.
No PFX is needed or created; private-profile signing refuses PFX/exportable/machine
keys. Do not copy this private key to the second computer. The real Ed25519 private
key is encrypted with CurrentUser DPAPI in the protected outside-repository directory,
only the current user and SYSTEM can read it. The provider emits only into a captured
anonymous pipe; never invoke emit-key directly in a terminal/log/transcript. Creation
and tests never write plaintext private PEM/PKCS8, passwords or key values to disk.

Current public certificate: CN=OrbitChat Private Release, thumbprint
2A249F8D5F61A1D1044DFEFF062749295B651F16, RSA3072, SHA256, two-year validity.
The exact public CER and real Ed25519 SPKI are in client/native/private-release/.
The local test policy uses HTTPS localhost:48443. For deployment, the operator must
review a stable HTTPS feed URL reachable from BOTH computers and compile both app
and helper with that PUBLIC policy. There is no runtime feed/key override.
The private signing key is not a fixture or public-production key.

## Both Windows hosts: install, verify, remove public trust

Verify the thumbprint/CER SHA256 through an independent trusted channel first.
The public certificate SHA256 is
65B9D49A32ADDFB35B9A9F93B019DA6C124562C0412718ED06F66B8B3F4E55AE.
On each target USER account:

```powershell
$cer='PATH_TO_PUBLIC/OrbitChat-Private-CodeSigning.cer'
$thumb='2A249F8D5F61A1D1044DFEFF062749295B651F16'
pwsh -NoProfile -File private-release-trust.ps1 -Action Install -Certificate $cer -Thumbprint $thumb
pwsh -NoProfile -File private-release-trust.ps1 -Action Verify -Certificate $cer -Thumbprint $thumb
# Explicit revocation/uninstall only when intended:
pwsh -NoProfile -File private-release-trust.ps1 -Action Remove -Certificate $cer -Thumbprint $thumb
```

The installer verifies the exact public CodeSigning leaf/self-signature and touches
only that certificate in CurrentUser Root/TrustedPublisher. No LocalMachine store
or unrelated certificate/key changes. Remove never deletes CurrentUser/My private
material. The second host receives CER, public policy and signed distribution only.
Local host trust/install/remove/reinstall and cryptographic signed-file rejection
were executed. The second physical host is NOT RUN until the operator supplies
access or executes this exact procedure. Do not infer its PASS from the local host.

## One canonical release

Build unsigned native Windows/Arch packages with the same reviewed public policy:
ORBITCHAT_UPDATE_TRUST_FILE=absolute public-trust JSON. Keep all credentials absent
during Cargo, SDK setup, packaging and source/provenance checks. Then use the existing
canonical release-native.py with --private-key-provider pointing to the protected
DPAPI directory. It accepts the reviewed private branch/integration or an explicit
release tag only for this profile; public-production ref rules are unchanged.

```powershell
python client/native/scripts/release-native.py --unsigned-windows UNSIGNED_ZIP --arch ARCH_PACKAGE --public-trust PUBLIC_JSON --key-id orbitchat-private-20261006 --version 0.1.1 --minimum 0.1.0 --source-ref refs/heads/integration --output artifacts/private-release-0.1.1 --feed-dir OWNED_FEED --private-key-provider $privateDir --expected-current-sha256 PREVIOUS_POINTER_SHA256
```

Unsigned -> CNG sign owned app/helper -> OS verify -> repackage/inventory -> final
provenance -> isolated reviewed DPAPI provider -> Ed25519 metadata -> immutable
objects/CAS current-pointer -> client verification/install/restart. Vendor DLLs are
unchanged and covered by complete package hashes. Private mode deliberately has
no TSA, never claims a public timestamp; expired certificate/package is rejected.
Public production retains SHA256/RFC3161 and its separate credential policy.
HTTPS TLS certificate trust is separate from this CodeSigning-only certificate.
No automatic Caddy/firewall/router/production operations are performed.

## Rotation, key loss and recovery

Rotate well before the two-year expiry and supported rollback window. Distribute
new public CER to both USER accounts; verify pins out-of-band. First ship a bridge
build signed with the OLD certificate and metadata key, embedding old+new pins/keys.
Only then switch to the new certificate/key. Publisher verifies candidate against
both installed and new certificate policies and preserves profile identity. Retain
old public trust and authenticated old packages through the rollback window.
Never overwrite immutable version packages or downgrade the current pointer.
Renew retained rollback metadata via existing signed-time-only CAS operation.

If the CNG key/DPAPI user profile is lost, it is not recoverable by exporting this
non-exportable key. Keep the machine/user secure; restore only a legitimate Windows
recovery backup if available, or provision new keys and manually bootstrap both
hosts with verified CER/policy/new increasing-version signed packages. If a key is
compromised, stop publication, remove only its exact public trust on both accounts,
and perform this verified manual bootstrap; do not weaken signature checks.

Interrupted updates retain the verified previous package/journal. Normal startup
recovery or the recognized helper restores/starts it. Actual new readiness binds
PID, nonce, version, trust identity and profile; failure rolls back. Never erase
unknown staging or manually replace a running installation.

## Test Evidence

All active validation is LOCAL. No hosted dispatch/rerun/build/test or artifact
cleanup. Actual signed N=0.1.0/N+1=0.1.1 Release packages are prepared without metadata
credentials, then private HTTPS E2E uses actual CNG signatures and the real DPAPI
Ed25519 key. Preparatory dirty-source attempts remain separate from final SHA.
The first clean signed Windows attempt on c607f12 completed the original ten
cases, then the unsigned-package harness timed out. The genuine controller had
rejected Authenticode before spawning the independent helper, leaving a
`prepared` journal. The harness incorrectly awaited a completed installation.
The corrected assertion requires exactly one prepared transaction, no helper
acknowledgement, a real candidate download, and unchanged installed app/helper
hashes. A regression also rejects a started journal or altered installed image.
This failed attempt remains in `artifacts/private-final-windows`; it is not PASS.
The focused regression (`private-handoff-regression`) exited 0 with all six
new negative cases: unsigned, other trusted certificate, modified executable,
unknown metadata key, expired metadata and replayed metadata. Its packages are
from c607f12 and its harness is an uncommitted diagnostic; it does not replace
the final clean-SHA run. Independent review found no Critical/Important issues
in this assertion or the Arch wrapper's invocation-owned container cleanup fix.
The pre-freeze Arch diagnostic (`private-arch-regression`) also exited 0:
all ten real pacman/Ed25519 lifecycle cases plus uninstall. The corrected wrapper
removed only its own randomized guest and retained shared build volumes. This
dirty-source diagnostic likewise remains separate from final clean-SHA evidence.

Final commands/process exits are recorded by run-local-matrix.py Windows1/2,
Arch1/2, Integration1/2 plus the private prepared/prebuilt E2E receipts. Their complete
process manifests and final PR report determine PASS; this procedure alone is not
proof of final acceptance. Physical GPU/media/Wayland/OS assistive and second-host
acceptance are distinct from headless/private guest tests.

Never commit PFX/P12, private PEM/PKCS8, DPAPI blobs, passwords, tokens or private
certificate/key backups. .gitignore is a last guard, not permission to put private
material in a checkout. Public CER/SPKI/pins may be shared and committed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/test_private_release_key.py",
      "environment": "Local Windows DPAPI; owned outside-Git protected temporary directories",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process stdout exit0; 2 tests incl isolated provider",
      "reason": "Actual encryption/public-key derivation and no-overwrite/path guards"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/test_private_release_source.py",
      "environment": "Local Windows owned temporary git checkout; harmless provider marker only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process stdout exit0; 1 test",
      "reason": "Unreviewed source cannot invoke DPAPI provider"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked -p orbitchat-update-core --test authority real_private_self_signed_fixture_requires_exact_policy_and_digest -- --ignored --exact",
      "environment": "Actual RSA3072 private CNG certificate; exact public CurrentUserRoot+TrustedPublisher; signed real PE",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/private-release-initial/authority-leaf-policy-green.log",
      "reason": "Actual private OS signature accepted; wrongpin/publisher/timestamp/publicproduction/tamper rejected"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked -p orbitchat-update-core --test authority real_private_self_signed_fixture_without_explicit_store_trust_is_rejected -- --ignored --exact",
      "environment": "Only owned public certificate removed then restored; My key retained",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/private-release-initial/missing-trust-negative.log",
      "reason": "Exit0; no blanket self-signed trust"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Final private Arch prepare/prebuilt E2E and run-local-matrix.py arch 1/2",
      "environment": "Owned local Arch Docker; required final clean source",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Final process manifests determine the final result",
      "reason": "Documentation records focused pre-freeze evidence; final full commands are pending here and reported by matched final SHA"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Install/verify exact public trust on second physical target host",
      "environment": "Second host/access not supplied",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Public CER and private-release-trust.ps1 ready",
      "reason": "Do not infer second-host trust from local acceptance"
    }
  ],
  "limitations": [
    "Focused measured evidence precedes final clean SHA; final full matrix/E2E status is authoritative in final process manifests and PR.",
    "Private flow is not a public CA certificate/TSA release.",
    "Second physical host and permanent two-host HTTPS feed require operator endpoint/access.",
    "Physical media/GPU/Wayland/OS acceptance and numeric coverage remain separately tracked."
  ]
}
```
