# Integration review — 2026-10-16

Reviewed current `integration` at `fffe06dfc151c8d44c6412eaaab2784119732c11`. This change is independent of the native-client fixes in [PR #211](https://github.com/socir9/OrbitChat/pull/211). Scope covered backend user lookup, invitations/membership and permission boundaries, plus the updater/package path contract. This is a focused review, not an exhaustive audit of the repository.

## Findings and fixes

| Priority | Reproduction and impact | Change and regression |
| --- | --- | --- |
| P1 | `screenshare/packaging/PKGBUILD` installs eight Flint icons under hicolor, but `update-core/src/archive.rs` rejected that tree. A regular Flint package could not pass update inspection/preparation. | Allow only the eight packaged icon files and their exact directories. The real compressed-tar test accepts that inventory and rejects other icons, formats, sizes, links and directory substitution. Existing archive security tests remain passing. |
| P2 | `UserService.search_users` passed raw text into SQL LIKE prefix matching. `orbit_` also matched `orbitxthree`; `%` could broaden the lookup as well. | Escape the prefix with SQLAlchemy `autoescape=True`. The API test checks uppercase input, literal underscore matching across pages, no unwanted next cursor, and literal percent handling. |
| P2 | Concurrent first joins for one account using different invites both observed no membership; one request then raised a PostgreSQL unique violation and returned an internal error. | Use a unique-pair insert with conflict handling. A losing request locks and returns the committed membership, rechecking ban state, without a second use increment or membership event. The test forces both initial missing reads and checks two successful responses, one member identity, one consumed invite use and only one additional member. |

No schema, HTTP/realtime contract, signing trust, budget settings or production deployment changed. The updater expands its owned-path list only for the actual bundled Flint icon inventory.

## Validation

- Before implementation changes: all three new regressions reproduced the faults (one Rust archive test and two API tests failed).
- After fixes: **38 API integration tests and 4 archive tests passed**. The API selection includes existing user lookup, community, role, invitation, ban, unban and moderation boundaries.
- After removing a redundant type-check-only guard, both new API regressions passed again against the final source mounted read-only into the same compatible dependency image (2 passes, already included in the 38 distinct API tests).
- Pyright on both modified services, Ruff checks/format on the four modified Python files, Rustfmt on the modified Rust implementation and whitespace checks passed. The initial full Pyright failure and the pre-fix regression failures remain in the evidence below.

Local process receipts and generated timing summaries remain under `work/integration-review/`; they are self-reported evidence, not authenticated GitHub CI artifacts. No raw server logs or synthetic authentication data are committed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p orbitchat-update-core --test archive pacman_archive_accepts_only_bundled_flint_icons",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 101,
      "reason": "Regression reproduced before the fix: the updater rejected the packaged hicolor icon tree as an unowned path (1 failed)."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "bash /workspace/orbitchat-cloud/backend-test.sh pytest -q tests/integration/test_users_api.py::test_search_treats_username_prefix_as_literal_text tests/integration/test_communities_api.py::test_concurrent_different_invites_create_one_membership --tb=short",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "Both new API regressions failed before the fixes: wildcard search returned an unwanted continuation, and concurrent joins violated uq_server_members_server_user (2 failed)."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server pyright",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "Initial full Pyright run found a redundant None guard introduced in this patch; removed, then both modified services passed the focused check."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p orbitchat-update-core --test archive",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "bash /workspace/orbitchat-cloud/backend-test.sh pytest -q tests/integration/test_users_api.py tests/integration/test_communities_api.py tests/integration/test_moderation_api.py --tb=short",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/server/src:/app/src:ro -e PYTHONPATH=/app/src backend-test pytest -q tests/integration/test_users_api.py::test_search_treats_username_prefix_as_literal_text tests/integration/test_communities_api.py::test_concurrent_different_invites_create_one_membership --tb=short",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server pyright src/orbitchat/users/service.py src/orbitchat/communities/invite_service.py",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server ruff check src/orbitchat/users/service.py src/orbitchat/communities/invite_service.py tests/integration/test_users_api.py tests/integration/test_communities_api.py",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server ruff format --check src/orbitchat/users/service.py src/orbitchat/communities/invite_service.py tests/integration/test_users_api.py tests/integration/test_communities_api.py",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "rustfmt +1.98.0 --edition 2021 --check screenshare/update-core/src/archive.rs",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "git diff --check",
      "environment": "Managed Linux x86_64; Rust 1.98.0 updater tests on the host; Python 3.12 API tests in the isolated backend Docker image with PostgreSQL/Redis/LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/integration-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core --test archive",
      "environment": "No Windows execution environment attached",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "This workspace provides Linux only; the changed package path policy concerns Linux pacman."
    }
  ],
  "limitations": [
    "No installed pacman transaction, signed release publication, native GUI, Windows or Android acceptance was performed.",
    "MinIO is unavailable in the prepared environment; no upload/storage integration claims are made, and those components were not changed.",
    "Hosted CI results are separate from these local receipts. The preceding PR encountered an Actions budget startup blocker; no CI success is inferred here."
  ]
}
```
