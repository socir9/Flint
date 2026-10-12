# Client integration rollup

Combine all outstanding committed client work into integration: clickable image/audio/video attachments before and after sending, reliable clicks during transfer/thumbnail refresh, and Android navigation/dialog/media fixes. Retain the prior signed-updater packaging and release evidence from 0.2.5 through 0.2.8.

Shared chat conflicts use the complete indexed-preview and stable-model implementation from 6c4367e; Android-specific fixes from 1968aab remain. A duplicated Android Slint import was removed. Version conflicts retain 0.2.8 / Android versionCode 20208.

All four original branch tips are ancestors of this branch: fix/attachment-previews, fix/legacy-media-preview, fix/android-ui-audit and release/flint-updater-0.2.5. Original branches/worktrees are retained, including unrelated local deletions.

Historical evidence (with exact commands, failures and source identity):
- [Desktop attachments](ATTACHMENT_PREVIEWS.md)
- [Desktop click/decode repair](MEDIA_PREVIEW_REPAIR.md)
- [Android UI and signed publication](ANDROID_UI_0.2.8.md)
- [Updater compatibility/publication](UPDATER_0.2.5.md)

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\"",
      "environment": "Windows; Android NDK 27.2; aarch64-linux-android; combined source 60d9e72",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/client-integration-rollup/android-merged-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "C:/Python312/python.exe \"I:/orbi chat/.codex/client-integration-rollup/source-audit.py\"",
      "environment": "Windows; read-only Git ancestry and source comparison at 60d9e72",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/client-integration-rollup/source-audit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Additional desktop behavior tests and repeated release build",
      "environment": "NOT RUN on merged source",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 intentionally not run",
      "reason": "User limited testing to the earlier focused probes; desktop production files match published 6c4367e byte-for-byte."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Additional client tests and repeated Linux build",
      "environment": "NOT RUN on merged source",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 intentionally not run",
      "reason": "No new Linux runtime tests authorized; prior release build receipts are retained with their original commit."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Physical Android install, IME and media playback",
      "environment": "NOT RUN on merged source",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 intentionally not run",
      "reason": "Not authorized in this merge task; only combined native code compilation was performed."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions test suites",
      "environment": "NOT RUN on merged source",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none \u2014 intentionally not run",
      "reason": "Skipped with skip-ci markers to preserve the user restriction on further test execution; no CI PASS is claimed."
    }
  ],
  "limitations": [
    "Historical tests/builds apply to their recorded source commits; no prior failure logs were discarded.",
    "No backend or contract modifications. No production republish during this PR task.",
    "Combined Android native build passes; the published APK remains the earlier signed Android 1968aab build.",
    "No visible GUI, host capture, microphone or camera was used."
  ]
}
```

## Contract/coordination updates

Client coordination retains all entries. Backend contracts are unchanged.

## Acceptance criteria and remaining limitations

Merged Android native build and source audit pass. Additional behavior tests and hosted CI are skipped within the user-authorized scope; production feeds are unchanged.
