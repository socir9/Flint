# Disposable two-account acceptance

`backend-live.rs` uses the actual network client and in-memory fixture vault.
It never falls back to the production endpoints. Service tests are
ignored by default and fail before any network request unless
`SCREENSHARE_TEST_DISPOSABLE=1` and all three explicit service URLs are loopback.
Accounts are unique synthetic identities, passwords stay in memory and no
account/session/participant token is printed. Temporary files contain only
generated arbitrary fixture bytes or an empty file.

The parent task owns disposable Compose startup, migrations, service port
publication and teardown. Recommended local settings:

```text
SCREENSHARE_TEST_DISPOSABLE=1
SCREENSHARE_TEST_API=http://127.0.0.1:38080/api/v1/
SCREENSHARE_TEST_STORAGE_ORIGIN=http://127.0.0.1:39000/
SCREENSHARE_TEST_MEDIA_ORIGIN=ws://127.0.0.1:37880/
```

Backend test environment must set `ORBITCHAT_ENVIRONMENT=test`,
`ORBITCHAT_ALLOWED_ORIGINS=["orbitchat://app"]`, the disposable internal
PostgreSQL/Redis/MinIO/LiveKit endpoints, MinIO public endpoint
`127.0.0.1:39000` (HTTP), LiveKit public URL `ws://127.0.0.1:37880`, and matching
synthetic development LiveKit key/secret. Keep realtime publisher enabled.
Raising the disposable auth rate limit to 100 attempts avoids interference
between repeated acceptance runs; do not alter a production policy.

Publish API 38080→8000, MinIO 39000→9000 and LiveKit 37880→7880 only on loopback.
For RTC, advertise the session's verified local host IPv4 and bind
TCP37881→37881 and UDP37882→37882 only to that owned host address. The initial
127.0.0.1 ICE candidate failed to route native WebRTC through Docker Desktop;
the verified host-interface advertisement passed the same native PCM test.
The optional untracked `.codex/screenshare-live-acceptance/livekit.yaml` records
that session-specific fixture address; refresh it before reuse. No host display,
audio/video device, PipeWire/PulseAudio socket or user-profile mount is needed.
For a Linux container client, its loopback must reach these same owned services;
the parent may use an owned shared network namespace and matching local URLs.

```powershell
$env:DISABLE_TELEMETRY='1'
$env:RUSTFLAGS='-C target-feature=+crt-static' # Windows MSVC only; matches pinned WebRTC CRT
$env:SCREENSHARE_TEST_DISPOSABLE='1'
$env:SCREENSHARE_TEST_API='http://127.0.0.1:38080/api/v1/'
$env:SCREENSHARE_TEST_STORAGE_ORIGIN='http://127.0.0.1:39000/'
$env:SCREENSHARE_TEST_MEDIA_ORIGIN='ws://127.0.0.1:37880/'
cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_backend_contract -- --ignored --nocapture --test-threads=1
cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1
cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview
```

The contract test exercises registration, logout/login, MemoryVault restoration,
friendship acceptance, DM creation, same-nonce message retry/deduplication,
author-only edit/delete, persistent read state, real realtime delivery and
production sequencer replay deduplication. A >1MiB arbitrary attachment and an
empty attachment are uploaded and downloaded through the streamed client;
actual length/SHA256 are checked. The other account must be denied while each
upload is private and gains access only after its owner attaches it to their
shared DM. It also verifies scoped media sources and call start/accept/end.

The native PCM test connects two real LiveKit SDK rooms using scoped tokens,
publishes two `NativeAudioSource`s, and requires each peer to receive at least
ten nonzero decoded PCM frames in each direction, closes both transports, and
rejoins the same conversation with fresh scoped grants to repeat the exchange.
Native sources use the default Synthetic ADM;
the test never constructs `PlatformAudio` or opens a host microphone/speaker.
This is real SFU/ICE/audio transport evidence if executed successfully, not
physical microphone, sound output, GUI call controls or screen capture evidence.

The additional `expired_access_mutations_and_logout` test requires explicit
`SCREENSHARE_TEST_SHORT_TTL=1`, `ORBITCHAT_ACCESS_TOKEN_TTL_SECONDS=60` and
`ORBITCHAT_TOKEN_CLOCK_SKEW_SECONDS=0` on the disposable API. It waits 65 seconds,
then checks actual profile PATCH, message PATCH/DELETE and session revocation
after expired-access logout. Its outer deadline is 180 seconds. These settings
are test-only.

`backend_restart_replays_and_reconnects` requires an existing, empty owned
directory in `SCREENSHARE_TEST_RESTART_DIRECTORY`. The test writes
`stop-requested`; the parent stops only its disposable API and writes `stopped`.
After the test writes `outage-observed`, the parent starts the same API, waits
for readiness and writes `started`. Each handshake is bounded to 60 seconds;
the complete test is bounded to 180 seconds. It checks real outage errors,
same-nonce deduplication, preserved PostgreSQL history and WS reconnect/replay.
The signal files contain no credentials. Never point this controller at a
production container, database or directory.

`backend-preview` constructs the supplied Slint component with the real
AuthAdapter/ChatAdapter and an owned temporary profile/MemoryVault. It checks
login, canonical unread, peer edit, UI send/edit/delete, independent peer API
readback, deleted-history relogin, unread peer deletion, logout/reset and a
different account's empty contacts/messages/drafts. That fixture uses a third
unrelated synthetic account because both participants in one shared DM are
legitimately authorized to its history. It renders pixels in memory only and
never configures notifications/sounds or invokes picker/media/device callbacks.

The service tests have bounded outer deadlines. Real backend acceptance, native PCM,
Windows/Linux runtime and hosted CI results must be recorded separately by the
parent's structured Test Evidence report. Compilation or the default ignored
test run does not establish acceptance.

The 2026-10-11 Linux execution is recorded in the
[integration audit](../../docs/verification/integration-audit-2026-10-11.md).
The pinned LiveKit native WS transport ignores NO_PROXY; the owned loopback PCM
fixture used a process-scoped empty HTTP_PROXY/http_proxy, while retaining the
parent proxy configuration and HTTPS/CA settings. This is not production proxy
acceptance or a change to application transport policy; all fixture service
origins are validated as loopback before connecting.
