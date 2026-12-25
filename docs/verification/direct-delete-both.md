## Summary

Either participant in a one-to-one chat can choose **Delete** on a sent or received message. Confirmation removes the whole message and its attachments for both people. Switching chats dismisses the prompt. There is no separate local-only hide action in the current clients.

## Test Evidence

Local checks on Linux x86_64 against b855a966 with telemetry disabled. Receipts and sanitized synthetic renders are local under /tmp/flint-delete-scope. CI NOT RUN at commit time. Server commands use the project environment in server/. The integration suite used disposable PostgreSQL, Valkey and MinIO in a loopback-only namespace. The first fixture used an incompatible Redis version. Switching the fixture to Valkey restored the required EXPIRE NX operation.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /tmp/flint-delete-scope/suite.sh","environment":"Python 3.12, isolated message, attachment, interaction and moderation API tests","result":"PASS","source":"self-reported","artifact":"api-final.json"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /tmp/flint-delete-scope/container.sh live","environment":"Disposable API and two Rust clients running backend-live --ignored --exact recipient_deletes_for_both_direct_participants","result":"PASS","source":"self-reported","artifact":"realtime.json"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q --tb=short tests/contract/test_contracts.py tests/unit/test_message_service_defensive.py","environment":"Python 3.12","result":"PASS","source":"self-reported","artifact":"contracts.log"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff check src/orbitchat/{api/messages,messages/service}.py tests/integration/{test_messages_api,test_uploads_api}.py && ruff format --check src/orbitchat/{api/messages,messages/service}.py tests/integration/{test_messages_api,test_uploads_api}.py","environment":"Bash in server/","result":"PASS","source":"self-reported","artifact":"Local terminal, all four files passed"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pyright --pythonpath /tmp/flint-delete-scope/venv/bin/python","environment":"Pyright 1.1.411, configured source scope","result":"PASS","source":"self-reported","artifact":"config-types.log"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pyright --pythonpath /tmp/flint-delete-scope/venv/bin/python src/orbitchat/api/messages.py src/orbitchat/messages/service.py tests/integration/test_messages_api.py tests/integration/test_uploads_api.py","environment":"Additional check including test files","result":"FAIL","source":"self-reported","reason":"19 test diagnostics also reproduced against b855a966. Identical counts and diagnostic messages.","artifact":"base-types.log and types-final.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- chat::tests:: backend::tests::","environment":"Cold dependency cache","result":"FAIL","source":"self-reported","reason":"Missing zip 9.9.0. Fetched locked dependencies online before offline verification.","artifact":"desktop.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover -- received_file_has_distinct","environment":"Initial headless menu checks","result":"FAIL","source":"self-reported","reason":"Closing the conditional action before invoking local hide prevented the callback. Fixed callback order and reran successfully.","artifact":"menu.json and render-delete.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast -- chat::tests:: backend::tests:: received_file_has_distinct","environment":"Initial loopback adapter test","result":"FAIL","source":"self-reported","reason":"Fixture skipped the incoming message cache and lost its ID mapping during display cleanup. Changed the fixture to use the normal upsert path.","artifact":"client-final.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"bash /tmp/flint-delete-scope/android-run.sh","environment":"Android Slint UI compiled on Linux, headless synthetic input at 390 x 820","result":"PASS","source":"self-reported","artifact":"android-ui.json"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"1. Inspect the received-file menu and confirmation renders on desktop and Android. 2. Verify both actions and the attachment warning fit.","environment":"Slint software renderer","result":"PASS","source":"self-reported","artifact":"ui/delete-1062-132.png, ui/delete-978-398.png and android-delete.png"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast -- chat::tests:: backend::tests:: received_file_has_distinct","environment":"Rust, loopback HTTP and headless Slint, 52 unit tests and one UI case","result":"PASS","source":"self-reported","artifact":"client-verified.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover","environment":"Headless Slint, 16 cases including the received file menu, cancellation, confirmation and chat change","result":"PASS","source":"self-reported","artifact":"hover-verified.json"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover","environment":"Windows MSVC","result":"NOT RUN","source":"self-reported","reason":"Linux workspace only.","artifact":"none"}
  ],
  "limitations": ["No physical Android device, native APK, Windows or production deployment tested. The Android harness exercises Slint on Linux."]
}
```

## Contract/coordination updates

Updated the OpenAPI description and client and backend coordination notes. Deploy the API before shipping clients. The endpoint and realtime event schema are unchanged. No migration is required.

## Acceptance criteria and remaining limitations

Both connected clients received the deletion event and fetched a message with no content. The 23 API cases include sender and recipient deletion of a message containing a PNG and a text file. Both downloads became inaccessible to both users and cleanup processed both objects. Retries preserved a single audit entry. Outsiders cannot delete, edits remain author-only and channel moderation rules are unchanged. Copies already saved outside the chat remain on the device.

## Production rollout (2026-12-25)

The production API was still running `orbitchat-api:integration-bbd03337`, whose OpenAPI lacked the shared DM deletion description and which rejected recipient deletion with `403 message_delete_denied`. The existing `6dc46a49` server change was deployed as `orbitchat-api:integration-bbd03337-dm-delete` (production `bbd03337` source plus `server/src/orbitchat/api/messages.py` and `server/src/orbitchat/messages/service.py`; no migration, database remained at `20261212_0020`).

- Container `orbitchat-production-api-1`: `healthy`, image `sha256:8dee5f774f1ff5421340af76d1ce2d6cbf840b2f4a62c743c3b0ba2e79ba4480`.
- Live `https://ghostdrive.zapto.org/api/v1/health/ready`: all components `ready`.
- Live `https://ghostdrive.zapto.org/api/v1/openapi.json`: `DELETE /api/v1/messages/{message_id}` now documents deletion by either DM participant.
- Backup and rollback: `/home/scr/orbitchat-backups/before-bbd03337-dm-delete-20261225T112729Z/` on the production host; previous image `orbitchat-api:integration-bbd03337` and `previous.compose.json` retained in `/home/scr/flint-deploy-056-dm-delete/`.
- A live authenticated deletion was not performed against production to avoid creating synthetic accounts and messages; server behavior is covered by the repository integration tests above.
