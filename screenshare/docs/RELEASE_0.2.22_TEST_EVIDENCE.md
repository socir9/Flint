# Recorded task timings

Delivery outcome: [PR184](https://github.com/socir9/OrbitChat/pull/184) merged as
`52ad16f927061f75982e88a52437e73ff4ed397d`. Runtime backend and public native/mobile
feeds are 0.2.22. Additional scoped fixture recheck after this generated timing
snapshot passed five tests (`synthetic-password-fixture.json`). Followup addresses
GitGuardian's two synthetic literal findings; no actual user credential is involved.

Window (explicit task boundaries): 2351.368s; measured command coverage: 831.444s; outside measurements: 1519.925s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| linux-release | 343.241 | PASS |
| android-native | 342.953 | PASS |
| windows-release | 337.297 | PASS |
| windows-installer-owned-output | 58.578 | PASS |
| android-apk | 56.735 | PASS |
| windows-package | 56.172 | PASS |
| backend-deployment | 24.268 | PASS |
| linux-password-unit | 22.902 | PASS |
| client-source-cleanup-additional | 15.544 | PASS |
| publication-activate | 15.448 | PASS |
| client-password-unit | 15.078 | FAIL |
| linux-package | 14.636 | PASS |
| linux-updater-package | 14.088 | PASS |
| client-password-unit-fixed | 10.437 | PASS |
| native-manifest-absolute | 8.093 | PASS |
| client-source-cleanup | 7.732 | PASS |
| openapi-parity | 7.594 | PASS |
| backend-password-unit | 7.438 | PASS |
| public-readback | 6.360 | PASS |
| publication-dry-run | 5.827 | PASS |
| windows-installer | 4.359 | FAIL |
| release-inventory | 3.125 | PASS |
| linux-stage | 2.117 | PASS |
| android-sign | 1.859 | PASS |
| backend-format-no-cache | 0.547 | FAIL |
| backend-format-final | 0.531 | PASS |
| backend-lint | 0.515 | PASS |
| backend-format | 0.485 | FAIL |
| native-manifest | 0.468 | FAIL |
| linux-media | 0.165 | PASS |
| diff-check | 0.078 | PASS |
| linux-ui | 0.064 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\android-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/flint-build-cache/android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\android-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".tmp/release-0.2.22/sign-android.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\android-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.22/backend-deploy.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-deployment.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"ruff\", \"orbitchat-issue167-backend:local\", \"format\", \"--no-cache\", \"--check\", \"src/orbitchat/auth/security.py\", \"src/orbitchat/auth/schemas.py\", \"tests/unit/test_auth_security.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-format-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"ruff\", \"orbitchat-issue167-backend:local\", \"format\", \"--no-cache\", \"--check\", \"src/orbitchat/auth/security.py\", \"src/orbitchat/auth/schemas.py\", \"tests/unit/test_auth_security.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-format-no-cache.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-e\", \"PYTHONDONTWRITEBYTECODE=1\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"ruff\", \"orbitchat-issue167-backend:local\", \"format\", \"--check\", \"src/orbitchat/auth/security.py\", \"src/orbitchat/auth/schemas.py\", \"tests/unit/test_auth_security.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-format.json",
      "reason": "Process exited 2; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"ruff\", \"orbitchat-issue167-backend:local\", \"check\", \"--no-cache\", \"src/orbitchat/auth/security.py\", \"src/orbitchat/auth/schemas.py\", \"tests/unit/test_auth_security.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-lint.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-e\", \"PYTHONPATH=/workspace/server/src\", \"-e\", \"PYTHONDONTWRITEBYTECODE=1\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"python\", \"orbitchat-issue167-backend:local\", \"-m\", \"pytest\", \"-q\", \"tests/unit/test_auth_security.py\", \"tests/unit/test_auth_service_errors.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\backend-password-unit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"registration_tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\client-password-unit-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"registration_tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\client-password-unit.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.22/cleanup-additional.py\", \"remove\", \"63a33b4a9b074518a3052fd67fc88de46f454445c480e7dd0bf0c39f3856b6b4\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\client-source-cleanup-additional.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.22/cleanup-client-sources.py\", \"remove\", \"147467b8025a8f0e161861cfdf2120e66473d2b05d1101a6961cc0fcf887b49e\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\client-source-cleanup.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.22/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.22/arch-package\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"registration_tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-password-unit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.22/arch-runtime\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.22/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.22/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".tmp/release-0.2.22/sign-manifest.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\native-manifest-absolute.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".tmp/release-0.2.22/sign-manifest.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\native-manifest.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-e\", \"PYTHONDONTWRITEBYTECODE=1\", \"-v\", \"I:\\\\flint-gui-integration:/workspace:ro\", \"-w\", \"/workspace/server\", \"--entrypoint\", \"python\", \"orbitchat-issue167-backend:local\", \"/workspace/.tmp/release-0.2.22/check-contract.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\openapi-parity.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \".tmp/release-0.2.22/public-readback.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\public-readback.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.22/publish.py\", \"activate\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\publication-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.22/publish.py\", \"dry-run\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\publication-dry-run.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \".tmp/release-0.2.22/make-bundle.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\release-inventory.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:\\\\flint-installer-0.2.22\\\\screenshare\\\\scripts\\\\build-windows-installer.py\", \"--package\", \"I:\\\\flint-gui-integration\\\\screenshare\\\\artifacts\\\\release-0.2.22\\\\OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"I:\\\\flint-installer-0.2.22\\\\screenshare\\\\update-core\\\\update-trust.json\", \"--authority-tool\", \"I:\\\\flint-build-cache\\\\windows\\\\release\\\\orbitchat-release.exe\", \"--output\", \"I:\\\\flint-installer-0.2.22\\\\screenshare\\\\artifacts\\\\release-0.2.22\\\\installer\", \"--source-sha\", \"c26bc08028ab8e7f062aadc33dbb835871691181\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\windows-installer-owned-output.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:\\\\flint-installer-0.2.22\\\\screenshare\\\\scripts\\\\build-windows-installer.py\", \"--package\", \"I:\\\\flint-gui-integration\\\\screenshare\\\\artifacts\\\\release-0.2.22\\\\OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"I:\\\\flint-installer-0.2.22\\\\screenshare\\\\update-core\\\\update-trust.json\", \"--authority-tool\", \"I:\\\\flint-build-cache\\\\windows\\\\release\\\\orbitchat-release.exe\", \"--output\", \"I:\\\\flint-gui-integration\\\\screenshare\\\\artifacts\\\\release-0.2.22\\\\installer\", \"--source-sha\", \"c26bc08028ab8e7f062aadc33dbb835871691181\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\windows-installer.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".tmp/release-0.2.22/package-windows.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\release-0.2.22-evidence\\windows-release.json"
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "Windows MSVC/Rust1.98, Linux Arch Docker/Rust1.99/Clang23 and Android ARM64/SDK35/NDK27.2 were compiled; local/remote process receipts are not hosted CI authority.",
    "36 backend auth/security/service tests and three registration tests on each native OS passed. OpenAPI parity and changed Python Ruff format/lint passed. Initial FAILs are retained separately.",
    "Windows ZIP and Inno installer preserve the approved private CNG publisher; native metadata uses the existing Ed25519 key. APK verification preserves the installed Android signer and package/ABI/version constraints.",
    "Backend image-only deployment and ten full public HTTPS file hashes passed. Prior backend image, native/Android release metadata and packages remain available for rollback.",
    "Physical microphone/camera/screen, real production account creation, installed desktop GUI upgrade and physical Android installation were NOT RUN. The Linux tar.gz retains Arch runtime/system dependencies.",
    "Hosted Actions did not execute due to the repository budget. GitGuardian flagged two synthetic unit-test literals on PR184; the followup removes unrelated fixed fixture strings without rewriting history.",
    "Server source cleanup was scoped and backed up locally; final inventory found zero targeted source files/input archives. Runtime packages, backend files, caches, targets and historical evidence were retained."
  ]
}
```
