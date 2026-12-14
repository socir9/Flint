# Disposable backend and UI acceptance, 2026-10-10

The worker owns `tests/backend-live.rs`, `examples/backend-preview.rs` and
fixture documentation/configuration. Root owns backend/RTC/profile source,
service setup and release. All runtime acceptance used the parent's owned
Compose project `screenshare-accept-20261010`, disposable database/bucket and
synthetic accounts. API/storage/signaling URLs remained loopback. No production
account, service, user profile, credential store, visible GUI, host audio,
microphone, camera, screen or notification was accessed.

The backend contract test passed real registration, logout/login, refresh-based
MemoryVault restoration, friendship/DM, same-nonce retry/deduplication,
author-only edit/delete, read-state readback, streamed arbitrary >1MiB and empty
attachments with actual SHA256/length checks, private-before-sharing refusal,
authorized recipient downloads, real realtime delivery/production sequencer
deduplication, source-scoped media tokens and direct-call start/accept/end.

The native media test passed two real LiveKit SDK peers, each receiving at least
ten nonzero decoded synthetic PCM frames. It constructs NativeAudioSource and
NativeAudioStream only. It never constructs PlatformAudio. The first run timed
out before peer readiness because the owned Docker fixture advertised 127.0.0.1
for ICE. Root changed only that fixture to advertise the verified local host
interface and bind its TCP/UDP ports to that address. The same test then passed
in 8.76 seconds. This establishes native SFU/ICE/audio transport, not physical
microphone, speaker output, GUI call controls or screen capture.

The actual supplied Slint component with AuthAdapter/ChatAdapter passed real
login/history/send/edit/delete/realtime and independent peer API readback,
deleted-history relogin, logout/reset and unrelated-account isolation.
The unrelated third synthetic identity makes that isolation assertion meaningful;
two participants in a shared DM are both authorized to its existing history.
Pixels were rendered in memory with the headless software platform. Only the
owned temporary profile and MemoryVault were used; device/picker/media and
notification/sound callbacks were never invoked.

Initial compile failures were retained in the session: the public native stream
wrapper takes three arguments, and the Windows SDK's prebuilt static C++ runtime
requires the reviewed `+crt-static` policy. The test wrapper was corrected and
root added the consistent MSVC configuration. Initial UI failures are retained
in separate manifests: edit convergence during ongoing root source work, then
the fixture omitted the TextInput property update before its draft callback.
The third UI run passed. These historical failures do not establish current
application failures, nor may they be silently relabeled PASS.

Common Windows environment for the runtime commands:

```text
DISABLE_TELEMETRY=1
CARGO_TARGET_DIR=I:\orbi chat\screenshare\target
RUSTFLAGS=-C target-feature=+crt-static
SCREENSHARE_TEST_DISPOSABLE=1
SCREENSHARE_TEST_API=http://127.0.0.1:38080/api/v1/
SCREENSHARE_TEST_STORAGE_ORIGIN=http://127.0.0.1:39000/
SCREENSHARE_TEST_MEDIA_ORIGIN=ws://127.0.0.1:37880/
```

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"integration","command":"cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live --no-run","environment":"Initial Windows x64 invocation with RUSTFLAGS unset and shared owned target","result":"FAIL","source":"self-reported","artifact":"screenshare/tests/BACKEND_LIVE_EVIDENCE.md; session compiler output summarized, no raw traces uploaded","reason":"New fixture used four arguments for the three-argument public NativeAudioStream wrapper; root bin also reported static/dynamic MSVC CRT LNK2038/LNK1169 mismatch. Corrected fixture arity and explicit reviewed +crt-static build then passed"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-live-compile-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live --no-run","environment":"Windows x64/MSVC; explicit +crt-static; shared owned target","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-live-compile-windows.json","reason":"Compiled and linked; this command alone does not establish service acceptance"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-contract-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_backend_contract -- --ignored --nocapture --test-threads=1","environment":"Windows x64; common fixture environment above; disposable Compose API/PostgreSQL/Redis/MinIO/LiveKit","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-contract-windows.json","reason":"Real two-account contract acceptance exited 0; test runtime 1.21 seconds"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/native-pcm-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1","environment":"Windows x64; initial disposable LiveKit ICE advertised 127.0.0.1","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/native-pcm-windows.json","reason":"First peer timed out after 25 seconds before ready connection or track publication"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/native-pcm-windows-v2.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1","environment":"Windows x64; common fixture environment; owned LiveKit ICE advertised verified local interface with scoped TCP37881/UDP37882 bindings; signaling remains loopback","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/native-pcm-windows-v2.json","reason":"Both peers received at least ten nonzero synthetic PCM frames; exited 0 in 8.76 seconds; no PlatformAudio/host devices"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-ui-compile-windows.json -- cargo check --locked --manifest-path screenshare/Cargo.toml --example backend-preview","environment":"Windows x64; explicit +crt-static","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-ui-compile-windows.json","reason":"Compile-only result; runtime acceptance recorded separately"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-ui-windows.json -- cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview","environment":"Windows x64; common disposable environment; headless software platform; root source being implemented","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-ui-windows.json","reason":"UI edit convergence timed out; subsequent run with current root source reached edit/delete and peer readbacks"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-ui-windows-v2.json -- cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview","environment":"Windows x64; common disposable environment; headless software platform","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-ui-windows-v2.json","reason":"Fixture invoked draft callback without updating the bound TextInput property; corrected only the new fixture"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-ui-windows-v3.json -- cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview","environment":"Windows x64; common disposable environment; real supplied Slint component/AuthAdapter/ChatAdapter; temporary profile/MemoryVault; no host GUI or devices","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-ui-windows-v3.json","reason":"Login, snapshot, UI send/edit/delete with peer readback, deleted-history relogin, logout/reset and unrelated-account isolation exited 0"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/backend-live-policy-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live acceptance_url_policy_rejects_production_and_non_loopback","environment":"Windows x64; no service environment required; pure endpoint policy","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/backend-live-policy-windows.json","reason":"Production/remote/credential-bearing/query-bearing fixture endpoints rejected"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live -- --ignored --nocapture --test-threads=1; cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview","environment":"Owned Linux container with loopback reaching the same disposable fixture","result":"NOT RUN","source":"self-reported","artifact":"none in worker report","reason":"Parent owns final Linux container/network setup and full platform acceptance"},
    {"platform":"Windows","kind":"manual","area":"integration","command":"Physical microphone/speaker/camera/screen-capture or visible GUI acceptance","environment":"Physical desktop devices","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Host media and visible GUI access prohibited by task; synthetic/headless evidence does not establish these behaviors"}
  ],
  "limitations": [
    "All manifests are local-process execution, not hosted CI provenance.",
    "MemoryVault is an explicit fixture; these results do not validate the OS credential store.",
    "Native PCM evidence is actual SFU/ICE transport with injected samples, not hardware audio or production network acceptance.",
    "No production deployment, signing, installed-package upgrade or publication was performed by this worker.",
    "Linux runtime acceptance remains separate; do not infer it from Windows tests or builder smoke.",
    "The fixture's ICE interface address is session-specific and must be freshly verified before reuse."
  ]
}
```
