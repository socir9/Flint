# OrbitChat 0.1.1 release verification

The product and updater helper use Cargo version `0.1.1`. Windows app/helper PE
version resources derive from Cargo before signing; Inno derives its version
from the verified runtime ZIP. Arch uses `pkgver=0.1.1`, `pkgrel=1`.

Use the preserved, qualified `0.1.0-b82ef0c` installer as the historical baseline.
Do not rebuild a purported 0.1.0 baseline from the 0.1.1 source. Current-only
preparation builds the committed version without rewriting Cargo inputs.

The isolated updater test and live updater test are separate. The live harness
uses the compiled `https://ghostdrive.zapto.org/native/` policy and forbids the
isolated transport flag. Runtime version is checked independently of the
original installer's retained registration/uninstaller identity.

Generic CI uses disabled updater trust and its `--verify-updater` diagnostic.
For a private configured build, `verify.py --private-runtime --public-trust FILE`
checks the compiled app/helper policy and the deliberate rejection of that
disabled-only diagnostic. This negative guard is not a successful update test:
the separate real signed installed update and LIVE acceptance remain required.

Windows fixture storage uses an exclusively owned OS-temp MinIO directory.
The workspace-volume fixture rejected the genuine multipart request with
`HTTP 507 / XMinioStorageFull`; relocating only fresh fixture data restored the
actual Rust upload test, while preserving MinIO's reserve guard and historical
data. Cleanup verifies directory identity and confirmed process termination.

The isolated Arch pacman transaction test compiles its fixture helper without
the private policy environment: its deliberately synthetic fixture-profile
executables are not the shipped app/helper. The installed release package is
verified independently against its exact producer bytes and private policy.

Hosted CI is not used for validation. Final process evidence, signed payload
receipts, public download hashes and server rollback/health receipts belong in
the immutable `I:\OrbitChat-Releases\0.1.1-<source-sha>` directory. A successful
release requires the actual installed 0.1.0 client to update and restart from
the public endpoint, after signature and hash verification.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python -m unittest discover -s native/scripts -p test_*version*.py",
      "environment": "Local Windows Rust/MSVC/Windows SDK; client working directory",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/live-0.1.1-start",
      "reason": "Three tests exited 0, including real SDK resource compilation and OS PE version inspection."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/test_private_release_source.py",
      "environment": "Local Windows; temporary dirty repository; no real signing credentials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/live-0.1.1-start",
      "reason": "Dirty source rejected before the key provider ran; exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Final makepkg/pacman/runtime/updater matrix",
      "environment": "Controlled local Arch Docker environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Final release process receipts",
      "reason": "Release execution evidence must be read from the final immutable release report, rather than inferred from these implementation tests."
    }
  ],
  "limitations": ["This source document specifies the release protocol; implementation tests alone do not prove live publication."]
}
```
