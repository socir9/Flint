# Backend remediation — LiveKit revocation (OC-02)

Base: `integration` at `8519943ccc4be10b15fbba2317c19f1937feb5ea`.
Original finding: [audit PR #195](https://github.com/socir9/OrbitChat/pull/195).
Independent of realtime #198 and concurrency #199.

## Changes

Logout, logout-all, device termination, password-change revocation of other devices, refresh reuse and invalid/expired refresh paths persist media eviction targets in the same transaction as revocation. Targets combine retained grants (without filtering expired join tokens) and joined participants. Single-device operations filter the exact session; password change preserves the current session, and unrelated users/rooms remain untouched. Existing durable eviction retry and backoff handle SFU outages.

Authoritative reconciliation now examines both voice and direct-call rooms, the active account, owning device session/revocation/expiry, current voice VIEW/CONNECT, and actual LiveKit publish permissions. The SDK participant listing retains `can_publish` and `can_publish_sources`; empty source restrictions with publish enabled mean all sources. Permission contraction (SPEAK/STREAM, camera or screen-sharing settings) removes a participant whose existing SFU grant is now broader, so it must rejoin with a newly scoped token. A receive-only or otherwise still-authorized participant is retained. Existing kick/ban/timeout eviction paths stay intact.

Direct rooms require current participants, no block in either direction, and the accepted, unexpired matching call generation; legacy room names remain valid only when no invitation record exists. Blocking a peer or ending/declining a call persists direct-room removals, including participants whose grant has been retained away. Signed join webhooks recheck current session/account/resource/source rights and requeue unauthorized joins, including after grant expiration/retention.

## SDK behavior and remaining timing

Verified against livekit-api 1.2.0 and the SDK's ParticipantPermission/TrackSource fields. [LiveKit participant management documentation](https://docs.livekit.io/home/server/managing-participants) states RemoveParticipant disconnects the participant; join-token revocation on removal is a **LiveKit Cloud** capability. Self-hosted tokens can therefore rejoin until their token expires. This patch rechecks signed join webhooks and reconciles authoritative participants independently of local grant retention. It does not claim instantaneous cryptographic revocation on self-hosted SFU.

Default eviction polling is 5 s; permission/account changes observed only through reconciliation are checked every 60 s, plus listing/removal/backoff latency. Webhook delivery normally schedules an immediate attempt; retries remain durable during downtime. With SFU unavailable there is no finite disconnect guarantee. Observe queue age/retry counts and ensure the reconciliation worker/webhook routes are enabled. No direct client RTC/media-device session was opened in this environment.

## Compatibility and rollout

No schema migration, dependency, endpoint/response or token format change. Keep the existing clients and scoped-token rejoin flow. Production acceptance: two devices in a test room; revoke one session and confirm only it leaves, exercise logout-all and account disable, then reduce publish permissions/settings and block/end a direct call. Temporarily make the test SFU unreachable, verify durable pending rows and recovery, and try reconnecting an old still-valid token. No merge/deploy/production mutation performed. SQL lock duration around SFU removal is separately tracked by OC-16 and is not claimed fixed here.

## Test Evidence

The external read-only Compose mount uses cached locked dependencies, disposable services, and NO_PROXY only for local test service names (the pre-existing urllib LiveKit validation test otherwise contacted the injected HTTP proxy). Initial test errors: a fixture used the wrong direct-call URL prefix, then the LiveKit validation hit that proxy; both corrected before the successful runs. Ruff formatting and one Pyright list annotation were corrected. No initial failure is counted as PASS.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_media_revocation.py tests/unit/test_moderation_unit.py tests/integration/test_media_api.py tests/integration/test_moderation_api.py::test_voice_reconciliation_evicts_unauthorized_live_participants",
      "environment": "Docker Python 3.12.13; isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "27 passed in 15.98s; media-release.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_auth_api.py tests/integration/test_direct_calls.py tests/integration/test_relationships_api.py tests/integration/test_moderation_api.py::test_voice_evictions_are_durable_and_retried_until_confirmed tests/unit/test_auth_service_errors.py",
      "environment": "Docker Python 3.12.13; isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "31 passed in 12.50s; media-regressions.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test pyright src/orbitchat/adapters/livekit.py src/orbitchat/auth/service.py src/orbitchat/media/calls.py src/orbitchat/media/service.py src/orbitchat/moderation/evictions.py src/orbitchat/relationships/service.py",
      "environment": "Docker Python 3.12.13; isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-media/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/adapters/livekit.py src/orbitchat/auth/service.py src/orbitchat/media/calls.py src/orbitchat/media/service.py src/orbitchat/moderation/evictions.py src/orbitchat/relationships/service.py tests/integration/test_media_revocation.py tests/integration/test_moderation_api.py tests/unit/test_moderation_unit.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 9 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-media/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/adapters/livekit.py src/orbitchat/auth/service.py src/orbitchat/media/calls.py src/orbitchat/media/service.py src/orbitchat/moderation/evictions.py src/orbitchat/relationships/service.py tests/integration/test_media_revocation.py tests/integration/test_moderation_api.py tests/unit/test_moderation_unit.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 9 files already formatted"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN \u2014 native Windows/client media session",
      "environment": "No Windows runner or authorized real media devices",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless backend validation only; no release or device access requested."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_media_revocation.py tests/integration/test_media_api.py tests/unit/test_media_unit.py tests/unit/test_moderation_unit.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #200",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "52 passed in 25.01s; review-200-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test pyright src/orbitchat/adapters/livekit.py src/orbitchat/media/service.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #200",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-media/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/adapters/livekit.py src/orbitchat/media/service.py tests/integration/test_media_revocation.py tests/unit/test_media_unit.py tests/unit/test_moderation_unit.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #200",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed / 5 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-media/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/adapters/livekit.py src/orbitchat/media/service.py tests/integration/test_media_revocation.py tests/unit/test_media_unit.py tests/unit/test_moderation_unit.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #200",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed / 5 files already formatted"
    }
  ],
  "limitations": [
    "No full suite/E2E, Windows/Android execution, real RTC participant or production verification.",
    "Real LiveKit token validation passed; removal and outage/rejoin regression uses existing bounded SDK mocks with real PostgreSQL.",
    "Self-hosted LiveKit cannot revoke issued JWTs instantly; webhook/reconciliation timing applies.",
    "Local results are self-reported; hosted CI deliberately skipped."
  ]
}
```

Final generation guard check: `docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.media.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_media_revocation.py::test_direct_call_block_or_end_revokes_both_participants tests/integration/test_direct_calls.py` — Linux Docker, PASS (exit 0), **4 passed in 3.66s**, local `media-generation-final.log`. Confirms a legacy room cannot join a newer accepted invitation; no-call legacy issuance is retained.


## Codex Review follow-up — PR #200

Review comment [4281712839](https://github.com/socir9/OrbitChat/pull/200#discussion_r4281712839)
correctly identified that the newest local grant is not proof of the capabilities
of the token that actually joined. A signed JOINED webhook now passes its own
`ParticipantInfo.permission` into current authorization, before the no-retained-grant
return. Local grants remain event/state correlation data; their sources never
replace webhook capability evidence.

The adapter shares capability parsing between authoritative participant listings
and signed webhooks: explicit can_publish=false is receive-only (even if a stale
source list remains); publish=true with no restriction includes all four sources;
missing permission cannot prove listener status and conservatively requires all
four current source permissions. Fully authorized legacy payloads continue to work;
a restricted voice join needs explicit safe capability evidence. Unsupported enum
numbers remain unauthorized sentinels, rather than disappearing or causing 500.
Direct-call membership/block/generation rules and leave-event handling are unchanged.
No dependency, schema migration, public endpoint or client-token format changed.

The original signed-webhook reproduction issued a broad camera token, revoked
SPEAK/STREAM and issued a newer listener token; before the fix it failed to create
the required eviction. Ten database-backed cases now cover broad, omitted,
unrestricted, receive-only and unknown capabilities with a newer listener grant
or with all grants retained away. They check immediate durable pending eviction
under a simulated SFU outage, no unauthorized participant insertion, and preservation
of legitimate receive-only behavior. Seven parser cases cover protobuf field presence,
false publishing with stale sources, empty restrictions and unknown enums. The
nearest existing media tests, including real LiveKit token validation, also pass.

Final checks: 52 PASS, scoped Ruff/format PASS and Pyright zero errors. The pre-fix
trigger failed as expected (one FAIL); it is not counted as a passing check. No full
suite, Windows/Android/real RTC, production changes, merge or manual Actions dispatch.
The self-hosted JWT and reconciliation timing limitations above still apply.
