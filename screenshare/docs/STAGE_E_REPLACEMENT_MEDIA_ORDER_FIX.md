# Stage E — replacement media-before-FGS

Raport roboczy lokalnego commitu; pełne wyniki zostaną uzupełnione przed publikacją. Punkt wyjścia: `ed234fd3e36b0e4fdec037fdbf2a1bfab72ee3d0`, integration `30941683d3c74e82e240b1f23ed0c6c35d552f39`.

Oba RED replacement i RED anulowanego grantu odtworzone. Skupione GREEN: 65 JVM (58 + 7), 11 adapter Android Rust i 3 admission. Media są synchronicznie wygaszane i Room zamykany przed finish; stary callback gain nie może się otworzyć ponownie. Anulowanie i JNI admission współdzielą bramkę; Hub sprawdza tożsamość join.

Pełna regresja: jeszcze NOT RUN dla tego commitu. NOT READY FOR MERGE / RELEASE. Brak Androida i Windows; żadne Actions/merge/release nie zostały zlecone.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-post-fix-review/probes.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.ReplacementMediaReviewProbe\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/red-original-replacement.json",
      "reason": "Zachowany RED przed poprawką; patrz log i końcowy raport."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.ReplacementMediaOrderTest.mainReplacementMustGateOldAudioBeforeFgsStop\", \"--tests\", \"dev.flint.ReplacementMediaOrderTest.jniWorkerReplacementMustGateOldAudioBeforeFgsStop\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/red-permanent-replacement.json",
      "reason": "Zachowany RED przed poprawką; patrz log i końcowy raport."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"cancelled_late_grant_cannot_replace_an_active_unmuted_call\", \"--\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/red-cancelled-grant.json",
      "reason": "Zachowany RED przed poprawką; patrz log i końcowy raport."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/green-jvm-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/green-android-adapter.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--test\", \"android_microphone_state\", \"media_join\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/green-grant-and-admission.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-replacement-fix/check-format.py\"]",
      "environment": "Linux headless/synthetic; local-process",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "work/stage-e-replacement-fix/evidence/scoped-format-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests",
      "environment": "Brak Windows runnera",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Brak natywnego Windows."
    }
  ],
  "limitations": [
    "Wyniki lokalne, nie hosted CI. Pełna walidacja w toku; raport uzupełniany przed publikacją."
  ]
}
```
