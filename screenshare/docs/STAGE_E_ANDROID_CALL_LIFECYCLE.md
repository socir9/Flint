# Etap E — OC-06: rozmowa i mikrofon Android w tle

Status: implementacja w [draft PR #223](https://github.com/socir9/OrbitChat/pull/223), gotowa do przeglądu; akceptacja na urządzeniu **NOT RUN**.
Nie wykonano merge, wdrożenia, podpisania wydania ani publikacji.

## Zależności i przyczyna

Sprawdzone 2026-10-17: #218, #219 i #220 MERGED; #221 i #222 OPEN.
E bazuje na HEAD D `2de198093508a6bf04f02495a1c183966fdc47ed`, PR ma bazę
`fix/android-stage-d-media-lifecycle`. Nie dołączono C. Po scaleniu D należy
przenieść bazę E na aktualny `integration` i ponowić regresje.

`FOREGROUND_SERVICE_MICROPHONE` w manifeście nie utrzymywało zwykłej rozmowy:
`ScreenAudioService` działał tylko przy screen audio. Room i scope należały do
Activity; `onDestroy()` niszczył bridge, a wyjście z pętli Slint zamykało Hub.
`onPause()` zatrzymywało osobny test mikrofonu — nie było przyczyną zatrzymywania
mikrofonu RTC. Test ustawień nadal zatrzymuje się na `onPause()`.

## Właściciele i lifecycle

- `CallSession`, singleton wyłącznie w pamięci procesu, posiada jeden
  `RealtimeBridge`/Room; używa application context i słabej referencji do Activity.
- Activity podpina UI, consent i widoczność (`onStart/onStop`). `onPause` wyłącza
  podgląd i test ustawień. Odtworzenie Activity odłącza UI, zachowując Room.
  Celowe finish lub usunięcie zadania kończy rozmowę.
- Hub/Rust runtime są zachowywane w procesie. JNI kieruje RTC, prywatny magazyn
  sesji i pliki do właściciela procesu; inne funkcje UI pozostają przy Activity.
  Ponowne UI odczytuje rzeczywisty mute, connected i fazy źródeł, bez drugiego connect; brak pobranej listy kontaktów nie blokuje pokazania rozmowy.
- `CallForegroundService` jest jedynym mikrofonowym FGS; nie posiada drugiego
  Room. Zastępuje `ScreenAudioService`. Screen audio korzysta z tego samego
  identyfikatora rozmowy; zatrzymanie screen audio nie zatrzymuje FGS rozmowy.
  MediaProjection zachowuje osobną zgodę i usługę SDK.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Starting: świadoma autoryzowana rozmowa / widoczna Activity
    Starting --> Active: RECORD_AUDIO + Room + ACK startForeground
    Starting --> Stopping: odmowa / timeout / End
    Active --> BackgroundActive: Home / blokada / odłączenie UI
    BackgroundActive --> Active: powrót UI
    Active --> Stopping: End / logout / Room lost / service lost
    BackgroundActive --> Stopping: End / logout / task removed / service lost
    Stopping --> Idle: fence + zwolnienie mediów + stop FGS
```

Mute, FGS, transport, widoczność oraz camera/screen/screen audio są niezależne.
`rtcState.callLifecycle` udostępnia stan właściciela, bez credentiali. Gain D
pozostaje na outgoing PCM; mute zeruje mikrofon, nie playback. Reconnect od razu
zeruje PCM, wyłącza ADM i wymaga nowego kliknięcia Unmute. Osobna generacja
prywatności uniemożliwia odtworzenie unmute przez timer lub opóźniony snapshot.

Przed zgodą/ACK ADM pozostaje wyłączony. ACK jest ograniczony do 5 sekund i do
identyfikatora rozmowy. Start/ACK w tle jest odrzucany; już aktywny FGS pozwala
kontynuować wcześniej świadomie włączony mikrofon. Porażka startu zamyka media.
Terminalny stan zamkniętego id przerywa również Rust connect oczekujący na wynik.

## Powiadomienie i prywatność

Powiadomienie jest ongoing/private, pokazuje mikrofon, powrót i End. PendingIntent
jest immutable; URI zawiera UUID natywnego połączenia. End sprawdza identyfikator
w właścicielu Java/Kotlin oraz ponownie w Hub pod account epoch/session fence.
Stary End nie zamyka nowej rozmowy. Update/Stop usługi wykonują sprawdzenie tokenu i operację na Main, również gdy wywołanie pochodzi z workera JNI. Wywołanie zwrotne JNI jest odroczone przez
Handler, aby nie wracać do mutexów Rust podczas `rtc.cancel()`.

Zakończenie zeruje mikrofon i bramkę ADM, unieważnia callbacki, zwalnia tracki,
Room/engine i usuwa FGS/powiadomienie. Nie zapisujemy Room/tokenów ani zgody na
przechwytywanie do odtworzenia procesu. `START_NOT_STICKY`, brak restartów,
receivera boot, Telecom/phoneCall i wakelocków. Zapisana sesja logowania nie daje
nowemu procesowi lokalnego zamiaru przyłączenia do rozmowy. Cofnięcie uprawnienia
obsługuje system, obserwacja AppOps oraz kontrola przy powrocie i przed capture.

Consent MediaProjection zachowuje immutable id/generację i procesowy numer
requestCode także przy recreation, żeby stary wynik nie dostał nowego właściciela.

## Android 9–16

Źródła oficjalne sprawdzone 2026-10-17:
[typy FGS](https://developer.android.com/develop/background-work/services/fgs/service-types),
[start w tle](https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start),
[uprawnienie powiadomień](https://developer.android.com/develop/ui/views/notifications/notification-permission).

| System | Zastosowana zasada | Weryfikacja runtime |
| --- | --- | --- |
| 9 / API 28 | minSdk bez zmian; dwuelementowe startForeground | NOT RUN |
| 10–11 | manifest i startForeground z typem microphone | NOT RUN |
| 12 | start wyłącznie z widocznego UI; wyjątki startu są obsługiwane | NOT RUN |
| 13 | POST_NOTIFICATIONS nie blokuje FGS; prośba w widocznym UI | NOT RUN |
| 14–15 | RECORD_AUDIO + FOREGROUND_SERVICE_MICROPHONE; kontrola widoczności i ACK | NOT RUN |
| 16 | ten sam model; target nadal 35, bez deklaracji certyfikacji API 36 | NOT RUN |

Samo przyznane RECORD_AUDIO nie uprawnia do nowego startu FGS w tle na Androidzie
14+. Wyjątki `SecurityException` i `ForegroundServiceStartNotAllowedException`
przechodzą przez wspólną obsługę błędów, bez odwołania do nowszej klasy na API 28.
Przy odmowie powiadomień Android 13+ może ukryć wpis w szufladzie; wpis systemowego
menedżera aktywnych aplikacji pozostaje. Aplikacja nie obchodzi tej decyzji.

## RED/GREEN i regresje

RED na D: `deniedForegroundServiceMustPreventMicrophonePublication` rzeczywiście
zakończył proces testowy kodem 1 — publikacja następowała mimo odmowy FGS.
To reprodukcja brakującej bramki, a nie dowód transmisji przy zablokowanym ekranie.
Po zmianie test używa capability `RtcHost.requireForeground`; nadal sprawdza
rzeczywistą ścieżkę sterowania publikacją w produkcyjnym bridge.

Wyniki końcowe i dokładne komendy: [evidence.json](stage-e-evidence/evidence.json).
Receipty pochodzą z lokalnych procesów; nie są dowodem GitHub Actions.

| Kontrola | Wynik |
| --- | --- |
| Kotlin/Java + regresje D | **PASS: 36 testów** (20 bridge, 7 lifecycle, 1 Java, 3 fence, 5 gain) |
| ARM64 Rust check, Clippy, link | **PASS**; 10 ostrzeżeń Clippy takich jak w D |
| Gradle końcowy | **PASS**: JVM, assembleRelease i assembleReleaseAndroidTest; lintVital również PASS |
| APK manifest/JNI/ELF | **PASS**: jedna nieeksportowana usługa microphone, nowe eksporty JNI, ARM64, segmenty 16 KB |
| Rust library | **PASS: 82**, 5 ignored; część polecenia rust-regressions, którego łączny wynik to FAIL |
| Rust adapter + logowanie + call feedback | **PASS: 11** (8 + 2 + 1); po zmianie resume dodatkowo 20 testów chat PASS |
| Rust bin — równolegle | **FAIL: 101 PASS / 1 FAIL** — test zegara wideo; ponowny test izolowany PASS |
| Rust bin — serial | **FAIL: 101 PASS / 1 FAIL** — snapshot ACK z B |
| Snapshot ACK — izolacja E i baza D | **FAIL** w obu: `controlled fixture did not reach its checkpoint: Elapsed(())` |
| Hosted GitHub Actions | **BLOCKED**: budżet; 4 joby nie wystartowały, status GitHub failure |
| Windows / fizyczny Android / runtime CPU i RSS | **NOT RUN** |

GitHub [ScreenShare](https://github.com/socir9/OrbitChat/actions/runs/39029717672), [Integration](https://github.com/socir9/OrbitChat/actions/runs/39029717671) i [Evidence](https://github.com/socir9/OrbitChat/actions/runs/39029717669) zgłosił: `The job was not started because an Actions budget is preventing further use.` Nie zmieniano CI.

Nie naprawiano synchronizacji B w tym PR. Porażka snapshot ACK występuje także
na czystym archiwum HEAD D, bez zmian E; nie ogłaszamy całej regresji jako GREEN.
Build APK jest niepodpisaną weryfikacją wariantu Gradle release z JNI w profilu
dev; produkcyjny skrypt release i jego optymalizacje pozostają bez zmian.
Czasy, hashe APK i pomiary syntetycznych 100 cykli są w `stage-e-evidence/`.


W trakcie pracy wykryto i poprawiono błędy kompilacji: niedostępny listener
PackageManager zastąpiono AppOps, przywrócono import Activity, test ServiceInfo
używa publicznego gettera. Dwa testy D dostosowano do jawnego terminalnego stanu
zamkniętej rozmowy (nadal wymagają braku mikrofonu i połączenia).

## Pokrycie wymaganych scenariuszy

PASS poniżej oznacza test modelu/adaptera z fake SDK, nie akceptację urządzeniową.
Wszystkie fizyczne scenariusze pozostają NOT RUN: `adb devices -l` nie wykazał
urządzenia; brak emulatora i `/dev/kvm`.

| # | Scenariusz | Dostępna kontrola automatyczna |
| --- | --- | --- |
| 1 | Start przy widocznej Activity | model Starting→ACK→Active, bramka publikacji |
| 2–4 | Home, blokada, powrót | model zachowuje mikrofon/FGS; brak pomiaru RTP |
| 5–7 | Mute, unmute, gain | bridge i rzeczywisty callback PCM, regresje D |
| 8–9 | Screen audio + mic / screen w tle | mixer/source fencing D; OS capture NOT RUN |
| 10–11 | End powiadomienia / logout | tokeny Kotlin/Java + id Rust; pełny IPC NOT RUN |
| 12 | Start→Background→End | odrzucony późny ACK; terminalny stan dla connect |
| 13–15 | Odmowa, revoke, błąd FGS | permission D, odmowa bramki E; system revoke NOT RUN |
| 16–17 | Późny callback / reconnect | bridge zeruje outgoing PCM; Rust blokuje replay |
| 18 | Recreation | model + zachowany owner; instrumentacja skompilowana, NOT RUN |
| 19 | Process kill | świeży model Idle; brak lokalnej zgody w nowym Hub; OS NOT RUN |
| 20 | Wielokrotne rozmowy | 100 cykli modelu; 100 cykli publikacji screen D |

## Pomiary i akceptacja fizyczna

Czasy lokalnych poleceń są w receiptach. Log `FlintCall foreground_ack_ms` mierzy
na urządzeniu żądanie→potwierdzenie FGS. Limit oczekiwania wynosi 5000 ms — to
konfiguracja, nie zmierzona latencja. Liczba usług, tracków, CPU/RSS, latency UI
oraz zasoby po End na rzeczywistym Androidzie: **NOT RUN**. Architektura dopuszcza
jeden mikrofonowy FGS/Room i jeden outgoing input mix, ale te liczby trzeba
potwierdzić na urządzeniu. Nie utożsamiamy CPU kompilatora z CPU background call.

Na testowych kontach i dwóch klientach:

1. API 28/29, 31, 33, 34, 35 i 36: dać/odmówić RECORD_AUDIO i osobno notifications;
   rozpocząć zaakceptowaną rozmowę na widocznym ekranie. Zebrać ACK i wpis usługi.
2. Potwierdzić nonzero RTP/audio u drugiego klienta; Home i blokada na ≥5 minut.
   Sprawdzić mute przed Home, gain 0/25/100 i świadome unmute po powrocie.
3. Włączyć/wyłączyć camera, screen i screen audio w obu kolejnościach. Sprawdzić
   brak podwójnego audio, zachowanie playback przy mute i dalsze działanie screen.
4. Odciąć/przywrócić sieć przy wygaszonym ekranie: po reconnect mikrofon pozostaje
   muted aż do kliknięcia. Odtworzyć Activity; UI odczytuje stan bez drugiego Room.
5. End z powiadomienia, logout, revoke, szybki Start→Home→End i swipe zadania:
   zero capture/Room/FGS po sprzątaniu. Stary PendingIntent po nowym call/account
   nie może kontrolować nowego połączenia. Powtórzyć co najmniej 20 rozmów.
6. Zabić proces i otworzyć ponownie: zero automatycznej rozmowy/capture. Test
   mikrofonu ustawień zatrzymuje się po Home. Zmierzyć RSS/CPU, aktywne tracki,
   żądanie→ACK, powrót UI i zasoby po End (`dumpsys activity services`, `meminfo`,
   `cpuinfo`, statystyki RTP), bez publikowania credentiali i prywatnego audio.

## Pozostałe ryzyka i etapy

Istniejąca porażka testu B wymaga osobnego triage. Istniejąca porażka testu B wymaga osobnego triage. Brak pomiaru RTP przy blokadzie oraz zachowania OEM/Doze; FGS nie gwarantuje
nieograniczonego czasu pracy. Użytkownik lub system może zakończyć proces. Start
przed ACK wymaga widoczności — wyjście w trakcie zestawiania może bezpiecznie
przerwać start. Ta implementacja wymaga RECORD_AUDIO również do rozmowy
rozpoczynanej jako muted, aby zawczasu legalnie aktywować mikrofonowy FGS.

D: #222 OPEN, baza E. E: zaimplementowane, przegląd i testy urządzeniowe oczekują.
F: poza zakresem; nie realizowano ani nie weryfikowano w tej pracy.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.MediaIsolationTest.deniedForegroundServiceMustPreventMicrophonePublication\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#background-microphone-red",
      "reason": "Expected RED on unchanged D: microphone publication succeeds despite FGS denial; exit 1."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:assembleRelease\", \":app:assembleReleaseAndroidTest\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#android-release-verification"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#arm64-check-2"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#android-clippy-final",
      "reason": "Exit 0; same ten existing warnings as Stage D. No warnings-as-errors override."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--lib\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#android-native-final"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python3\", \"work/stage-e/check-apk.py\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#apk-integration-final"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--test\", \"remember_me\", \"--test\", \"call-feedback\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#rust-integration"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"chat::tests::\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#rust-chat-final"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#desktop-clippy-final"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--test\", \"android_microphone_state\", \"--test\", \"remember_me\", \"--test\", \"call-feedback\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#rust-regressions",
      "reason": "Library 82 PASS/5 ignored; binary 101 PASS/1 FAIL (video clock timing). Isolated video retry passes; FAIL retained."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#rust-binary-serial",
      "reason": "101 PASS/1 FAIL: Stage B snapshot ACK checkpoint; same failure confirmed on unchanged Stage D."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"work/stage-e/baseline/screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--\", \"--exact\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#baseline-d-snapshot",
      "reason": "Unchanged HEAD D also fails the snapshot ACK checkpoint; outside OC-06 scope."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"/workspace/.orbitchat-integration/cargo-target/debug/deps/screenshare-e8c9fd59ed84f843\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Android SDK 35 / NDK 27 / JDK 17 for Android commands; headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/evidence.json#rust-failed-checks-retry",
      "reason": "Video timing test PASS; snapshot checkpoint still FAIL. No claim of a fully green shared suite."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "Physical Android: active voice -> Home -> lock >=5 min -> reconnect -> recreation -> notification End -> logout/revoke/process restart",
      "environment": "No adb devices, installed emulator or /dev/kvm",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_E_ANDROID_CALL_LIFECYCLE.md",
      "reason": "No Android device/runtime; mocks and compilation do not establish RTP/background audio acceptance."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --lib --bin screenshare",
      "environment": "No Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No local Windows runner; hosted Windows job also did not start because Actions budget blocked it."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions PR checks",
      "environment": "GitHub Actions, PR #223",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-e-evidence/ci-status.json",
      "reason": "BLOCKED by Actions budget; all four jobs did not start. GitHub conclusion failure is not a failing executed test. See captured annotation and job URLs."
    }
  ],
  "limitations": [
    "Physical Android 9–16, real RTP/locked screen, OEM/Doze, system permissions, notification IPC and device CPU/RSS/latency NOT RUN.",
    "Two broad Rust binary attempts have FAIL outcomes; the persistent snapshot ACK failure also occurs on unchanged Stage D.",
    "Unsigned verification APK contains dev-profile Rust JNI with 16 KB segment alignment; no release/signing/deployment.",
    "Changed Rust hunks formatted; existing full-file formatting differences are preserved. CI has not established PASS.",
    "Hosted CI BLOCKED by Actions budget: no execution, no CI PASS claimed."
  ]
}
```
