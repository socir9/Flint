# Stage F — rozwiązanie konfliktów #224 z integration po Stage E

20 października 2026, Europe/Warsaw; receipts w UTC. Naprawa w izolowanym worktree, bez merge PR #224 do integration, rebase, force push, zmian workflowów, ręcznego Actions dispatch/rerun, deploymentu i release.

## Zamrożenie i zakres

| Rola | SHA |
|---|---|
| Stary HEAD #224/F | `e5aeabf45f55d016fa1f807245050823d8079323` |
| Aktualne integration, merge #223 | `dc66df49a587051a2cc3c483dcb1d5481836b3a4` |
| Zweryfikowany kod, zwykły commit merge | `81a982a181d75b3f05b072f2f2aeae8bfa7451f2` |
| Produkt E zawarty w integration | `084996ae296e25b4bc124e446070b0a4b643c127` |

Commit merge ma dokładnie dwóch rodziców: stary F, potem integration. Końcowy commit dokumentacyjny na tej samej gałęzi dodaje ten raport i wyniki, bez zmiany testowanego kodu. Historia wcześniejszych etapów i ich raportów jest zachowana. Początkowy GitHub: #223 MERGED, #224 OPEN/DIRTY, oba oczekiwane HEAD-y potwierdzone. Oprócz `git fetch origin` wykonano jawny fetch integration/F, ponieważ istniejący refspec pobiera domyślnie tylko main; konfiguracji nie zmieniano.

## Sześć konfliktów i rozwiązania

Początkowe `git ls-files -u`: 18 wpisów indeksu dla sześciu plików; `git diff --name-only --diff-filter=U` wskazał te same sześć. Zachowano wszystkie trzy wersje każdego pliku w dowodach. Nie wybierano hurtowo ours/theirs.

| Konfliktujący plik | Rozwiązanie semantyczne |
|---|---|
| `docs/coordination/client.md` | Zachowane oba historyczne wpisy: promocje D/C/D oraz F. Nowy wpis opisuje dopiero bieżącą integrację. |
| `screenshare/android/platform/app/build.gradle` | Zachowane produkcyjne SDK oraz JUnit, Mockito i coroutines-test z E; org.json20250517 z F obsługuje jego realne journals/settings i przechodzi testy E. |
| `screenshare/android/preview/Cargo.toml` | Suma potrzebnych dev-dependencies: jni z F oraz tempfile/image z C/D/E, bez zmiany wersji produktu. |
| `screenshare/android/preview/Cargo.lock` | Root package zachowuje image i jni oraz ich scalone zależności; wszystkie przebiegi Cargo używają --locked. |
| `screenshare/android/src/mobile.rs` | F mobile_back::setup zastępuje starszy inline Back; niezależny handler explicit mute z E pozostaje. Procesowy Hub i importAccount przy zmianie konta są zachowane. |
| `screenshare/android/src/native.rs` | Rozdzielono routing procesowych komend CallSession, statycznych importów i komend Activity. Class GlobalRef importów jest osobnym OnceLock, bez utrzymywania Activity po destroy; SERVICES nadal utrzymuje wyłącznie procesowego właściciela. JNI E, C thumbnail/frame oraz static F importRequest pozostają. |

Dostosowano także preview fixture `native_boundary.rs`: stub end_call potrzebny do type-check rzeczywistego JNI z E. Dwa nowe testy rutowania obejmują komendy RTC/session/files, import leases i komendy wizualne Activity. Nie usunięto ani nie osłabiono wcześniejszych testów.

FlintActivity.java, chat.rs, profile.rs, lib.rs i backend.rs scaliły się automatycznie i zostały sprawdzone semantycznie. Activity zachowuje import cleanup/picker z F oraz attach/detach CallSession i lifecycle onPause/onDestroy z E; destroy nie przywraca starego zamykania Room. Chat zachowuje Arc import lease przy Attachment, generację pickera/reset sesji, C thumbnail/indexed preload i E default-muted/resumed call. Lib zachowuje moduły obu etapów; profile pozostaje byte-identical z F. Niezależny Back nie kończy rozmowy ani nie usuwa draftu.

Ośmiu właścicieli/guardów E (CallSession, FGS, Lifecycle, Bridge, StreamAudio, SdkCleanup, MicrophoneGain, CaptureFence) nie zmieniono bajtowo względem integration. ImportStore, ImportOwners, ImportLease, Back, profile i upload completion tests są byte-identical z F. Manifest tych kontroli jest w dowodach. Commity #225 `38df381e17f217371e45e32d84ab5afa29591ef9` i #226 `3e7b8b6a6a8ed0a76709372b8b24b82d1f937a17` są przodkami integration i tego merge.

## Regresja i exit codes

| Nowe wykonanie | Wynik | Exit |
|---|---|---:|
| Rust workspace, lib/bins/tests, synthetic-media-tests | 377 PASS / 0 FAIL / 17 ignored, 33 harnessy | 0 |
| Dwa wybrane ignored synthetic PCM | 2 PASS osobno; pozostałe15 NOT RUN | 0 |
| Gradle testReleaseUnitTest, assembleReleaseAndroidTest, lintVitalRelease --rerun-tasks | 110 JVM PASS / 0 FAIL / 0 skipped, 55 tasks wykonanych | 0 |
| Focused JNI/Back/import leases | 5 PASS w3 harnessach, zawarte również w pełnym preview | 0 |
| Pełny Android Slint preview | 21 PASS / 0 FAIL / 0 ignored, 10 harnessów | 0 |
| Preview stron/login/register/touch | Phone/landscape/tablet PASS | 0 |
| Snapshot ACK: standard/runtime-load/overlap | 100/20/20 pełnych powtórzeń, 140 PASS | 0 |
| ImportStore przy faktycznym heap32MiB | 19 scenariuszy, import128MiB, VmHWM45272kB | 0 |
| Clippy Linux / Android ARM64 | Istniejąca polityka warnings | 0 / 0 |
| ARM64 cargo check / świeże cargo rustc JNI link | PASS | 0 / 0 |
| Gradle assembleRelease / compiled JNI / APK16KiB audit | PASS | 0 / 0 / 0 |
| Źródła/indeks/markery/diff / scoped rustfmt host | Zero konfliktów i nowego długu | 0 / 0 |
| Validator Test Evidence, jego testy | PASS | 0 |
| adb devices -l | Lista pusta; dostępność, nie runtime | 0 |
| Android runtime / natywny Windows | NOT RUN | — |

110 JVM oznacza zachowane 108 E oraz dwa JUnit harnesses F: 19 scenariuszy ImportStore i 11 asercji ImportOwners. Nie liczymy wewnętrznych scenariuszy jako dodatkowych metod JUnit. E nadal wykonuje 24 disposal, 1000 ACK, 100 media schedules i 40 fault schedules, z pełnymi licznikami/monitorami i pending=0. ImportStore dodatkowo uruchomiono przy faktycznym -Xmx32m: strumieniowe128MiB, 19 PASS; printed label w domyślnym Gradle nie jest dowodem limitu32MiB. Import leases mają osobny test wspólnego Arc w draft/transfer/retry, a Back testuje rzeczywisty wygenerowany Slint i zachowanie call/draft.

Upload completion zachowuje testy prawdziwego lokalnego HTTP: deadline complete300s, uncertain POST uzgadniany GET bez ponownego prepare/storage/complete, verification pending, logout/cancel/account isolation oraz kontrolowany auth retry. Nie dodano automatycznego retry POST po niejednoznacznym wyniku transportu.

Pierwszy pomocniczy scoped-rustfmt zakończył się exit1 przed kontrolą, ponieważ istniejący obraz nie ma git. Nie instalowano narzędzi; ten sam check z hosta ma exit0 i brak nowego długu względem obu rodziców. Log porażki pozostaje w archiwum. Globalnego odziedziczonego fmt nie przedstawiamy jako PASS. Clippy używa istniejącej polityki warnings, bez -D warnings.

## Snapshot ACK: historyczny flake fixture, poprawka zachowana

Historyczny FAIL F dotyczył bootstrapu fixture: licznik connections był widoczny przed przetworzeniem connection.ready; dodatkowy snapshot konsumował bramki przygotowane dla właściwych GET. Produkcja poprawnie nie ACK-owała niegotowego stanu. #225 wprowadził presence marker w tej samej uporządkowanej pętli oraz oczekiwanie na opróżnienie pending i work; nie zmienił produkcyjnego ACK ani timeoutów.

W scalonym pliku `backend/stage_b_tests.rs` różnica względem integration to wyłącznie Android import_lease:None w konstruktorze Attachment. Synchronizacja i wszystkie asercje #225 pozostają. W nowej pełnej puli wszystkie trzy przypadki są GREEN; następnie dokładne istniejące testy wykonano100/20/20 razy: **140 PASS / 0 FAIL**, exit0. Każdy child uruchomił dokładnie jeden test; hash binarium sprawdzono przed/po serii. Nie stwierdzono ponownej regresji po integracji E+F. Nie wyłączano testu, nie wydłużano timeoutu i nie upraszczano asercji. Stare 50/50 RED oraz300/300 GREEN w [raporcie #225](SNAPSHOT_ACK_STABILIZATION.md) są historyczne; nowe wyniki tego zadania opisano osobno.

## APK, ABI i ograniczenia

APK jest nowym pakowaniem połączonego Java/Kotlin/Rust z merge81a982a, z nowo zlinkowanym JNI. Nie podstawiano starego APK/biblioteki E i nie zmieniano timestamps dla cache hit.

- APK SHA256 `4cdfc556c61d36400d03baa0cfcb736bf5a96168c5f80b016a053e01543a1a11`, 99918643B.
- JNI SHA256 `53de0b68ed0a15598901ff5f0d5dd47319e5454b29b2f3cdb5136018923a21ef`; niezależnie stripowany `e85ca029cb7f81cbb7e4430d791fb020d5e08cc2830fac733e6e322cae1a2770` jest bajtowo zgodny z wyjętym z APK.
- Sprawdzono13 deskryptorów i static/instance flags, w tym static importRequest F, procesowy CallSession E i C thumbnails;6 eksportów JNI+2entrypoints.
- Cztery ELF AArch64: wszystkie LOAD align≥0x4000 i domknięte DT_NEEDED. zipalign -c -P16 -v4: exit0.
- dev.flint, minSdk28/targetSdk35; unsigned APK i Rust dev/debug=0 służą walidacji, nie stanowią produkcyjnego release.

Środowisko: Linux x86_64, istniejący orbitchat-stage-e-p2:local, Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2, DISABLE_TELEMETRY=1, shared Cargo cache z blokadą, headless i media syntetyczne. Bez instalowania narzędzi, czyszczenia cache, zmiany trust/proxy ani host capture. Wszystkie wyniki w tabeli to nowe procesy tego zadania. Domyślne ignored Rust nie są PASS; dwa synthetic PCM uruchomiono osobno, pozostałe pozostają NOT RUN.

Android device/runtime, FGS/while-in-use, rzeczywiste RTP/AudioRecord/SAF/OEM/notification i natywny Windows: NOT RUN przy braku runnera/urządzenia. Budowa instrumentation APK nie jest wykonaniem instrumentation. E zachowuje znane ograniczenie truly uncooperative SDK publish ([#228](https://github.com/socir9/OrbitChat/issues/228)); naprawa konfliktów nie zmienia jego polityki lifetime i nie potwierdza fizycznego release po dowolnym błędzie native.

## GitHub, publikacja i gotowość

Odczyt przed publikacją `2026-10-20T10:58:32.080908+00:00`: stary HEAD F nadal e5aeabf, integration dc66df4, #224 OPEN/DIRTY, reviews i requested reviewers puste, reviewDecision puste. Cztery historyczne hosted FAILURE mają steps=[]/runner_id0 i adnotację o budżecie Actions (zachowany osobny wcześniejszy odczyt tych samych job IDs). To niewykonane testy, nie błędy aplikacji ani PASS bramek. GitGuardian SUCCESS i Graphite SKIPPED są odrębne od lokalnej regresji.

Lokalnie indeks jest pusty, markery konfliktu nie występują, a integration jest przodkiem merge81a982a. Końcowy stan GitHub i aktualny HEAD są ponownie odczytywane po push i podane w opisie #224/końcowym potwierdzeniu. Formalna polityka required approvals/checks nie jest potwierdzona; ostatnie odczyty protection/rulesets w poprzednim zadaniu miały HTTP403, nie ponawiano ich w tej naprawie. Uprawniony maintainer musi potwierdzić wszystkie efektywne bramki. Gotowość techniczna po lokalnym GREEN nie jest formalnym APPROVE ani dowodem wszystkich merge gates.

Publikacja wyłącznie do istniejącej gałęzi fix/stage-f-upload-import-back, zwykły fast-forward po ponownym sprawdzeniu HEAD F i integration. Push może automatycznie wywołać workflowy; nie jest ręcznym dispatch/rerun. Lokalnych testów nie utożsamiamy z hosted checks. Nie wykonano APPROVE ani merge #224. Gotowość techniczna i konfliktowa nie zastępuje efektywnych formalnych approvals/checks ani osobnej decyzji o merge.

[Nowe receipts, dokładne komendy, XML, logi, wejścia konfliktów i runnery](evidence/stage-f-conflict-resolution/evidence.zip). Archiwum zawiera jawnie wybrane dane, bez credentials, cache, SDK jars ani binariów APK/JNI.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/android-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/android-devices.json",
      "reason": "Empty list; only availability verified, Android runtime NOT RUN."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-f-conflict-resolution/check-jni-descriptors.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/compiled-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-f-conflict-resolution/check-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \"--test\", \".github/scripts/test-evidence.test.mjs\", \".github/scripts/verify-machine-evidence.test.mjs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/evidence-validator-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"native_boundary\", \"--test\", \"back_navigation\", \"--test\", \"import_leases\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/focused-jni-back-import.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/android/src/native.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/format-resolved-native.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-f-conflict-resolution/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/full-gradle-jvm.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-f-conflict-resolution/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/jdk-17.0.17+10/bin/java\", \"-Xmx32m\", \"-cp\", \"/workspace/work/stage-f-conflict-resolution/source/screenshare/android/platform/app/build/intermediates/javac/release/compileReleaseJavaWithJavac/classes:/workspace/work/stage-f-conflict-resolution/source/screenshare/android/platform/app/build/intermediates/javac/releaseUnitTest/compileReleaseUnitTestJavaWithJavac/classes\", \"dev.flint.ImportStoreTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/import-store-heap32.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/jni-arm64-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--cached\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/report-diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"/workspace/work/stage-f-conflict-resolution/report-event.json\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/report-structure.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-f-conflict-resolution/check-format.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/scoped-rustfmt-host.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-f-conflict-resolution/check-format.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/scoped-rustfmt.json",
      "reason": "Helper container lacked git, exit1 before format comparison; corrected host check exit0, no product source or assertions changed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-f-conflict-resolution/repeat-ack.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/snapshot-ack-repeats.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-f-conflict-resolution/check-source.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/source-and-conflicts.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-f-conflict-resolution/evidence.zip :: evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Platform checks",
      "environment": "No supplied process receipt",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No native Windows runner; NOT RUN."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Android FGS/while-in-use, actual RTP/AudioRecord/SAF/OEM/Back and background-call runtime",
      "environment": "No device/emulator; adb list empty",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Compilation/JVM/headless Slint are not Android runtime execution."
    }
  ],
  "limitations": [
    "All evidence self-reported/local-process; no formal APPROVE or manual Actions dispatch/rerun.",
    "Rust377PASS/17ignored; two selected PCM separately PASS, remaining15 NOT RUN.",
    "JVM110 unique methods includes108 unchanged E +2 F harnesses (19 ImportStore scenarios,11 ImportOwners assertions); focused/full not summed.",
    "No Android runtime/native Windows; unsigned APK/Rust dev profile validation only.",
    "Initial scoped-fmt helper exit1 due missing git; corrected host check exit0, raw failure preserved.",
    "Old four Actions FAILURE are budget-blocked before steps; new push/PR description can trigger workflows automatically.",
    "Full effective GitHub merge policy unconfirmed; no PR224 merge, release or deployment."
  ]
}
```
