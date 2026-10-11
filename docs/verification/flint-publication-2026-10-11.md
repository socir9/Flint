# Flint 0.2.1 publication — 2026-10-11

[PR #157](https://github.com/socir9/OrbitChat/pull/157) merged into `integration` as
`e2d3614621f73304faa1368cb5cf6712991aff44`. UI uses the supplied Flint design and
24-hour HH:MM. The signed Windows/Arch update feed now serves 0.2.1.

Existing API received only the reviewed receiver-capabilities fields, verified
ready with zero participants and unchanged LiveKit/Postgres/MinIO/Redis IDs.
Original API image and rollback override remain available. Client publication
used the existing signature/CAS mechanism as scr; shared HTML ownership was
preserved, and changed OrbitChat feed objects restored to root. Current prior
0.2.0 and older 0.1.14 signed rollback manifests are retained and verified.

Full application/build/failed-attempt evidence is in
[the implementation report](flint-ui-2026-10-11.md). Publication receipts are
[server](flint-ui-evidence/SERVER_PUBLICATION.json) and
[public HTTPS](flint-ui-evidence/PUBLICATION_READBACK.json).

## Public readback

```json
{
  "schema": 1,
  "result": "PASS",
  "release": "0.2.1",
  "pr": 157,
  "merge_commit": "e2d3614621f73304faa1368cb5cf6712991aff44",
  "manifest": {
    "url": "https://ghostdrive.zapto.org/native/native-update-manifest.json",
    "bytes": 988,
    "sha256": "9e38eb297f1becb4e58121fa74e7f6a8a46073d7570771c8c358b1de764f7a42",
    "sha512": "qoy8Wh4JlrQ6QozEbv2cqyxKxfX5pnB/CcAD7bTG/Pm25amk4EXvvP/6iYwo/AabKxUa1pdWN6WS4Ie1lkjpcA=="
  },
  "artifacts": {
    "linux-pacman": {
      "url": "https://ghostdrive.zapto.org/native/releases/0.2.1/orbitchat-rust-0.2.1-1-x86_64.pkg.tar.zst",
      "bytes": 32369712,
      "sha256": "c6e193e2b92b602f3ff703b88697dc7f14893d4a1e5b498c7345142da8ae0847",
      "sha512": "6GU8ESgxvdtivSbqF5HYtsp11TwUFKwd57d+UWRhzClXVPH3iu9Oysxnk9O9mYg+gRLaXCtyE2gVvFncHhNaWw=="
    },
    "windows-zip": {
      "url": "https://ghostdrive.zapto.org/native/releases/0.2.1/OrbitChat-Rust-0.2.1-native-runtime-windows-x86_64.zip",
      "bytes": 166822579,
      "sha256": "ab871aba76dcd791a2d0410c5fdfbda751ba4050374351e2da14ed58c37305cf",
      "sha512": "WC0MXYC1H9wqmebJDUvbXX53ydAeJVWZLoiNqYwinSKEpERJM2dYRe01QUM4cWq+S9e3Mnj3eSRUkFknNpocew=="
    }
  },
  "rollback": {
    "0.2.0": {
      "url": "https://ghostdrive.zapto.org/native/releases/0.2.0/native-update-manifest.json",
      "bytes": 982,
      "sha256": "c8651e87d1e0e838cc1f87f834695c89d9557ce602b770c660a3ec42832360a0",
      "sha512": "jy3uKoySrly81zigUtLCdbFv9sMNyUpPGA471A0ydufYSruvYRxeoTNeijgTXKKIvFlk3gjRWqhi69LXsWlybQ=="
    },
    "0.1.14": {
      "url": "https://ghostdrive.zapto.org/native/releases/0.1.14/native-update-manifest.json",
      "bytes": 986,
      "sha256": "86bcc5d80989acf752c6a4b66403a777902569f22da2faa6d85dfdb27f7da926",
      "sha512": "qQvVwi+Sms2aQeS3QGmbpUVbIMvJT8pE2apKheD7YH8k63Bnk6UplP70FEa7sus4QhYvS3FXW9P2IiN8AIB8XA=="
    }
  },
  "backend_readiness": {
    "status": "ready",
    "components": {
      "database": {
        "status": "ready",
        "detail": null
      },
      "redis": {
        "status": "ready",
        "detail": null
      },
      "storage": {
        "status": "ready",
        "detail": null
      },
      "livekit": {
        "status": "ready",
        "detail": null
      }
    }
  },
  "limitations": [
    "Public HTTPS readback from Windows on local LAN, not an independent internet RTC peer or installed graphical update."
  ]
}
```

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe 'I:/orbi chat/.codex/flint-ui-task/publish-client.py'",
      "environment": "Windows supervisor using SSH/HTTPS; no host GUI/media; server publication executed on Linux",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-evidence/client-publication-process.json",
      "reason": "Initial root invocation was rejected because shared HTML ancestor belongs to scr. Publisher ran as authorized operator with checks intact; only OrbitChat feed objects were temporarily owned and exact root ownership restored."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe 'I:/orbi chat/.codex/flint-ui-task/publish-client.py'",
      "environment": "Windows supervisor using SSH/HTTPS; no host GUI/media; server publication executed on Linux",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-evidence/client-publication-process-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe 'I:/orbi chat/.codex/flint-ui-task/public-readback.py'",
      "environment": "Windows supervisor using SSH/HTTPS; no host GUI/media; server publication executed on Linux",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-evidence/public-readback.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "infrastructure",
      "command": "1. Stage verified Windows ZIP, Arch package and signed manifests on 192.168.1.16. 2. Run existing activate-native-feed.py dry-run then --activate with exact prior SHA256. 3. Restore exact original feed/release/history/lock owners and root ownership of new release/pointer. 4. Read back 0.2.1 and retained 0.2.0/0.1.14 manifests.",
      "environment": "Authorized scr SSH operator; existing Linux CAS/signature publisher; root-owned public feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-evidence/SERVER_PUBLICATION.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions hosted release/platform acceptance",
      "environment": "GitHub CI",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none \u2014 owner requested skip",
      "reason": "Owner explicitly requested ignoring GitHub Actions/CI; publication uses actual local Windows/Linux evidence."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions hosted release/platform acceptance",
      "environment": "GitHub CI",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none \u2014 owner requested skip",
      "reason": "Owner explicitly requested ignoring GitHub Actions/CI; publication uses actual local Windows/Linux evidence."
    }
  ],
  "limitations": [
    "GitHub Actions/CI skipped at explicit owner request; no hosted CI result claimed.",
    "Only synthetic CPU H.264/AV1 transport validated; HEVC unavailable with tested H.264 fallback. Physical devices, GPU, internet RTC, 120 FPS and installed graphical upgrades NOT RUN.",
    "Public HTTPS download hashes verified from local Windows/LAN; not independent external-network acceptance."
  ]
}
```
