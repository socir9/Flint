# Flint0.2.27 source preparation

Integration base `63d16b479b7b8ea28c0deaacee5c20cf93d6cfaa`, including merged PR210,211,212. Desktop/helper/authority0.2.27; Android0.2.27/code20227. Existing signing identities and feeds remain unchanged at this preparation stage. Arch regular and bridge templates use pkgrel19.

Includes the merged desktop GPU/audio and Codex fixes, message-menu/scrolling/icon work, bounded media decoding and updater archive fixes. Shared Android client code is rebuilt; this client release does not deploy the separate backend source changes.

## Test Evidence

```json
{"version":1,"tests":[{"platform":"Windows","kind":"automated","area":"client","command":"Production build, focused client/archive checks, Android cross-build and signed packaging","environment":"Source preparation; build commands pending","result":"NOT RUN","source":"self-reported","artifact":"I:/OrbitChat-cache/reports/flint-0.2.27","reason":"Preparation snapshot; final actual process evidence will replace this entry before delivery."},{"platform":"Linux","kind":"automated","area":"client","command":"Production Qt build, headless UI/media checks and Arch packaging","environment":"Isolated pinned Qt6 builder","result":"NOT RUN","source":"self-reported","artifact":"I:/OrbitChat-cache/reports/flint-0.2.27","reason":"Preparation snapshot; final actual process evidence pending."}],"limitations":["No installed GUI or physical Android acceptance in this release task.","Hosted CI is separate from local checks."]}
```
