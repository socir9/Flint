# PR #222 — promocja integracji C+D

Kod: `9eab97153afe77eab11d9c31054dc1260d1bf173`.
Rodzice merge: oryginalny D `2de198093508a6bf04f02495a1c183966fdc47ed`
i aktualny C `75d95d32d484fa9f209e9707598348e0ba9cfb4b`.
Integration pozostaje `14a5b5a46886976b5ee0e4697225d6ee0758ccfb`.
Oryginalna implementacja D `d05a559` i implementacja C `16f2163` pozostają przodkami.
Nie przepisano opublikowanej historii. Osobny worktree, brak force push/rebase.

#221 nadal jest otwarty; docelowa baza stacked PR #222 to
`fix/stage-c-bounded-media`. Końcowy SHA dokumentacji, potwierdzenie push,
aktualna baza i wynik hosted CI po push są podane w opisie PR.
[Manifest SHA i rodziców](evidence/stage-d-promotion/history.json),
[pełne numstat zakresu względem C, D oraz ACK](evidence/stage-d-promotion/diff-scope.json).

## Rozwiązanie integracyjne i zakres

C po promocji A+C pozwala na automatyczny merge kodu D. Jedyny konflikt tekstowy
był w `docs/coordination/client.md`: zachowano oba historyczne wpisy. Przejrzano
merge `chat.rs`, deklaracji Slint, backendu i Activity semantycznie, bez wyboru
całych plików ours/theirs. Potwierdzone fazy D współistnieją ze zbieraniem kandydatów,
sortowaniem i limitem czterech preload requests C. Produkcyjny dispatcher nadal
używa `or_insert(AttachmentIntent::Preload)` i zachowuje jawne Preview/Save.
Indeksowane callbacki A, geometria/prefetch każdej dodatkowej karty i proporcje
po eviction z C pozostają niezmienione.

Kod cache/scheduler/JNI i Android chat.slint pozostaje bajtowo zgodny z C.
Dwanaście plików D, w tym RTC Rust, Kotlin capture/fence/gain/screen audio,
JVM testy i konfiguracja Gradle, pozostaje bajtowo zgodnych z oryginalnym D.
Kluczowy blok capture_request_for…stop_video i CaptureFence/MicrophoneGain jest
zgodny z trial `ba97a75`; różnice całych RTC/StreamAudio względem trial wynikają
z wykluczenia późniejszych E/F. Nie kopiowano całych plików trial do tej integracji.

Nowa regresja łączy rzeczywisty scheduler i modele Slint C z adapterem Android
Rust D; atrapami są tylko wejście kodeka i JNI. Dekoder czeka na kontrolowanej
bramce i celowo kończy mimo anulowania. W tym czasie startuje ekran z audio,
kamera wykonuje ON/OFF, ekran i mute pozostają nienaruszone. Spóźniony wynik
przed reconnect aktualizuje wyłącznie miniaturę. Drugi wariant zmienia epoch,
ponownie łączy RTC, a dopiero potem zwalnia kodek: stare piksele i komendy starego
Rtc nie przechodzą do nowego UI/źródła. Nowy wynik ma inny kontrolowany kolor.
Sprawdzane są limit jednego dekodera, budżet i usunięcie referencji po Drop.
Nowy Android preview uruchamia istniejącą renderowaną regresję capture feedback
na rzeczywistym mobilnym AppWindow, bez kopii implementacji UI.

## Zachowane funkcje i właściciele

- C: RGBA LRU 32 MiB desktop / 16 MiB Android, UI reference release, viewport
  i pół ekranu prefetch, 40 dodatkowych kart, jeden decoder / kolejka ≤16,
  cancellation oraz własne scope/epoch. Oryginał ma oddzielny bounded loader.
  FFprobe 5 s / thumbnail 8 s / original 12 s, kill/wait/reap i file,pipe zachowane.
- D: osobne tokeny i ostatnie generacje camera/screen, id połączenia i epoch
  Kotlin, immutable consent tickets i limit 8 dialogów. Unikalny allocator id
  w Rtc nie jest współdzielony z thumbnail scope. Stare consent/onStop i stare
  stop/start nie przejmują nowego źródła. Bounded controller: jedna aktywna
  operacja i jedna zastępowalna oczekująca.
- Camera OFF zachowuje ekran, screen audio, mikrofon i odbiór. Screen OFF
  zachowuje kamerę i voice, a renderer jest odpinany dla właściwego tracku.
  UI pokazuje requested/starting/active/stopping/failed, a flagi aktywności
  wynikają z potwierdzenia SDK.
- MicrophoneGain modyfikuje outgoing PCM w AudioBufferCallback przed WebRTC
  nativeDataIsRecorded; 0% zeruje mic, 100% zachowuje referencję. Mute jest
  oddzielną bramką. StreamAudio tłumi tylko mic przed mikserem, nie screen PCM;
  jedna publikacja ADM, odtworzenie trasy/gain/mute po stop screen audio.
  Zachowano saturację, granice bytesRead i obsługę S16/float/u8.

JVM obejmuje 16 testów mostka, 3 fence i 5 PCM; rzeczywiste klasy/typy SDK,
mockowane Room/publikacje/receiver. Obejmuje 100 Camera ON/OFF, 100 Screen ON/OFF,
100 pending toggles, renderer ownership, suspended completion, stale consent/onStop,
reconnect i gain/mute/mix. Nie są to testy fizycznego RTP/MediaProjection.

## JNI i następny etap E

C zachowuje instancyjne `FlintActivity.thumbnailImage` i `thumbnailVideo`,
oba `(Ljava/lang/String;JII)[B`; `frame` ma taki sam deskryptor i oddzielny cel
playback/RTC. Thumbnail retriever jest per job/finally-release, JNI local frames
są zwalniane, długość RGBA sprawdzana. Nie używa playback cache retrievera.
`request(String,String):String` pozostaje `(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;`.
D przechodzi przez ten istniejący ABI, z id/source/generation w JSON; Activity
zachowuje immutable consent tickets i nativeSetActivity/nativeClearActivity.

E musi zachować te dekodery przy dodaniu procesowego CallSession/Hub:
RTC/frame/request trafia do process owner, a thumbnail/playback do właściwego
właściciela Activity. Nie zastępować całego native.rs wersją jednej strony.
F później wymaga statycznej klasy importRequest/Class GlobalRef po Activity
destroy, z lease importu i detach E. Back F musi zachować explicit mute E.
W tym PR nie ma CallSession, microphone FGS E, ImportStore/ImportLease F ani Back F.
Istniejący ScreenAudioService D pozostaje przy audio projekcji; nie jest FGS E.

## Format i granice walidacji

Globalny cargo fmt nadal FAIL na odziedziczonym formatowaniu. Read-only porównanie
rustfmt z obiema bazami: backend 72 hunków wobec C 74 / D 72, chat 40 wobec C 40 /
D 41. **Zero nowego długu formatowania** w zmienionych plikach Rust po poprawieniu
kolejności dwóch nowych deklaracji modułów testowych. Nie formatowano masowo legacy.
Pierwszy scope probe porównał cały RTC z trial zawierającym E i zwrócił exit 1;
poprawiona kontrola porównuje właściwy blok capture i oryginalne źródła C/D. Nie był
to błąd produktu; wszystkie receipts, także FAIL probe i formatowania, są zachowane.

Testy są lokalne headless na Linux, Rust 1.98.0 / Slint 1.18.1 / FFmpeg7.1.5.
Android SDK35 / NDK27.2 / JDK17 / Gradle8.11.1. Bez host capture/GUI i bez
produkcyjnego podpisywania, wydania ani deploymentu. Windows i fizyczny Android
pozostają NOT RUN; mocki i kompilacja nie certyfikują OS consent, sterowników ani RTP.

## ACK i gotowość do review

#225 nadal jest otwarty na `38df381e17f217371e45e32d84ab5afa29591ef9`.
Osobny lokalny worktree C+D+#225: `880c57b7285ceca3a6af994896c8a63b67750dab`.
Jedyna dodatkowa zmiana źródłowa to `backend/stage_b_tests.rs`. Poprawka fixture
nie wchodzi do zakresu D. Wyniki D oraz tymczasowej integracji są raportowane osobno.

**Gotowy do review jako stacked C→D po pomyślnej walidacji lokalnej.** To
nie oznacza wykonania hosted CI ani natywnej akceptacji. Przed E: review C i D,
osobne rozstrzygnięcie #225 i istniejących bramek CI, następnie procesowy JNI/FGS
z zachowaniem C thumbnail i D capture fencing. #223 pozostaje draft; nie jest
aktualizowany tutaj. #224 i wszystkie inne gałęzie PR pozostają poza zadaniem.

Wstępny APK audit porównał bibliotekę przed stripowaniem z biblioteką w APK
(exit 1). Gradle usuwa niepotrzebne symbole. Poprawiony audit weryfikuje, że
wejście Gradle jest aktualnym JNI, niezależnie wykonuje llvm-strip z tego samego
NDK i porównuje wynik bajtowo z APK. Wynik PASS, bez zmiany kodu ani ponownego
pakowania. Sprawdza też bieżące eksporty JNI i cztery LOAD alignment 16384.

## Wykonane kontrole

| Kontrola | Wynik | Exit |
|---|---|---:|
| C+D Rust workspace lib/bins/tests, synthetic-media-tests, serial/no-fail-fast | **359 PASS / 0 FAIL / 17 default ignored**, 33 suites | 0 |
| Wspólny capture/thumbnail fencing + adapter Android Rust | **7 PASS**, także pełny workspace | 0 |
| A indexed attachments, priorytety Preload/Preview/Save, bounded 4 | **PASS** w pełnym Rust | 0 |
| Android preview, Slint rendering i fazy capture | **16 PASS / 0 FAIL** | 0 |
| 40 dodatkowych kart, indeksy >30, eviction/proporcje, 100/500 obrazów | **PASS desktop i Android**, rzeczywiste UI | 0 |
| FFmpeg deadline/cancellation/output limits/kill/reap/file,pipe | **PASS**, rzeczywiste procesy | 0 |
| JVM D (camera/screen/audio/renderer/consent/onStop/reconnect/100 cycles/gain) | **24 PASS / 0 FAIL / 0 skipped**, 3 suites | 0 |
| ARM64 cargo check | **PASS** | 0 |
| JNI dev link, ELF LOAD alignment ≥16 KiB | **PASS** | 0 |
| Gradle Java/Kotlin, JUnit i APK+AndroidTest build | **PASS**; brak instalacji/urządzeniowej instrumentacji | 0 |
| Deskryptory thumbnailImage/Video, JNI exports i current lib w APK | **PASS** | 0 |
| Clippy Linux workspace i Android ARM64 | **PASS**, domyślna polityka ostrzeżeń | 0 |
| Scoped Rust formatting/debt compare C oraz D | **PASS**, zero nowego długu | 0 |
| Global cargo fmt | **FAIL**, odziedziczony dług | 1 |
| Tymczasowe C+D+#225, cała aplikacja / reconciliation/account/reconnect/replay | **118 PASS / 0 FAIL** | 0 |
| Tymczasowe C+D+#225 ACK standard/load/overlap | **100/100 każdego = 300 PASS**, sprawdzono 1 wykonany test w każdym run | 0 |
| SHA/ancestors/scope i 249 źródeł/build po kontrolach | **PASS** | 0 |
| Fizyczny Android / native Windows | **NOT RUN** | — |
| Hosted CI nowego HEAD | **NOT RUN przed push**; aktualny wynik i linki w opisie PR | — |

[Dokładne komendy i exit codes](evidence/stage-d-promotion/TEST_EVIDENCE.json),
[automatyczne czasy task-report.py](evidence/stage-d-promotion/timings.md),
[JVM wyniki](evidence/stage-d-promotion/jvm-counts.json),
[ACK 300 powtórzeń](evidence/stage-d-promotion/ack-repetitions.json),
[logi/JUnit/skrypty odtworzenia](evidence/stage-d-promotion/raw-evidence.zip).
Poprzedzające poprawki failures kontroli scope/format są zachowane i wyjaśnione;
nie oznaczono ich PASS. Suity z 0 cases nie zwiększają liczby testów.

Zbudowano niepodpisany APK kontrolny z **aktualnym JNI dev**, bez release/LTO,
produkcyjnego podpisu/publikacji ani instalacji. Build istniejącego wariantu
Gradle release wynika z konfiguracji JNI źródeł; nie jest wydaniem produkcyjnym.
[Hash APK/lib i ELF/JNI verification](evidence/stage-d-promotion/apk-verification.json).
Jeden passing run starego fixture na D nie dowodzi stabilizacji; #225 pozostaje
osobną zależnością. Kontrole powtórzone na końcowym dokumentacyjnym HEAD są
wskazane w opisie PR, z potwierdzeniem identyczności testowanych źródeł.

## Test Evidence

SELF-REPORTED; lokalne receipts mają rzeczywiste exit codes, bez autorytetu hosted CI.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/repeat-ack.py\", \"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-8f3e90a1742fefab\", \"100\", \"/workspace/OrbitChat/work/promote-d/evidence/ack-repetitions.json\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures. Temporary C+D+#225 SHA 880c57b.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-ack-300.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures. Temporary C+D+#225 SHA 880c57b.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-ack-main.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-android-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-apk.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-apk-verification-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-apk.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-apk-verification.json",
      "reason": "Initial audit compared unstripped Rust JNI with Gradle-stripped APK JNI. Corrected audit independently strips the just-linked library and matches APK byte-for-byte; no production code change."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-combined-generation.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/format-debt.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-format-debt-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/format-debt.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-format-debt.json",
      "reason": "New test-module declaration order needed rustfmt; corrected before tested code SHA 9eab971. Zero new format debt after correction."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-format-global-final.json",
      "reason": "Inherited format debt remains. Read-only comparison with C and D confirms zero new debt; no mass reformat."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-format-global.json",
      "reason": "Initial global rustfmt failure includes inherited legacy and the subsequently corrected new module order."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/OrbitChat/work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \":app:assembleRelease\", \":app:assembleReleaseAndroidTest\", \"--no-daemon\", \"--max-workers=2\", \"--console=plain\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/OrbitChat/work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \"--no-daemon\", \"--max-workers=2\", \"--console=plain\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-gradle-junit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-jni.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-jni-all-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-jni.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-jni-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-scope.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-scope-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-scope.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-scope.json",
      "reason": "Initial probe compared entire RTC with trial including E. Corrected block comparison and original C/D source preservation pass; no E/F imported."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-source.py\"]",
      "environment": "Local Linux x86_64 / Rust1.98 / Slint1.18.1 / FFmpeg7.1.5; Android SDK35 NDK27.2 JDK17 Gradle8.11.1; owned synthetic/headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-d-promotion/d-source-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Native Windows Flint unit/integration and media acceptance",
      "environment": "Native Windows executor unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_D_PROMOTION.md",
      "reason": "No Windows executor; not run."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Physical Android JNI/MediaProjection/camera/screen audio and outgoing RTP acceptance",
      "environment": "No device or emulator supplied",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_D_PROMOTION.md",
      "reason": "Synthetic SDK/Slint/JVM tests and linked APK do not certify actual OS/hardware/RTP behavior."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions for promoted PR222 HEAD",
      "environment": "Hosted CI, report prepared before branch update",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/pull/222/checks",
      "reason": "Current post-push hosted result is recorded in the updated PR description; local receipts are not hosted CI."
    }
  ],
  "limitations": [
    "PR/report self-reported; local receipts are not hosted CI authority.",
    "17 default ignored Rust cases remain ignored, not PASS.",
    "Global fmt FAIL on inherited debt, no new debt; intermediate scope/format failures retained.",
    "Native Android/Windows acceptance NOT RUN. APK uses dev JNI, unsigned, no release/signing/deployment.",
    "ACK fixture change belongs only to temporary #225 integration.",
    "Final documentation HEAD focused recheck and current hosted CI are recorded in PR description; source/build bytes remain pinned to 9eab971."
  ]
}
```
