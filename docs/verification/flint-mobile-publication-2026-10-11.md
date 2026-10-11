# Flint 0.2.2 publication — 2026-10-11

[PR159](https://github.com/socir9/OrbitChat/pull/159) merged into integration as
`80cb82464dd13e2a75a050e5fb043033cc4b082b`; source commit `60ba5a08aec4e019c38c88855060355884f41755`.
Published the verified Windows/Arch packages through the existing signed CAS
publisher and restored root ownership. Rollback 0.2.1/0.2.0/0.1.14 are retained and
public metadata signatures verified. Backend/API/container configuration is
unchanged; public readiness is ready.

Android dev.flint 0.2.2, versionCode20202, ARM64 APK is 59,339,466 bytes. APK v3
signer is preserved, private key/DPAPI outside Git. Separate immutable mobile feed
is root-owned. Streamed HTTPS bytes match local release and the installed phone
APK exactly. Phone updater reports Version 0.2.2 is installed. Temporary signed
test companion is removed and the disposable account signed out; final app remains.

- [APK](https://ghostdrive.zapto.org/native/android/releases/0.2.2/Flint-0.2.2-arm64.apk)
- [Native desktop manifest](https://ghostdrive.zapto.org/native/native-update-manifest.json)
- [Android manifest](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json)

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python .codex/flint-mobile-task/publish-client.py (SSH password on stdin); existing activate-native-feed.py --expected-current-sha256 9e38eb297f1becb4e58121fa74e7f6a8a46073d7570771c8c358b1de764f7a42 --activate",
      "environment": "Windows11 operator / verified SSH host / Linux static feed / existing signed publisher",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/SERVER_PUBLICATION.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Existing server orbitchat-release verifies both signed platform artifacts and CAS metadata; restore exact feed ownership to root:root",
      "environment": "192.168.1.16 existing native publisher; no backend/container restart",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/SERVER_PUBLICATION.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python .codex/flint-mobile-task/public-readback.py",
      "environment": "LAN public HTTPS stream, no retained duplicate downloads",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/PUBLICATION_READBACK.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python .codex/flint-mobile-task/publish-android.py (SSH password on stdin)",
      "environment": "Verified SSH host, root-owned immutable Android release path; same signed APK; no companion/private files",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/ANDROID_PUBLICATION.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "python .codex/flint-mobile-task/android-readback.py; HTTPS manifest/APK hash/size, adb pm path --user 0 dev.flint, adb sha256sum installed base.apk",
      "environment": "Windows LAN + actual Samsung Android17/API37 USB phone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/ANDROID_READBACK.json"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "On installed dev.flint, open Updates and tap Scan for updates: shows Version 0.2.2 is installed. Sign out only the disposable account and remove only dev.flint.test companion package; final app retained.",
      "environment": "Samsung SM-S938B Android17/API37 ARM64",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/phone-update.png"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions/CI",
      "environment": "GitHub",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none - explicitly skipped",
      "reason": "Owner requested GitHub Actions/CI be ignored."
    }
  ],
  "limitations": [
    "HTTPS readback is from the local LAN, not independent internet RTC acceptance.",
    "Android APK signer/source are verified; Play Store, other phone/OS/ABI and background/camera/screenshare/encoder stress acceptance are not run.",
    "Desktop graphical installed upgrade/pacman lifecycle is not run; host GUI/capture remain prohibited.",
    "Machine local-process manifests and actual instrumentation checks are separate from self-reported PR text."
  ]
}
```
