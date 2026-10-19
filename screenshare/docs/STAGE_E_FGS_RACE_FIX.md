# OrbitChat / Flint — Stage E: atomowy ACK FGS i cleanup

Walidacja: 18–19 października 2026 (Europe/Warsaw); receipts mają znaczniki UTC. Przerwa środowiska pozostaje częścią okna zadania w timings, a czas niezmierzony nie jest oznaczany jako idle.

**NOT READY FOR MERGE. NOT READY FOR RELEASE.** Naprawa P2 ma potwierdzone RED/GREEN i nadaje się do ponownego niezależnego review. Nie stwierdzono w reprodukcji transmisji mikrofonu ani niejawnego unmute. Lokalny GREEN nie zastępuje zatwierdzeń i wymaganych checks repozytorium.

## Zamrożone źródła

Stary E: `1f2032e0b40885926a47bb54a49782fa6ecc7fe7`. Commit implementacji: `909c49e3923be3804b0028369c48b6c4c63d87d7`. Nowy commit kodu i wzmocnionych testów: `d008a1a5945174ff3f68ece0493dc3e4655c51bd`. Baza integration: `30941683d3c74e82e240b1f23ed0c6c35d552f39`. Końcowy commit publikacji dołącza dokumentację/evidence; nie zmienia testowanego kodu. Oryginalne E i integration są zachowane w ancestry; brak rebase/force push. #225, C, D i #226 pozostają przodkami. Nie zmieniono kontraktów backendu ani ACK realtime.

Historyczny [STAGE_E_FINAL_REVIEW](https://github.com/socir9/OrbitChat/blob/0a984d2989a7fd14803774c94d3687d6c941b896/screenshare/docs/STAGE_E_FINAL_REVIEW.md) i jego reprodukcja pozostają niezmienione na oryginalnym commicie dokumentacyjnym. Niniejszy raport nie zastępuje historycznych FAIL.

## Przyczyna i projekt synchronizacji

Na starym E `CallLifecycle.acknowledge(old)` oraz przypisanie `service`/zakończenie `ready` były oddzielnymi transakcjami. JNI `RealtimeBridge.request(rtcConnect)` może synchronicznie wywołać `callStarting(new)` z workera, podczas gdy Main obsługuje `serviceReady(old)`. Indywidualne monitory lifecycle nie chroniły referencji usługi i deferred. Stary ACK mógł przypiąć starą usługę po zmianie tokenu; cleanup próbował wtedy wyłącznie `finish(new)` na usłudze `old`.

Wybrano krótki monitor `CallSession.ownership`, zachowujący synchroniczną semantykę JNI. Kolejka na Main zmieniałaby moment zakończenia `callStarting` względem dalszej części `rtcConnect`. Pod monitorem są wspólnie serializowane: start/zastąpienie, rezerwacja pending ACK, przyjęcie ACK i binding usługi, zamknięcie, failure/destroy, decyzja timeout/cancellation, widoczność oraz zmiany lifecycle mikrofonu/transportu. Snapshot stanu również sprawdza token w tej samej transakcji.

Każdy `Owner` posiada niezmienny token, własny `Pending` z deferred i czasem żądania oraz własną referencję FGS. Rust generuje świeży UUID w `android/src/rtc.rs::connect_with_microphone`; token jest identyfikatorem generacji także dla Service i immutable PendingIntent. Reconnect zachowuje owner. Zawieszone operacje i odroczone callbacks AppOps/sessionClear dodatkowo porównują tożsamość przechwyconego Owner. Callbacki Service porównują ten sam token, a `serviceDestroyed` również instancję usługi. Tokeny połączeń nie są ponownie wykorzystywane.

`detachOwnerLocked` atomowo unieważnia owner/lifecycle i przejmuje zasoby do jednokrotnego snapshotu cleanup. Efekty wykonują się poza monitorem (End/failure/destroy zamykają media przed zatrzymaniem FGS, z cleanup w finally): anulowanie/zakończenie przechwyconego deferred, `finish(snapshot.owner.id)`, odroczone `nativeEndCall` oraz `bridge.closeIfOwned`. ACK również kończy wyłącznie przechwycony deferred poza monitorem. Opóźnione powodzenie, wyjątek startu lub timeout nie pobierają już globalnego oczekiwania nowej rozmowy.

Gdy ACK wygra, zastąpienie/zamknięcie przejmuje dokładnie zaakceptowaną usługę i token old. Gdy zamknięcie wygra, ACK old jest odrzucony; istniejąca ścieżka `CallForegroundService.onStartCommand` wykonuje `finish(old)`. Androidowy check tokenu i zatrzymanie pozostają razem na Main; opóźnione `finish(old)` nie zatrzymuje usługi przejętej przez new. Wielokrotne End/cleanup nie przejmują zasobów ponownie.

## Kolejność blokad i reentrancy

Dozwolony porządek: `RealtimeBridge monitor → CallSession.ownership → CallLifecycle monitor`. Lifecycle jest liściem i nie wywołuje Session/Bridge. Nie ma ścieżki ownership → Bridge przy trzymanym ownership.

- `startForegroundService`, kontrola uprawnień i notification update/finish są poza ownership.
- `withTimeout(5000)`/`await` są poza ownership.
- `CompletableDeferred.complete/cancel` są poza ownership, ponieważ mogą natychmiast uruchomić continuation wracające do Bridge.
- Zwrotny `nativeEndCall` z cleanup jest zawsze odroczony przez Handler; Session nie wraca synchronicznie do Rust podczas `rtc.cancel`/session mutex. Synchroniczne wejścia JNI do Session zachowują dotychczasową semantykę.
- Operacje SDK/Room i `bridge.closeIfOwned` pozostają poza monitorem Session. Do istniejącego kodu SDK cleanup nie dołączono nowej blokady ownership.
- W production monitor zawiera jedynie krótkie operacje w pamięci; nie oczekuje na worker, Android IPC ani coroutine. Bariery i długie oczekiwania istnieją wyłącznie w testach.

## RED → GREEN i regresje

Oryginalny `CallSessionReviewProbe.acceptedOldAckCanBindServiceAfterCallReplacement` wykonano bez zmiany E na starym SHA. **1 PASS, exit 0 oznacza pozytywne potwierdzenie błędu (RED produktu)**: owner=new, foreground=false, stara usługa przypięta, `finish(old)=0`, `finish(new)=1` na starej usłudze. Zachowano źródło próby, stdout i XML. Probe używa reentrant Mockito spy; nie jest przedstawiany jako test dwóch wątków.

Dodano **14 trwałych testów** do istniejącego `CallSessionTest.kt`, zachowując wszystkie wcześniejsze testy i asercje. Cztery testy dwóch wątków plus stress wymuszają konkurencję przez CountDownLatch i oczekiwanie na rzeczywiste zablokowanie konkurencyjnego wątku na monitorze ownership (sprawdzony identityHashCode blokady przez ThreadMXBean, a nie tylko Thread.State.BLOCKED); bez losowych sleep. Przeploty obejmują ACK-before-replacement, ACK-before-close, replacement-before-ACK i close-before-ACK. Dodatkowe regresje sprawdzają stare błędy/destroy/End, pending nowej rozmowy przy anulowanym timeout, utratę widoczności, wielokrotne End, wspólny ACK dwóch waiterów, brak blokady podczas IPC i deferred continuation rzeczywiste metody Java finish z mockowanym IPC oraz zamknięcie Room przed zatrzymaniem FGS w ścieżce End.

Istniejące testy nadal obejmują dokładnie 4999/5000 ms, odmowę startu systemowego i permission, recreation bez drugiego Room, reconnect/explicit unmute i privacy fencing. Token starego PendingIntent po zmianie konta weryfikuje zachowany test Java oraz nowe testy Session; nie jest to test rzeczywistego dispatch Android PendingIntent.

| Kolejność, jeden przebieg | finish old na starej usłudze | finish new na nowej usłudze | Atrapy usług | Pending na końcu | Lifecycle |
|---|---:|---:|---:|---:|---|
| ACK → replacement | 1 | 1 | 2 | 0 | Idle |
| ACK → close | 1 | 0 | 2 | 0 | Idle |
| replacement → ACK | 1 (odrzucony ACK) | 1 | 2 | 0 | Idle |
| close → ACK | 1 (odrzucony ACK) | 0 | 2 | 0 | Idle |

Stress: **1000 przeplotów, po 250 każdej kolejności**. `finish(old)=1000`, `finish(new)=500`, 1500 żądań startu IPC, 2000 atrap usług (500 nowych atrap bez admission), 1500 owner-bound deferred utworzonych i zakończonych/anulowanych, 0 pending na końcu; lifecycle Idle, foreground=false, muted=true. Żadna stara usługa nie otrzymuje `finish(new)`, żadna nowa `finish(old)`. Rzeczywiste liczby utworzonych usług OS pozostają NOT RUN.

## Środowisko i powiązanie wyników z kodem

Linux x86_64, kontener Debian, Rust 1.98.0, Clang 21.1.8 i FFmpeg 7.1.5. Microsoft JDK 17.0.17+10, Gradle 8.11.1, AGP 8.7.3, Kotlin 2.2.10, SDK35/build-tools35 (oraz wymagane przez AGP build-tools34), NDK 27.2.12479018/clang18. Narzędzia są zadaniowe, pod `work/stage-e-p2`, a Cargo korzysta z istniejącego persistent cache. Testy mają profil dev/test, bez release/LTO i bez host capture/GUI. W kontenerze testowym dodano zwykłe konto UID/GID1000 z zadaniowym katalogiem domowym; nie zmieniono mechanizmu uwierzytelniania updatera.

Wersje i source.properties zachowano w `toolchains.json`. Archiwa pobrano z oficjalnych URL i sprawdzono SHA256 względem utrwalonego manifestu wcześniejszego review; nie deklarujemy nowej weryfikacji sumy wydawcy dla JDK. Gradle/JDK używają zaufanego CA sesji i aktualnego proxy, bez wyłączania TLS. Osobny runtime Docker dodaje konto i curl potrzebny przez build script Skia, bez zmian produktu. Wszystkie procesy budowy/testów korzystają z headless-checks.py; task-report.py generuje zestawienie czasów z receipts. Wspólny lock cache obejmuje także polecenia run/clippy przez flock.

Zmiany P2 dotyczą Kotlin oraz testów JVM, z komentarzem o blokadach w CallLifecycle. Źródła Rust, UI, Cargo manifesty/locki i backend pozostały bajtowo niezmienione względem starego E. Dlatego rozpoczęty wcześniej workspace obejmuje dokładnie te same wejścia Rust co nowy commit; poprawiony pełny przebieg odnosi się do bieżącego kodu. Manifest SHA256 wiąże źródła, końcowe XML odnoszą się do 58 testów. Deskryptory i audyt APK sprawdzają końcowo skompilowane klasy oraz świeżo linkowane JNI, a nie dawny APK.

## Końcowe wyniki pełnej dostępnej regresji

| Kontrola | Wynik | Exit |
|---|---|---:|
| Rust workspace synthetic-media-tests: 364 PASS / 0 FAIL / 17 ignored | PASS | 0 |
| Dwa dodatkowe syntetyczne PCM: 2 PASS | PASS | 0 |
| JVM: 58 PASS + assembleReleaseAndroidTest + lintVitalRelease | PASS | 0 |
| Slint preview: 16 PASS | PASS | 0 |
| 20 renderów stron + login/registration/touch; 4 rozmiary | PASS | 0 |
| Clippy Linux workspace; domyślna polityka ostrzeżeń | PASS | 0 |
| Android ARM64 cargo check | PASS | 0 |
| Clippy Android ARM64; domyślna polityka ostrzeżeń | PASS | 0 |
| Świeży link ARM64 JNI; dev debug=0, max-page-size=16384 | PASS | 0 |
| Gradle assembleRelease z bieżącym JNI | PASS | 0 |
| 12 deskryptorów skompilowanych metod Java/Kotlin | PASS | 0 |
| APK: exact stripped JNI, 6 exports + 2 entrypoints, ABI/ELF/ZIP 16 KiB | PASS | 0 |
| Scoped rustfmt: 0 nowych hunks długu względem rodziców E | PASS | 0 |
| git diff --check integration...kod E | PASS | 0 |

Szczegóły komend, wszystkie powtórzenia i rzeczywiste exit codes są w Test Evidence oraz receipts. Pierwszego Rust FAIL nie sumowano do GREEN. Dwa ignored syntetyczne PCM uruchomiono osobno; pozostałe 15 ignored pozostaje niewykonanych.

Bieżący JNI SHA256: `c492c3295641a3c2550bd0349080370ae41d5ecbf7d07822ca521f853518f3fe`. APK SHA256: `feadf9e05210cf7222b46dba50fd4fa1f3e0de9217d6581b06f607762362df47`. Niezależnie stripowane JNI: `0d41f9e667c1ff2bff4749db57619c8f4570c4650407f7d4b3f0cfdf088d7070`. ABI arm64-v8a, dev.flint, minSdk28/targetSdk35; wszystkie 4 biblioteki ELF mają LOAD >=16 KiB, domknięte DT_NEEDED i zgodny ZIP alignment. `zipalign -c -P 16 -v 4` exit 0. Aktualność potwierdzają nowy receipt linkowania, mtime po starcie zadania, manifest źródeł i bajtowa zgodność biblioteki w APK z niezależnie stripowanym świeżym buildem.

## Zachowane niepowodzenia

- Pierwsza kompilacja nowego CallSession: **FAIL, exit 1**, brak smart-cast nullable Owner poza lambdą synchronized. Dodano lokalny non-null current przed transakcją. Żaden test produktu nie ruszył w tej próbie.
- Pierwsza kompilacja wzmocnionej asercji blokady: **FAIL, exit 1**, Androidowy bootclasspath nie udostępnia java.management. Test JVM ładuje publiczne interfejsy ThreadMXBean refleksyjnie; nadal porównuje identityHashCode rzeczywistego monitora. Nie dodano zależności java.management do aplikacji ani nie usunięto asercji.
- Pierwszy pełny Rust: **363 PASS / 1 FAIL / 17 ignored, exit 101**. Test `authenticated_account_group_rejects_caller_supplied_privileges` nie mógł odczytać konta UID1000 przez `/usr/bin/getent passwd 1000` (exit 2) w początkowym kontenerze. Dodano odpowiadające UID/GID konto z poprawnym katalogiem w kontenerze zadaniowym. Nie zmieniono testu ani zabezpieczeń updatera. Izolowana oryginalna asercja po korekcie: **1 PASS, exit 0**.
- Pierwszy izolowany runner updatera: **FAIL, exit 127**, błędna ścieżka pliku harness. Poprawiono ją na rzeczywistą ścieżkę z logu Cargo. Zachowano receipt i błąd runnera oddzielnie od wyników produktu.
- Oryginalny probe ma exit 0 jako pozytywna reprodukcja błędu; nie jest wliczony do PASS produktu. Dawny final review, trzy historyczne FAIL E i historyczny global rustfmt FAIL pozostają dostępne na oryginalnych commitach. Scoped rustfmt nie oznacza globalnego formatowania całego repozytorium.

- Pierwsze Android ARM64 cargo check, Clippy i link: **FAIL, exit 101** w przygotowaniu `skia-bindings`; obraz nie zawierał curl (OS error 2). Dodano curl w zadaniowym obrazie, używając CA sesji oraz skonfigurowanego proxy Docker. Oryginalne receipts zachowano; powtórzenia mają nazwy v2.

- Pierwsze składanie raportu przerwano błędem KeyError: payload audytu APK i receipt wrappera miały tę samą nazwę pliku, więc wrapper zastąpił payload metadanymi procesu. Rozdzielono `current-apk-details.json` i receipt; ponowny niezmieniony audyt ma osobny receipt `current-apk-audit-final`. Pierwszy audyt również zakończył się exit 0; jego stdout i błąd generowania raportu pozostają zachowane.

## Ograniczenia urządzeniowe i gotowość

`adb devices -l` zakończyło się exit 0 z pustą listą. **NOT RUN:** prawdziwy Android FGS admission/ACK/loss, while-in-use restrictions i permission revoke na urządzeniu, mikrofon/RTP, MediaProjection/screen audio, Home/blokada >=5 min, OEM/Doze, rzeczywiste recreation, process kill/force-stop, account switch/logout w fizycznej rozmowie. Budowa AndroidTest APK nie oznacza uruchomienia instrumentation. Windows native: **NOT RUN**, brak Windows runnera. Ignored nie są PASS.

APK jest unsigned i zawiera Rust dev/debug=0 przeznaczony do walidacji JNI, nie paczkę zatwierdzoną do dystrybucji. Nie rozpoczęto F, nie zaktualizowano #224, nie scalono #223, nie wykonano deploymentu ani release.

P2 ma regresję i usuniętą przyczynę; brak nowego potwierdzonego P0/P1. Przejrzano rzeczywiste drogi Bridge/JNI, token/generację FGS, epoch konta w Rust oraz zachowane explicit unmute, microphonePrivacyEpoch i natychmiastowe wyciszenie reconnect. Ścieżki prywatności Rust/RealtimeBridge oraz C/D/#225/#226 nie zostały zmienione.

**NOT READY FOR MERGE:** potrzebna jest ponowna niezależna ocena nowego HEAD i rozstrzygnięcie polityki/checks/review repozytorium. Przed zadaniem GitHub zgłaszał UNSTABLE: 7 checks FAILURE, 1 SKIPPED, 1 SUCCESS; lista formalnych reviews była pusta. API ochrony integration i rulesets zwraca HTTP403, więc nie potwierdzono pełnej polityki wymaganych zatwierdzeń/checks. Lokalnego GREEN ani gotowości metadanych PR nie przedstawiamy jako zgody na merge. Nie uruchamiano dispatch/rerun GitHub Actions; commity publikacji mają [skip ci].

**NOT READY FOR RELEASE:** niezależnie od merge potrzebne są testy rzeczywistego Androida, akceptacja docelowych platform i podpisanej paczki produkcyjnej. Testy headless nie dowodzą zachowania RTP, OS ani OEM.

## Dowody i odtwarzalność

[Wyniki maszynowe](evidence/stage-e-fgs-race-fix/results.json), [Test Evidence](evidence/stage-e-fgs-race-fix/TEST_EVIDENCE.json), [logi, XML, receipts i runnery](evidence/stage-e-fgs-race-fix/evidence.zip), [czasy z receipts](evidence/stage-e-fgs-race-fix/timings.md). Archiwum zawiera oryginalny probe RED, runner init.gradle/sourceSet, końcowe XML 58 JVM, źródłowy SHA256 manifest, polecenia narzędziowe i audyty. Odtwarzaj probe na starym E, trwałe regresje na nowym kodzie; dostosuj zadaniowe ścieżki/tools i UID/GID kontenera do własnego środowiska. Nie przenoś wyników na inny kod bez weryfikacji.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/android-arm64-check-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/android-arm64-check.json",
      "reason": "Exit 101: build script skia-bindings nie znalazł curl w początkowym obrazie. Dodano zależność narzędziową i zachowano pierwotny FAIL; powtórzenie ma osobny receipt v2."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/android-devices-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/android-devices.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/clippy-android-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/clippy-android.json",
      "reason": "Exit 101: build script skia-bindings nie znalazł curl w początkowym obrazie. Dodano zależność narzędziową i zachowano pierwotny FAIL; powtórzenie ma osobny receipt v2."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/compiled-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/compiled-jni-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"--network=none\", \"--pull=false\", \"-t\", \"orbitchat-stage-e-p2:local\", \"/workspace/work/stage-e-p2/runtime\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/container-account-setup.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"--secret\", \"id=proxy_ca,src=/usr/local/share/ca-certificates/environment-proxy-ca.crt\", \"--pull=false\", \"-t\", \"orbitchat-stage-e-p2:local\", \"/workspace/work/stage-e-p2/runtime\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/container-curl-setup.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-apk.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/current-apk-audit-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/check-apk.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/final-gradle-jvm-instrumentation-lint.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/final-gradle-media-order.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/final-gradle-strengthened-tests-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/final-gradle-strengthened-tests.json",
      "reason": "Exit 1: Android bootclasspath bez java.management; poprawiono wyłącznie sposób dostępu do JVM-only ThreadMXBean."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/gradle-assemble-current-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/green-jvm-focused-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/green-jvm-focused.json",
      "reason": "Exit 1: błąd nullability Owner; żadnych wykonanych testów."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"rustup\", \"target\", \"add\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/install-arm64.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--timings\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/jni-arm64-link-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--timings\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/jni-arm64-link.json",
      "reason": "Exit 101: build script skia-bindings nie znalazł curl w początkowym obrazie. Dodano zależność narzędziową i zachowano pierwotny FAIL; powtórzenie ma osobny receipt v2."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-p2/probes.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionReviewProbe.acceptedOldAckCanBindServiceAfterCallReplacement\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/red-original-probe.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/rust-workspace-account-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/rust-workspace.json",
      "reason": "Exit 101: 363 PASS / 1 FAIL / 17 ignored. Brak konta UID1000 w początkowym kontenerze; getent zwrócił exit 2. Test updatera zachowany bez zmian; pełne powtórzenie ma osobny receipt."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-format.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/scoped-rustfmt.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/setup.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/setup-tools.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39...HEAD\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/source-diff-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39...HEAD\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/source-diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--timings\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_update-40e24e23e8366c58\", \"--exact\", \"process::tests::authenticated_account_group_rejects_caller_supplied_privileges\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/updater-account-probe-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_update-21cdf6961ac06a4d\", \"--exact\", \"process::tests::authenticated_account_group_rejects_caller_supplied_privileges\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/SDK35/NDK27.2/Gradle8.11.1; headless/synthetic; no Android device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-fgs-race-fix/evidence.zip :: evidence/updater-account-probe.json",
      "reason": "Exit 127: błędna ścieżka harness w runnerze; zero wykonanych testów. Poprawiono na ścieżkę z logu Cargo."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests --no-fail-fast -- --test-threads=1",
      "environment": "Brak natywnego Windows runnera",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Testów Windows nie wykonywano w tym środowisku."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Android: rzeczywisty FGS/RTP/mikrofon/MediaProjection; Home/blokada >=5 min; OEM/Doze; recreation i process kill; account switch w rozmowie",
      "environment": "Brak urządzenia/emulatora Android; adb devices -l: pusta lista",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_E_FGS_RACE_FIX.md",
      "reason": "JVM, render Slint, link JNI i budowa APK nie zastępują Android runtime."
    }
  ],
  "limitations": [
    "Wszystkie wpisy SELF-REPORTED; receipts są local-process, nie GitHub CI.",
    "RED probe ma exit 0 jako pozytywna reprodukcja złego stanu; nie PASS produktu.",
    "Zachowano wszystkie FAIL przygotowania oraz pierwszy Rust FAIL; powtórzenia nie usuwają historii.",
    "FGS są atrapami w JVM; 2000 atrap i 1500 żądań IPC nie oznacza usług utworzonych przez Android OS.",
    "17 ignored w workspace; dwa syntetyczne PCM uruchomione osobno, pozostałe 15 niewykonanych.",
    "Brak Windows i fizycznego Androida; unsigned APK z Rust dev/debug=0 służy walidacji.",
    "Brak potwierdzonego formalnego review i polityki/checks wymaganych do merge; Actions nie zlecano."
  ]
}
```
