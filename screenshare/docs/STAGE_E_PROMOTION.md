# PR #223 — promocja integracji C+D+E

Stan: **OPEN / DRAFT**, stacked na `fix/android-stage-d-media-lifecycle` (#222).
**Pełny workspace Rust C+D+E ma FAIL opisany poniżej; nie deklarujemy całej regresji GREEN.**
To integracja istniejącej implementacji E; bez merge PR, wydania, podpisywania
produkcyjnego ani deploymentu. Akceptacja fizycznego Androida i natywnego Windows
pozostaje **NOT RUN**. Bieżące końcowe SHA i stan po push podaje również opis PR.

## Historia i konflikt

Stary E: `3ed6c6d57cfc7adfef223f71c006095c2e7e2e9a`, z oryginalną implementacją
`35ef6b10cd80143ac5db898d8ccd2877accf588d` — oba pozostają przodkami. Do potomka E dołączono D
`b6f9173071344f98f5fb322e3668e5e1f877f8fe`, zawierający C
`75d95d32d484fa9f209e9707598348e0ba9cfb4b` i integration
`14a5b5a46886976b5ee0e4697225d6ee0758ccfb`. Wspólna baza E/D to
`2de198093508a6bf04f02495a1c183966fdc47ed`.

Nowy commit kodu: `7bca805f402fa3075c21b3c8a0e0ae74caaa98c7`. Rodzice, w tej kolejności: stary E `3ed6c6d`
i aktualny D `b6f9173`. Izolowany worktree: `/workspace/work/stage-e-promotion/tree`;
lokalna gałąź `task/stage-e-promotion`. Bez rebase, squash ani force push.
Drzewo kodu `73245258a93473d1a92b100387de071b84aac040` jest identyczne z niepublikowanym snapshotem C+D+E `79050d16db13848465a091d4e79ea62cfbb2f54b`, wykorzystanym do izolacji ACK. Testy i końcowy manifest 339 SHA-256 źródeł/build obejmują rzeczywisty połączony kod;
końcowa dokumentacja nie zastępuje go artefaktem z dawnego trial.

Dwa konflikty tekstowe rozwiązano semantycznie:

- `android/src/native.rs`: dispatcher i osobne thumbnail methods C zachowano
  razem z procesowym SERVICES E; doprecyzowano, że tylko metoda `frame` z drogą
  `rtc`/`rtcLocal` może korzystać z CallSession. Miniatura nigdy nie trafia do RTC.
- `tests/android_microphone_state.rs`: zachowano testy E dotyczące reconnectu
  i tożsamości powiadomienia oraz moduły D do wspólnej regresji capture/thumbnail.

Przejrzano też automatyczne scalenia Activity, chat, login i mobilnego Slint.
Nie wybierano hurtowo ours/theirs. Z trial `test/final-stabilization-a-f`
odczytano `FINAL_CODE_REVIEW.md`, `FINAL_STABILIZATION_A_F.md` i konkretne fragmenty
JNI; tych raportów nie było na E/D. Nie kopiowano całych plików produktu trial
ani rozwiązań F. Aktualne C/D miały pierwszeństwo przed jego starszym snapshotem.

## Proces i Activity

`CallSession` jest singletonem w pamięci procesu, z application context i słabą
referencją do bieżącej Activity. Posiada jeden `RealtimeBridge` i Room. Kotlin
odłącza wyłącznie UI podczas recreation. Rust zachowuje Hub/RTC w procesie,
a nowy adapter UI odczytuje `resumed_call`, faktyczny mute i connected; nie
wykonuje kolejnego join. Stare `detach` i `nativeClearActivity` sprawdzają
tożsamość Activity, więc nie odpinają jej następcy.

Stary ChatRuntime i referencje obrazów należą do UI i są zwalniane; nowe UI
otrzymuje nowy scheduler miniatur. Regresja uruchamia rzeczywisty scheduler i
Slint kolejno na dwóch AppWindow, zachowując ten sam Rust Rtc i permit screen:
nowe miniatury działają, Drop usuwa piksele, liczba fake-JNI connect pozostaje 1.
Test CallSession zachowuje ten sam mockowany Room/bridge przy recreation,
odrzuca spóźnione odłączenie starej Activity i sprawdza pojedyncze release przy End.
To testy właścicieli i adapterów, nie dowód działania OS/SDK na telefonie.

## Routing JNI

| Wywołanie | Właściciel i kontrakt |
|---|---|
| `request`: wszystkie `rtc*`, `audioRoute`, `files`, `sessionRead/Write/Clear` | `SERVICES` → `CallSession.request`; działa bez Activity. Deskryptor `(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;`. |
| Pozostałe `request`, m.in. pick/save/result, playback, microphone test, UI, updater | Bieżąca `ACTIVITY` → `FlintActivity.request`; po detach zwraca błąd zamiast utrzymywać zniszczone UI. |
| `frame` z `rtc` lub `rtcLocal` | `CallSession.frame`, proces; deskryptor `(Ljava/lang/String;JII)[B`. |
| Pozostały playback `frame` | Instancja Activity, jej retriever/playback. |
| `thumbnailImage`, `thumbnailVideo` | Zawsze instancyjne Activity, `(Ljava/lang/String;JII)[B`; osobny decoder per job/finally-release, RGBA i kontrola długości, JNI local frame. |
| `nativeSetSession` / `nativeEndCall` | Procesowy owner GlobalRef / Hub; End niesie id połączenia i przechodzi account/session fencing. |
| `nativeSetActivity` / `nativeClearActivity` | Aktualna instancja UI; clear usuwa GlobalRef tylko dla zamykanej Activity. |
| `nativeBack` | Istniejący callback E i słabe UI; bez hierarchii Back F. |

Sprawdzono deskryptory skompilowanych klas `javap`, typowanie ARM64 i eksporty
aktualnej biblioteki w APK. Nie utożsamiamy tego z runtime JNI po recreation.
Kontrakt dla późniejszego F: statyczny `importRequest` przez Class GlobalRef
bez silnej Activity oraz process-safe release/lease importów. **Nie dodano**
teraz `ImportStore`, `ImportLease`, static importRequest ani cleanup SAF.

## FGS i prywatność mikrofonu

Zachowano `CallForegroundService`, `CallLifecycle`, `CallSession` i `RtcHost` E.
Jeden nieeksportowany microphone FGS jest kotwicą OS, a nie drugim właścicielem
Room. `ScreenAudioService` z D nie wrócił; screen audio używa FGS rozmowy,
z osobną zgodą MediaProjection/SDK. Manifest, min/target i wersja są zachowane.

Start wymaga RECORD_AUDIO i widocznego UI przy nowym FGS. ACK jest związany
z aktualnym id i timeoutem **5000 ms**. Przed ACK publikacja i ADM pozostają
wyłączone. Test rzeczywistego CallSession sprawdza brak timeoutu przy 4999 ms
i zakończenie przy 5000 ms, odmowę uprawnienia/background/systemowego startu,
stary ACK, utratę usługi i stare End wobec kolejnej rozmowy; IPC jest mockowane.
Home/blokada istniejącej sesji zachowuje owner/FGS. End/logout/terminalne RTC
i utrata usługi unieważniają capture, zerują mikrofon, zamykają tracki/Room
i usuwają usługę/powiadomienie. Stare immutable PendingIntent mają odrębny UUID.
`START_NOT_STICKY` i brak zapisu zgody/call/capture blokują automatyczny restart
po process kill. JNI może nadal posiadać procesowy singleton, ale nie aktywny Room
ani referencję do zniszczonej Activity.

Uzupełniono istniejące E w dwóch miejscach wynikających z bramki prywatności:

- Wyciszony startup Rtc wymaga świadomego `set_muted_explicit`; domyślny snapshot
  ani timer nie mogą go odciszyć. Android UI zaczyna i kończy rozmowę jako muted.
  Desktop zachowuje dotychczasowe zachowanie. Regresje wcześniejszych jawnych
  prób używają jawnego API, z zachowaniem wszystkich asercji odmowy i retry.
- Końcowa faza startu sprawdza connection/transport/microphone intent przed
  i po zawieszalnym ACK/publikacji. Reconnect albo nowsze mute podczas startu
  nie przywracają wcześniejszej zgody. `microphonePrivacyEpoch`, natychmiastowe
  zerowanie PCM/ADM i wymaganie nowego kliknięcia po reconnect pozostają.

Regresje obejmują 100 kontrolowanych startup ACK/reconnect, 100 zawieszonych
unmute ACK z camera/screen/reconnect, opóźnioną publikację podczas reconnect,
100 cykli lifecycle i istniejące po 100 camera/screen/pending toggles.
Gain jest niezależny od mute; screen PCM nie otwiera fizycznego mikrofonu.
Wyniki tych syntetycznych testów nie potwierdzają RTP ani zachowania OEM.

Android 14+ nadal egzekwuje while-in-use i zakaz nowego startu microphone FGS
z tła. Nie dodano obejść, receivera boot ani automatycznego odzyskiwania capture.
Należy sprawdzić urządzeniowo moment Home podczas startu, revoke, Doze/OEM,
powiadomienia przy odmowie POST_NOTIFICATIONS i rzeczywiste pięciominutowe RTP
po blokadzie. Timeout 5 s jest konfiguracją, nie pomiarem opóźnienia telefonu.

## Zachowanie C+D i ochrona zakresu

Byte comparison z D potwierdza niezmienione thumbnail cache/UI scheduler,
bounded loader, process/FFmpeg, geometrię Android chat.slint, CaptureFence,
MicrophoneGain i konfiguracje build. Zachowano 32/16 MiB RGBA, jeden decoder,
kolejkę ≤16, viewport/prefetch, maksymalnie cztery preload requests,
`AttachmentIntent::Preload`, indeksowane załączniki i geometrię 40 kart.
FFmpeg ma własne timeout/output/protocol/kill/reap; miniatury nie używają playback.
Budżet pikseli nie jest limitem RSS/GPU ani oryginałów.

D zachowuje niezależne źródła camera/screen/screen audio, generation fencing,
immutable consent tickets, potwierdzone fazy capture, outgoing PCM gain i mute.
Wspólne regresje obejmują późny wynik dekodera równolegle z capture/reconnect
oraz zwalnianie miniatur; Android preview renderuje rzeczywisty mobilny Slint.
Nie zmieniono backendowych kontraktów, `server/`, `contracts/`, `infra/`, CI,
wersji, podpisów, upload complete guard ani innych PR. #225 nie wchodzi do E.

## Walidacja

| Kontrola | Wynik | Exit |
|---|---|---:|
| C+D+E — cały Rust workspace lib/bins/tests, synthetic-media-tests, no-fail-fast, serial | **FAIL: 3 targets** — ACK checkpoint, zegar wideo w emoji-rendering, timeout sidebar UI; 17 default ignored | 101 |
| C+D+E — Android adapter / cache/capture/recreation / mute/gain / stare id | **10 PASS** w powyższym workspace; nie zmienia to łącznego FAIL | część powyższego |
| Sidebar — ten sam harness i asercje, osobne uruchomienie | **1 PASS**; pierwszy FAIL zachowany | 0 |
| Wideo — osobno przy FFmpeg5 i FFmpeg7 | **FAIL**; nie zmieniono testu ani deadline | 101 / 101 |
| Wideo — ten sam binary/assertion przy zmniejszonym obciążeniu | **1 PASS**; wszystkie wcześniejsze FAIL pozostają | 0 |
| Dwa jawnie uruchomione ignored testy własnego syntetycznego PCM | **2 PASS** — initial gain i gain/mute/unmute, bez urządzeń | 0 |
| JVM D+E, rzeczywisty bridge i CallSession, mockowane SDK/IPC | **44 PASS, 0 FAIL, 0 skipped**, 6 suites; 100 call lifecycle, camera/screen oraz dwa warianty 100 overlap | 0 |
| Android preview — Slint/capture feedback, 40 kart, 100/500, proporcje i release | **16 PASS, 0 FAIL**, 7 targets (0-case targets nie zwiększają liczby PASS) | 0 |
| ARM64 cargo check | **PASS** | 0 |
| Bieżący JNI dev — rzeczywisty ARM64 link z max-page-size=16384 | **PASS** | 0 |
| Java/Kotlin, JVM, assembleRelease, assembleReleaseAndroidTest, lintVitalRelease | **PASS**; unit XML pochodzi z rzeczywistego wykonania, późniejszy build reuse jest jawny w logu | 0 |
| javap — instancyjne thumbnail/frame/request i procesowe CallSession/native descriptors | **PASS** | 0 |
| APK — current JNI po niezależnym strip, eksporty, manifest, ARM64, wszystkie 4 ELF 16 KiB i zipalign 16 KiB | **PASS** | 0 |
| Clippy Linux workspace lib/bins/tests i Android ARM64 | **PASS**, domyślna polityka ostrzeżeń; bez allow/deny override | 0 / 0 |
| Scoped rustfmt / porównanie długu obu rodziców | **PASS**, zero nowego długu Rust | 0 |
| Global cargo fmt | **FAIL**, odziedziczony dług | 1 |
| C+D+E+#225 — cała aplikacja / account/logout/reconnect/replay | **118 PASS, 0 FAIL** | 0 |
| C+D+E+#225 — standard / runtime load / overlapping refresh | **100/100 każdego = 300 PASS**, każdy run wykonał 1 właściwy test | 0 |
| Historia, scope i 339 źródeł/build | **PASS**, zachowani przodkowie E/D/C; ACK/F poza kodem E | 0 |
| Natywny Windows / fizyczny Android / urządzeniowy RTP i tło | **NOT RUN** | — |
| Hosted CI nowego HEAD | **NOT RUN przed push**; aktualny stan w Checks i opisie PR | — |

[Dokładne komendy, exit codes i ograniczenia](evidence/stage-e-promotion/TEST_EVIDENCE.json),
[czasy wygenerowane przez task-report.py](evidence/stage-e-promotion/timings.md),
[JVM counts](evidence/stage-e-promotion/jvm-counts.json),
[ACK 300](evidence/stage-e-promotion/ack-repetitions.json),
[hash APK/JNI i alignment](evidence/stage-e-promotion/apk-verification.json),
[snapshot źródeł](evidence/stage-e-promotion/source-snapshot.json),
[historia](evidence/stage-e-promotion/history.json),
[logi, JUnit i helpery odtworzenia](evidence/stage-e-promotion/raw-evidence.zip).
Pierwszy pełny workspace ma receipt exit 101; jego stdout był w terminalu.
Osobne logi diagnostyczne zachowano w archiwum. Wyniki częściowe nie są łącznym PASS.


Środowisko lokalne: Linux x86_64, Docker, Rust 1.98.0 / Slint 1.18.1;
JDK 17.0.20.1 / Gradle 8.11.1 / AGP 8.7.3 / SDK35 / NDK27.2.12479018; FFmpeg 5.1.9.
Wyłącznie headless i własne syntetyczne fixture, bez host capture i GUI.
Default ignored oraz zadania Gradle NO-SOURCE/SKIPPED nie są zaliczane do PASS. Dwa z 17 domyślnie ignored testów, wymagające wyłącznie FFmpeg i własnego syntetycznego PCM, uruchomiono dodatkowo jawnie: 2 PASS; pozostałych 15 nie uruchamiano.
APK to niepodpisany wariant Gradle release z bieżącym JNI **dev**, nie wydanie.

Zachowano nieudane próby: JRE bez javac zatrzymało Gradle przed testami;
pierwszy ARM64 użył hostowego clang i nie znalazł nagłówków Androida; pierwsza
kontrola formatu helperem nie miała git w kontenerze, a następny ARM64 zatrzymał się na brakującym curl dla Skia. Uzupełniono wyłącznie izolowany obraz narzędziowy. Pierwszy JVM miał 42 testy,
z czego trzy nowe fixture CallSession zatrzymały się na niemockowanym Uri/Intent;
poprawiono granicę IPC, bez zmiany asercji. Późniejsze wyniki są osobnymi receipts.
Globalny rustfmt ma FAIL na odziedziczonym długu, a scoped comparison z oboma
rodzicami ma zero nowego długu. Nie dodano sleep, ignore ani słabszych asercji.

Pełny workspace C+D+E zakończył się exit 101: snapshot ACK (checkpoint),
`emoji-rendering::repair_volume_adjustment_keeps_video_process_and_clock_running`
(`count > 3`) i `gui_zip_ui::sidebar_input_settings_and_message_shapes_use_the_actual_ui`
(timeout). Nie uznajemy pełnej regresji za GREEN. Test i implementacje wideo,
sidebar/appearance oraz całe desktop UI są byte-identical z D. Sidebar przeszedł
w osobnym uruchomieniu; wideo ponownie FAIL zarówno z FFmpeg 5.1.9 w kontenerze,
jak i 7.1.5 w headless runtime hosta. Przy zmniejszonym obciążeniu ten sam, niezmieniony binary emoji-rendering przeszedł tę samą asercję (osobny receipt exit 0). Ten sam test wideo przeszedł w aplikacji
C+D+E i w osobnej pełnej aplikacji z #225. To obserwacja niestabilności/limitu
fixture; nie jest dowodem wyeliminowania jej przyczyny. Nie zmieniano tych testów
ani produkcyjnego playback w zakresie E. Receipts zachowują wszystkie FAIL.

## ACK — osobna tymczasowa integracja

#225 był OPEN na `38df381e17f217371e45e32d84ab5afa29591ef9`.
Tymczasowy worktree C+D+E+#225: `a511f96cf590bd41dfb400b1f6e5c5075529a792`; jego rodzice to niepublikowany snapshot C+D+E `79050d16db13848465a091d4e79ea62cfbb2f54b` oraz HEAD #225. Snapshot ma rodziców E i D oraz te same 339 źródeł/build co promowany kod. Po skończonej walidacji usunięto wyłącznie zużyty kontener ACK, nie worktree ani gałęzie; jedyny dodatkowy plik źródłowy
wobec kodu E to `screenshare/src/backend/stage_b_tests.rs`. Nie kopiowano poprawki
fixture do E ani nie zmieniono #225. Wyniki C+D+E i C+D+E+#225 są rozdzielone
w tabeli oraz receipts. Pojedynczy PASS starego fixture na E nie dowodzi jego
stabilizacji; standard/load/overlapping refresh sprawdzono osobno po 100 run.

## Hosted CI i akceptacja

Przed push nowego HEAD: **NOT RUN**. Poprzedni E `3ed6c6d` ma pięć
jobów Actions z `steps_count=0` i adnotacją: “The job was not started because
an Actions budget is preventing further use.” To **BLOCKED / NOT RUN**, nie
wykonane testy zakończone failure. [Snapshot API](evidence/stage-e-promotion/ci-before.json)
zawiera odnośniki do Windows/Linux, compose i formatowania evidence.
Nie zmieniono CI ani polityki bramek. Aktualny stan nowego HEAD po zwykłym
fast-forward push jest podany w opisie [PR #223](https://github.com/socir9/OrbitChat/pull/223)
i w [Checks](https://github.com/socir9/OrbitChat/pull/223/checks). Lokalny PASS
nie jest autorytetem hosted Actions. Zmiany pozostają Draft, bez akceptacji merge/release.


Fizyczny Android: **NOT RUN** — adb nie wykazał urządzeń, brak emulatora/KVM.
Natywny Windows: **NOT RUN** — brak runnera. Wymagana przed akceptacją próba
dwóch klientów: nonzero RTP, Home i blokada ≥5 min, mute/gain/screen audio,
camera/screen w obu kolejnościach, reconnect bez automatycznego unmute,
recreation bez drugiego Room, End z powiadomienia, logout/account switching,
revoke, stare PendingIntent/callbacki oraz process kill bez wznowienia capture.
Kompilacja instrumentacji, mocki i syntetyczny PCM nie zastępują tej bramki.

Źródła/build końcowego HEAD porównano z manifestem testowanego kodu;
historia zawiera oryginalne SHA E/D/C. Raport i receipts są lokalnymi dowodami
procesów (SELF-REPORTED), bez deklaracji autorytetu hosted CI.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/repeat-ack.py\", \"/workspace/work/stage-e-promotion/ack-app-tests\", \"100\", \"/workspace/work/stage-e-promotion/evidence/ack-repetitions.json\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/ack-300.json",
      "exit_code": 0,
      "code_reference": "a511f96cf590bd41dfb400b1f6e5c5075529a792"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/ack-full-app.json",
      "exit_code": 0,
      "code_reference": "a511f96cf590bd41dfb400b1f6e5c5075529a792"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/android-preview.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-apk.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/apk-audit.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check-complete-tools.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check-ndk.json",
      "reason": "Minimal container lacked curl for Skia download. Dedicated tool image completed the same check without source changes.",
      "exit_code": 101,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check.json",
      "reason": "Incorrect initial compiler selection used host clang without Android headers; target-specific NDK compiler configured afterwards.",
      "exit_code": 101,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/clippy-android.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/clippy-linux.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-jni.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/compiled-jni-descriptors.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-jni.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/compiled-jni-final.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-source.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/final-source.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-source.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/frozen-sources.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/global-rustfmt.json",
      "reason": "Inherited formatting debt; comparison against both parents finds zero new Rust formatting hunks.",
      "exit_code": 1,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:assembleRelease\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-apk-final.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-final.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-jdk17.json",
      "reason": "42 cases / 3 failures in new CallSession fixtures: missing OS Intent/Uri mock. IPC mock corrected without weakening assertions; later 44/44 pass.",
      "exit_code": 1,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-transport-final.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm.json",
      "reason": "Configuration stopped before tests because the preinstalled JRE lacked javac. Local JDK17 used for subsequent builds.",
      "exit_code": 1,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-gui-tests\", \"sidebar_input_settings_and_message_shapes_use_the_actual_ui\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/isolated-sidebar-ui.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/isolated-video-clock.json",
      "reason": "Unchanged video test still fails count > 3 in its original emoji-rendering harness; retained, not converted to PASS by other runs.",
      "exit_code": 101,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/jni-link.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/reduced-load-video-clock.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/rust-workspace.json",
      "reason": "Exit 101: ACK checkpoint, video frame-count test in emoji-rendering and sidebar UI timeout. All failures retained; affected tests/implementations unchanged from D.",
      "exit_code": 101,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-scope.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scope-regression-origin.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-scope.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scope-review.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/format-debt.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scoped-rustfmt-host.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/format-debt.py\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scoped-rustfmt.json",
      "reason": "Helper could not find git in the original Rust container; corrected host orchestration uses the same container rustfmt.",
      "exit_code": 1,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/.orbitchat-integration/cargo-target/debug/deps/screenshare-54e21548dad3726b\", \"microphone::tests\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64; Rust1.98/Slint1.18.1; owned headless fixtures; Docker Debian12/FFmpeg5.1.9. Android: SDK35/NDK27.2/JDK17.0.20.1/Gradle8.11.1/AGP8.7.3.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/synthetic-pcm-explicit.json",
      "exit_code": 0,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64 host, FFmpeg7.1.5; same copied test binary; headless dummy SDL, synthetic files only.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/video-clock-ffmpeg7.json",
      "reason": "Same unchanged test also fails with host FFmpeg7.1.5; no assertion or deadline changed.",
      "exit_code": 101,
      "code_reference": "7bca805f402fa3075c21b3c8a0e0ae74caaa98c7"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests",
      "environment": "No native Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Native Windows execution unavailable; no cross-platform acceptance inferred."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "Android: real RTP, Home/lock >=5 min, foreground microphone permission/revoke, recreation, notification End, stale IPC, process kill and account switching",
      "environment": "No adb device, emulator or KVM",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_E_PROMOTION.md",
      "reason": "No physical Android execution environment; compiled AndroidTest and mocks are not device acceptance."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions PR #223 checks",
      "environment": "New HEAD not pushed when report was prepared; see PR Checks and PR body for post-push state.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/ci-before.json",
      "reason": "Previous E Actions jobs had steps=[] and an explicit Actions budget block. Local receipts do not establish hosted CI success."
    }
  ],
  "limitations": [
    "Full C+D+E Rust workspace is FAIL (3 targets); isolated and separate ACK results do not erase it.",
    "17 default ignored cases are not PASS; separately executed synthetic PCM cases, if any, have their own receipts. Remaining service/GPU/Qt/installation fixtures are unavailable.",
    "Android physical RTP/FGS/OEM/Doze and native Windows acceptance NOT RUN.",
    "NO-SOURCE/SKIPPED Gradle tasks are not executed tests. JVM XML contains 44 executed cases and zero skipped.",
    "Unsigned Gradle release verification APK contains current Rust dev JNI; no production release/signing/deployment.",
    "Global rustfmt FAIL is inherited; scoped comparison has zero new debt. Clippy keeps the existing default warning policy.",
    "All report/PR evidence is self-reported local-process evidence; hosted Actions authority is separate."
  ]
}
```
