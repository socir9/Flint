# Etap D — izolacja mediów Androida, generacje capture i gain mikrofonu

Zaimplementowano OC-08, OC-09 i OC-10 na `integration` **14a5b5a46886976b5ee0e4697225d6ee0758ccfb**. Gałąź: `fix/android-stage-d-media-lifecycle`. PR #219 i #220 były już scalone przed rozpoczęciem zmian; #221 pozostawał otwarty przy ponownej kontroli. Nie przeniesiono jego kodu. Backend, kontrakty, wersja aplikacji, wydania i wdrożenia pozostają poza zakresem.

## Przyczyny i naprawy

**OC-08:** wspólne `rtcVideoStop` zatrzymywało kamerę, ekran, screen audio i zadania podglądu; samo uruchomienie kamery też zamykało screen audio. Teraz stop zawiera źródło i generację. Kamera i ekran mogą być publikowane niezależnie. Ekran ma pierwszeństwo w pojedynczym podglądzie lokalnym i zdalnym; usunięcie drugiego tracku nie usuwa odbieranego ekranu. Renderery mają fencing właściciela, a mikrofon i zdalne audio nie należą do operacji Camera OFF.

**OC-09:** Rust miał jeden permit i licznik dla obu źródeł; `before <= generation` dopuszczało stary stop po nowszym starcie. Kotlin nie sprawdzał właściciela stopu, a Activity nadpisywało wspólny identyfikator zgody. Rust ma oddzielne tokeny i stany źródeł oraz monotoniczne identyfikatory. JNI nadal przekazuje JSON bez zmiany ABI; admission `rtcCaptureRequest` i stop są synchronizowane z anulowaniem. Kotlin utrzymuje fence źródła/generacji, epoch połączenia, invalidację pending na reconnect i sprawdzenia po zawieszeniach SDK. Activity zapisuje niezmienne bilety zgody pod odrębnymi requestCode, z limitem ośmiu oczekujących dialogów. Stary callback nie dostaje danych nowego żądania.

Operacje SDK są serializowane mutexem. Każdy kontroler ma jedną wykonywaną i jedną zastępowalną operację oczekującą; permission wait można anulować bez czekania na systemowy dialog. Zakończenie SDK przez `CancellationException` nie zabija kontrolera i nie zostawia UI w `starting`. Close unieważnia sesję przed cleanup; Activity destroy zamyka scope, tracki, audio i silnik GPU. Nie dodano retry ani nowych wątków capture.

**OC-10:** Android zapisywał `input_volume`, lecz adapter audio pomijał gain. `rtcInputGain` teraz zmienia rzeczywiste próbki w `LocalAudioTrack.setAudioBufferCallback`, przed przekazaniem bufora WebRTC. Callback instaluje się przed uruchomieniem mikrofonu. Software AGC domyślnego mikrofonu jest wyłączone, by nie kompensowało tłumienia. Mute jest oddzielną bramką; zmiana gain nigdy jej nie otwiera. Obsługiwane są PCM S16/default, float i unsigned 8-bit, mono/stereo, granice `bytesRead`, saturacja i wartości niefinitywne.

W `StreamAudio` ten sam procesor tłumi tylko oryginalny bufor mikrofonu **przed** mikserem SDK. Dźwięk aplikacji pozostaje niezależny. Jest jedna publikacja mieszanego wejścia ADM, bez podwójnej publikacji mikrofonu. Stop screen audio przywraca trasę mikrofonu i jego bramkę fizyczną, zachowując mute/gain. Odbiorczy suwak screen-volume nadal reguluje cały otrzymany miks — oddzielnego receive gain dla składników tego miksu nie deklarujemy.

## Właściciele i lifecycle

Przed zmianą: `wspólny permit → rtcVideo → wspólny rtcVideoStop → kamera + ekran + screen audio`.

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> requested: nowe źródło/generacja
    requested --> starting: start i zgoda
    starting --> active: SDK potwierdza publikację
    requested --> stopping: cancel
    starting --> stopping: cancel
    active --> stopping: stop właściciela
    stopping --> idle: cleanup
    starting --> failed: błąd/odmowa/reconnect
    failed --> requested: jawna próba użytkownika, nowa generacja
```

| Źródło | Właściciel | Zatrzymanie |
| --- | --- | --- |
| Kamera | Room + camera generation | Wyłącznie Camera OFF; SDK zatrzymuje capture i zachowuje wyciszoną publikację do zamknięcia Room |
| Ekran / MediaProjection | Room + screen generation | Screen OFF, OS onStop lub close; cleanup tylko właściwego właściciela |
| Mikrofon | Room + mute intent + permission | Mute/close; gain nie zmienia intencji mute |
| Screen/application audio | StreamAudio + screen owner | Screen OFF/onStop/close; odtworzenie preferencji mikrofonu |
| Odbiór zdalny | Room i subskrypcje | Unsubscribe/disconnect/close; niezależny od lokalnych stopów |
| Local preview | Wybrany track + preview epoch | Odpięcie właściwego renderera; ekran ma pierwszeństwo |

UI rozróżnia requested, starting, active, stopping i failed. `call-camera` i `call-sharing` stają się true dopiero po potwierdzeniu SDK; timer odczytuje stan i nie ponawia startów. Osobno pokazuje potwierdzony stan app sound. Test mikrofonu w ustawieniach jest opisany jako **surowe wejście przed gain rozmowy**, zamiast pozornej regulacji miernika.

## Sprawdzone API

LiveKit Android **2.29.0**, WebRTC **144.7559.14**, SDK 35, minSdk 28, NDK **27.2.12479018**, JDK 17. Źródła przypiętej wersji potwierdzają kontrakty `setCameraEnabled`, `setScreenShareEnabled`, `ScreenCaptureParams.onStop`, `setAudioRecordEnabled`, `setAudioBufferCallback` i saturujący mikser. W bytecode przypiętego WebRTC wywołanie `AudioBufferCallback.onBuffer` występuje na pozycji 741, przed `nativeDataIsRecorded` na 787. Źródłowy JAR WebRTC zawiera tylko README; nie przedstawiamy go jako przejrzanego kodu. Szczegóły i hash: [sdk-api.json](stage-d-evidence/sdk-api.json), bytecode w archiwum.

## RED / GREEN i pokrycie

- RED Rust: spóźniony stop wysłał jedną komendę JNI po nowszym capture; oczekiwano zera. GREEN: odrzucenie starej generacji i osobne source stops.
- RED Kotlin: Camera OFF wywołało `setScreenShareEnabled(false)`; gain 25% był ignorowany. GREEN: izolacja i bufor outgoing.
- Dodatkowy RED: anulowana publikacja SDK zostawiała `starting`. GREEN: stan failed i kolejny start działa na tym samym kontrolerze.
- **191 PASS Rust/Slint**, 5 istniejących testów biblioteki ignored: 82 library, 102 binary, 6 adaptera Android Rust z atrapą JNI, 1 renderowany test komunikatów/pending UI.
- **24 PASS Kotlin**: 16 testów rzeczywistego mostka z atrapami SDK, 3 fence/concurrency, 5 PCM i miksera SDK. Sekwencje kamera/ekran/mikrofon, odmowy zgód, stare wyniki i onStop, close, reconnect, suspended completion oraz 100 cykli każdego źródła i 100 oczekujących toggle.
- **PASS** ARM64 Android `cargo check`, Android i desktop Clippy (domyślna polityka ostrzeżeń), Gradle Kotlin/Java oraz kompilacja źródeł instrumentalnych.
- **PASS** rustfmt czterech zmienionych plików i 0 nieformatowanych zmienionych fragmentów shared Rust. Pełny check `backend.rs`/`chat.rs` nadal **FAIL** na istniejącym formatowaniu: 72/41 residual hunks wobec 74/41 na bazie. Bez masowego formatowania niezmienionego kodu.

Wszystkie próby środowiskowe i błędy pośrednie zachowano. Wstępny błąd istniejącego testu ffplay wynikał z nieprzekazania SDL dummy do starego kontenera; przebieg z kontrolowanym dummy audio/video przeszedł. Żaden błąd setupu nie został uznany za RED produktu. [Pełne Test Evidence](stage-d-evidence/test-evidence.json), [receipts i czasy](stage-d-evidence/timings.md), [surowe logi/JUnit/timing HTML](stage-d-evidence/raw-evidence.zip), [hashe testowanych plików](stage-d-evidence/tested-sources.json).

## Pomiary przed i po — wyłącznie syntetyczne

| Pomiar | Przed | Po |
| --- | ---: | ---: |
| Niepotrzebny screen stop przy Camera OFF | 1 w RED | 0 |
| Stary stop przechodzący JNI po nowym capture | 1 w RED | 0 |
| Odrzucone stare stop w 100 cyklach kamery | brak fence | 99 |
| 100 Camera ON/OFF i 100 Screen ON/OFF | brak porównywalnego baseline stress | PASS obu sekwencji |
| Aktywne symulowane publikacje capture po stop | nie zmierzono | 0 |
| Zastosowanie gain | brak ścieżki native | zmienione próbki w pierwszym następnym callbacku |
| Camera/Screen ON/OFF, zgoda → track, gain latency na urządzeniu | NOT MEASURED | NOT MEASURED |
| Natywne zasoby/sterowniki/wątki po stop | NOT MEASURED | NOT MEASURED |

Sygnał stereo: sinus i zróżnicowana druga składowa. Skala jest liniowa względem **amplitudy PCM**, nie odczuwalnej głośności; 25% odpowiada około −12,04 dB, 50% −6,02 dB, 100% jest referencją.

| Gain | Peak S16 | RMS |
| ---: | ---: | ---: |
| 0% | 0 | 0 |
| 25% | 3000 | 1814,657 |
| 50% | 6000 | 3629,326 |
| 100% | 12000 | 7258,650 |

Test miksu potwierdza zachowanie screen PCM przy mute/zero gain oraz saturację sumy do −32768/32767. Czasy JVM z dwóch stress testów są zapisane w [kotlin-results.json](stage-d-evidence/kotlin-results.json); obejmują mocki/JIT i nie stanowią latencji urządzenia. Muted camera track pozostaje własnością Room zgodnie z SDK; zerowa liczba aktywnych symulowanych źródeł nie oznacza pomiaru zerowej liczby natywnych alokacji. [measurements.json](stage-d-evidence/measurements.json).

## Ograniczenia, ryzyka i etapy E/F

Nie było podłączonego urządzenia ani emulatora (`/dev/kvm` niedostępne). **NOT RUN:** fizyczna MediaProjection/CAMERA/RECORD_AUDIO, rzeczywisty outgoing encoder/RTP i dźwięk na drugim kliencie, sterowniki, sprzętowy teardown, linked JNI na urządzeniu, Windows i podpisany APK. Testy korzystają z prawdziwych typów callbacków SDK, ale Room, publikacje i odbiorca są symulowane. Nie używano przechwytywania ani widocznych GUI hosta. Rozmowy prywatne i kanały zachowują wspólny adapter; nie wykonano ich sprzętowej akceptacji.

Ryzyka do akceptacji: hardware AEC/NS i routing wejścia, współbieżna kamera + projekcja na różnych urządzeniach, przywracanie mikrofonu po screen audio, rzeczywisty reconnect i zamykanie Activity, kodeki hardware/H.264 fallback/AV1. Zmiana AGC może zmienić odczuwaną głośność referencyjną. Zgody Androida i istniejący foreground service pozostają obowiązkowe; OC-06/background microphone nie jest częścią tego PR.

**OC-08/09/10: zaimplementowane i zweryfikowane syntetycznie oraz kompilacyjnie.** Etap E może korzystać z oddzielnych właścicieli i fencing; jego realizacja i akceptacja fizyczna nadal są przed nami. Etap F nie jest wykonany ani zaakceptowany; przed pełną akceptacją wymagane są scenariusze na Androidzie i integracja zmian z pozostającym otwartym #221. Bez merge, deploymentu i wydania.


GitHub Actions: **4 NOT RUN — Actions budget**. Żaden krok nie wystartował; GitHub pokazuje FAILURE. Adnotacje i SHA: [github-ci.json](stage-d-evidence/github-ci.json). GitGuardian przeszedł dla commitu kodu `d05a559`. Nie zmieniano Actions.

## Test Evidence

Poniżej najważniejsze kontrole, a wszystkie 43 wpisy i przyczyny FAIL/NOT RUN znajdują się w `stage-d-evidence/test-evidence.json`. Dane lokalne są SELF-REPORTED; receipts zawierają rzeczywiste exit code, lecz nie ustanawiają autorytetu hosted CI.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"-e\", \"JAVA_HOME=/workspace/OrbitChat/work/stage-d/jdk17\", \"-e\", \"PATH=/workspace/OrbitChat/work/stage-d/curl-runtime/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\", \"-e\", \"CURL_CA_BUNDLE=/run/proxy-ca.crt\", \"-e\", \"CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target\", \"-e\", \"ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk\", \"-e\", \"ANDROID_NDK=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\", \"orbitchat-stage-d-rust\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/android-rust-check-jdk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-android-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-desktop-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-d/format_changed.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/format-shared-rust.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-complete.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-gain-red.json",
      "reason": "Expected RED: camera isolation failed and rtcInputGain was ignored (25% request still reported reference 100%)."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red-trust.json",
      "reason": "Expected RED: Camera OFF invoked setScreenShareEnabled(false)."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-boundary-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"/workspace/OrbitChat/screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-capture-red-online.json",
      "reason": "Expected RED: delayed capture stop crossed JNI after a newer generation (1 command, expected 0)."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\", \"--test\", \"call-feedback\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-verified.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/android/src/rtc.rs\", \"screenshare/android/src/mobile_audio.rs\", \"screenshare/tests/android_microphone_state.rs\", \"screenshare/tests/call-feedback.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rustfmt-focused.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend.rs\", \"screenshare/src/chat.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rustfmt-shared-full.json",
      "reason": "Existing-format FAIL: shared backend.rs/chat.rs already contain baseline formatting residuals. Changed hunks are formatted; 0 new residuals (format-scope.json)."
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
      "reason": "No execution receipt for this platform in the selected evidence directory."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN: MediaProjection/camera and microphone gain transmitted over LiveKit to a second real client",
      "environment": "No connected Android device; no /dev/kvm or emulator",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "JVM SDK mocks and PCM callbacks cannot establish hardware/driver, encoder, RTP, remote-audio or projection acceptance."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "NOT RUN: connectedReleaseAndroidTest / real Rust-JNI-Java invocation on Android",
      "environment": "NDK metadata check and Java instrumentation compilation only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No device/emulator; no linked/signed APK is claimed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / Headless ubuntu-24.04",
      "environment": "GitHub Actions; code commit d05a559; zero steps executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/github-ci.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39026602847/job/117378700316",
      "reason": "The job was not started because an Actions budget is preventing further use. GitHub conclusion FAILURE does not represent an executed test."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / Headless windows-2022",
      "environment": "GitHub Actions; code commit d05a559; zero steps executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/github-ci.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39026602847/job/117378700036",
      "reason": "The job was not started because an Actions budget is preventing further use. GitHub conclusion FAILURE does not represent an executed test."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions / compose-validation",
      "environment": "GitHub Actions; code commit d05a559; zero steps executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/github-ci.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39026600433/job/117378691738",
      "reason": "The job was not started because an Actions budget is preventing further use. GitHub conclusion FAILURE does not represent an executed test."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions / evidence-format",
      "environment": "GitHub Actions; code commit d05a559; zero steps executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/github-ci.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39026600384/job/117378691395",
      "reason": "The job was not started because an Actions budget is preventing further use. GitHub conclusion FAILURE does not represent an executed test."
    }
  ],
  "limitations": [
    "24 Kotlin tests PASS; 191 Rust/Slint tests PASS (82 library + 102 binary + 6 fake JNI + 1 rendered UI), 5 existing library tests ignored.",
    "Linux-only task executor. Windows native checks NOT RUN; full workspace and unrelated service/installer tests not run.",
    "Android ARM64 cargo check and Clippy PASS; Gradle production Kotlin/Java and instrumentation-source compilation PASS. Not a linked APK or real JNI/device test.",
    "PCM gain and SDK mixer verified on actual SDK callback interfaces; room/publications/receiver state in JVM tests are mocked. No claim of physically received audio or hardware latency.",
    "Gain is linear PCM amplitude, not linear perceived loudness. Software AGC disabled for microphone defaults; AEC/NS and device behavior still require physical validation.",
    "Screen audio uses one SDK ADM mix and one SCREEN_SHARE_AUDIO publication. Input gain/mute affect only microphone bytes before playback mixing; receiver screen-volume still controls the combined mix.",
    "Camera OFF intentionally retains the SDK-owned muted camera publication, with capture stopped. Room.close releases retained tracks. Active simulated capture counts are not native resource counts.",
    "Full shared-file rustfmt check remains FAIL on pre-existing style; focused files PASS and changed shared hunks have 0 formatting residuals.",
    "Clippy exits 0 under repository default warning policy; remaining Android/desktop warnings are recorded in logs.",
    "All setup failures, RED assertions and fixture failures remain in process receipts. No GitHub Actions edits, merge, deployment, release or version changes.",
    "PR219 and PR220 merged; PR221 open at last check, integration unchanged at 14a5b5a46886976b5ee0e4697225d6ee0758ccfb.",
    "Hosted CI: four jobs NOT RUN due to Actions budget; annotations and head SHAs retained in github-ci.json. GitGuardian SUCCESS for the code commit."
  ]
}
```
