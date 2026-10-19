# OrbitChat / Flint — Stage E: replacement media-before-FGS

Data: 2026-10-19 UTC. Nowe lokalne wykonania, wyłącznie headless i media syntetyczne.

| Decyzja | Wynik |
|---|---|
| **TECHNICAL FIX** | **PASS** |
| **READY FOR INDEPENDENT REVIEW** | **YES** |
| **READY FOR MERGE** | **NO** |
| **READY FOR RELEASE** | **NO** |

Oba przypadki replacement mają RED → GREEN, a anulowany grant ma odrębne RED → GREEN i chronioną granicę admission. Pełna dostępna lokalna regresja jest GREEN. To gotowość do nowego niezależnego review dokładnego HEAD, bez formalnego APPROVE. Polityka merge pozostaje UNKNOWN; fizyczny Android i natywny Windows NOT RUN.


## Zamrożone źródła

- Poprzedni E / nowo odtworzone RED: `ed234fd3e36b0e4fdec037fdbf2a1bfab72ee3d0`.
- Kod media/grant: `5c2b5feb8fa4cc138bc13a60063a9d8d0e281f8e`.
- Końcowy kod z domknięciem callbacków: `8a3c4efbef95e257631f650cb699963566537ba8`.
- integration: `30941683d3c74e82e240b1f23ed0c6c35d552f39`.
- Poprzednia naprawa ACK: `909c49e3923be3804b0028369c48b6c4c63d87d7` i `d008a1a5945174ff3f68ece0493dc3e4655c51bd`, zachowane w historii.
- [Niezależny raport i oryginalny probe](https://github.com/socir9/OrbitChat/blob/ef5fe36d409ae2b511167ac6a0d31c7734297882/screenshare/docs/STAGE_E_POST_FIX_INDEPENDENT_REVIEW.md): `ef5fe36d409ae2b511167ac6a0d31c7734297882`, osobna gałąź docs; raportu nie zmieniano ani nie scalano do E.

Przed modyfikacją świeże GitHub API i fetch potwierdziły HEAD oraz bazę. Przeczytano właściwe AGENTS.md, niezależne review z probe i STAGE_E_FGS_RACE_FIX.md. Rust/Slint/ARM64 walidowano na 5c2b5fe; późniejsze uzupełnienie zmienia wyłącznie Kotlin Bridge i jego regresję, bez żadnej zmiany wejść Rust/UI/manifestów. Ich wyniki zachowują ważność przez identyczność źródeł; końcowe JVM/Gradle i audyt aktualnego APK dotyczą również uzupełnienia callbacków. Późniejszy commit raportu/evidence nie zmienia produktu. Pełna regresja obejmuje te zamrożone źródła. Historia zachowana, bez rebase/force push.

## Przyczyna i harmonogram Main / worker

`callStarting(new)` atomowo zastępowało Owner, po czym uruchamiało `cleanup(old, closeMedia=false)`. `finish(old)` mogło wykonać `stopForeground` z rzeczywistego kodu Java finish przed kolejnymi instrukcjami RealtimeBridge: wyciszeniem gain, wyłączeniem ADM i późniejszym zwolnieniem Room. Sam mutex Session ani token usługi nie ustanawiał porządku wobec starego audio.

Na Main `stopForeground` występowało w tym samym stosie przed powrotem do wyciszenia. Na JNI workerze `finish` wysyłało Runnable na Main; scheduler mógł wstrzymać worker po enqueue i uruchomić Main jeszcze przy aktywnym ADM/PCM. Nie wolno było zakładać, że worker zwykle zdąży wcześniej.

Oryginalny niezmieniony probe uruchomiono ponownie na starym E: **2 FAIL, exit 1**. Przy stop: recording=true, published=true, pcm=16000. Następnie dwa przypadki przeniesiono do trwałego zestawu JVM, z właściwym kontraktem dopuszczającym wcześniejsze zamknięcie Room i wymagającym go przed FGS; przed poprawką również dały **2 FAIL, exit 1**. Zachowano źródła, logi i XML obu RED. To model Room/ADM/IPC, nie dowód RTP po zniknięciu FGS na telefonie.

## Rozwiązanie i własność zasobów

`CallSession.callStarting` zachowuje istniejącą transakcję ownership, a jej snapshot cleanup używa teraz `closeMedia=true`. Po wyjściu z ownership synchroniczny `bridge.closeIfOwned(old.id)` przechodzi przez bramkę RealtimeBridge i pełny teardown starego Room. Dopiero po jego powrocie wolno dojść do `finish(old)`.

Kolejność nowej ścieżki:

```text
validate new request / Session visibility
→ detach old + install new Owner (pod ownership)
→ poza ownership, Bridge.closeIfOwned(old)
→ invalidate connection epoch + microphone intent
→ permanently retire old PCM gate
→ ADM.setAudioRecordEnabled(false)
→ close streamAudio; Room.disconnect(); Room.release()
→ finish(old), synchronicznie na Main albo post na Main
→ dalszy startup nowej rozmowy z nową, domyślnie wyciszoną bramką
```

Stary `callClosed(old)` wywołany przez zamykanie Room nie odłącza nowego ownera: token nie pasuje. Cleanup zachowuje captured old service/id/deferred; kolejny owner nie jest pobierany w zastępstwie. Poprzednia naprawa ACK pozostaje niezmieniony poza wyborem closeMedia przy replacement.

Dodatkowe zabezpieczenia są potrzebne dla operacji, które wcześniej przeszły check i dopiero później wracają z coroutine/SDK:

- `MicrophoneGain.retire()` nieodwracalnie zamyka callback starego Room. Synchronizuje się z przetwarzaniem bufora; późniejsze `muted=false` starego continuation nie otwiera tego callbacku. Nowy Room dostaje nowy MicrophoneGain.
- Końcowy check i enable ADM w `applyMicrophone` są razem pod monitorem Bridge. Await foreground i zawieszalna publikacja pozostają poza nim. Zakończenie starej publikacji ponownie sprawdza owner/room/epoch/intent i wyłącza wyłącznie przechwycony stary Room/ADM. Nie używa nowej referencji gain do odciszenia starej operacji.
- Końcowe zapisy stanu startup i explicit unmute ponownie walidują generacje pod monitorem Bridge. Default muted, explicit mute, microphonePrivacyEpoch i wymóg świeżego unmute po reconnect są zachowane. Zmiana intent w ramach tego samego Room nie powoduje jego trwałego retire.
- `StreamAudio` ma jednokierunkowy stan closed: spóźnione `microphone(true)` lub wznowiony setup nie włącza ADM po close; spóźniony publish usuwa przechwycony stary output. Wymiana callbacku podczas close pozostawia stary mikrofon za jego bramką PCM.
- Brakujące/puste url, token lub id są odrzucane przed `callStarting`. Niedozwolony connect przy niewidocznej Activity również nie dotyka istniejącej rozmowy. Po prawidłowo przyjętej, świadomej operacji replacement błąd późniejszego połączenia kończy nową próbę; poprzednia nie jest już utrzymywana jako aktywna.

## Stary callback Room: dodatkowy RED → GREEN

Końcowa analiza znalazła też check→close w RoomEvent: stary Disconnected mógł sprawdzić token/epoch przed replacement, czekać na monitor Bridge i po jego zwolnieniu zamknąć już nową próbę. Wyodrębniono istniejące ciało dispatch bez zmiany zachowania i uruchomiono deterministyczny test dwóch wątków: rzeczywisty BLOCKED na monitorze Bridge, kontrola jego identityHashCode, replacement na wątku trzymającym monitor, potem wznowienie starego eventu. Przed poprawką nowy identyfikator został wyczyszczony: **1 FAIL, exit 1**. Zachowano kod i XML tego dodatkowego RED.

Check Room/token/epoch i dispatch callbacku są teraz razem w synchronized handleRoomEvent. Stary event czekający na monitor waliduje się dopiero po ewentualnym replacement, więc nie kończy ani nie zmienia transportu nowej rozmowy. Analogiczne terminalne ścieżki permission/control failure mają check i close razem pod monitorem; błędy starego setup i zastosowanie input device także ponownie walidują ownera w transakcji. Nie dodano await pod monitorami.

## Spóźniony grant: potwierdzone RED i fence

Dotychczasowy problem był osiągalny: A czeka na grant, End A anuluje join zanim Rtc jest zapisane w Hub, B łączy się i zostaje jawnie odciszone, wraca wcześniej wystawiony grant A. Adapter wykonywał `native::request(rtcConnect)` przed pierwszym sprawdzeniem cancel; stary task mógł zastąpić B, a potem zamknąć własną nową ścieżkę.

Dodano regresję do istniejącego harness `android_microphone_state.rs`, który kompiluje **produkcyjny android/src/rtc.rs** i podstawia atrapę JNI. Na niezmienionym adapterze test pokazał utratę aktywnego B: **1 FAIL, exit 101**. Nie użyto alternatywnej implementacji connect jako modelu produktu. W nowym kodzie test wymaga jednocześnie: identyczny aktywny token B, zachowany enabled, dokładnie jedno rtcConnect (B) i zero rtcClose ze starego A. Ma GREEN razem z pozostałymi dziesięcioma testami adaptera.

`MediaJoin` posiada współdzieloną bramkę admission/cancel oraz tożsamość instancji. `admit` trzyma ją od sprawdzenia cancellation do zakończenia synchronicznego JNI. End usuwa join ze slotu Hub i anuluje go pod tą samą bramką przed dopuszczeniem następnego join. Gdy cancel wygra, stare A nie wejdzie do JNI; gdy admission wygra, jego JNI kończy się przed powrotem cancel, a nowy join nie może go wyprzedzić. To nie jest samotny check przed JNI.

W Hub końcowy zapis Rtc i weryfikacja aktualnego join są razem pod blokadą slotu; spóźnione completion ani error nie instalują Rtc i nie czyszczą nowszego join. Slot jest czyszczony według tożsamości instancji, nie samego logicznego call_id. Zmiana jest ograniczona do cyklu media join; brak nowych zależności, zmian backend API lub kontraktów realtime ACK.

Trzy nowe testy Rust deterministycznie sprawdzają: cancel między early check i admission przy aktywnym nowym ownerze; admission wygrywające z równoległym cancel; stare completion wobec nowego slotu. Używają rzeczywistych wątków, kanałów/barier, bez sleep.

## Blokady i reentrancy

Porządek Kotlin pozostaje `RealtimeBridge → CallSession.ownership → CallLifecycle`. Lifecycle jest liściem. Nie ma Bridge/JNI/Android IPC/complete/cancel deferred ani await pod ownership. W szczególności nowe closeMedia wykonuje Bridge dopiero po zwolnieniu ownership. Zwrotny `nativeEndCall` pozostaje odroczony przez Handler, również podczas synchronicznego JNI admission.

Monitor gain obejmuje wyłącznie operacje PCM i retire, bez callbacku do Bridge/Session. StreamAudio nie czeka na foreground przy trzymanej swojej blokadzie i nie trzyma jej podczas zawieszalnego publish. Zawieszalna publikacja mikrofonu pozostaje poza monitorem Bridge; krótkie check/enable i commit są serializowane z teardown.

Rust: End bierze slot Hub, potem bramkę jego join; ścieżka admit bierze bramkę join i JNI, bez pobierania slotu w odwrotnej kolejności. Pod admission nie ma await. Commit wyniku bierze slot Hub, aby porównać tożsamość i zapisać Rtc. Dotychczasowe `end_android_call` zwalnia slot Rtc przed pobraniem media_join. Odroczone JNI End zapobiega synchronicznemu powrotowi do mutexów Rust z Bridge cleanup. Nie wyciągamy z testów JVM ogólnego dowodu braku wszystkich deadlocków zewnętrznego SDK/Androida.

## Trwałe regresje i wyniki

| Kontrola na nowym kodzie | Wynik | Exit |
|---|---|---:|
| Końcowy Gradle: testReleaseUnitTest / assembleReleaseAndroidTest / lintVitalRelease | 66 PASS, 0 FAIL, 0 skipped; 11 tasks wykonane, 44 up-to-date po uzupełnieniu callbacków | 0 |
| Zachowane JVM | Wszystkie 58 poprzednich + 8 nowych; CallSessionTest (w tym 14 poprzednich P2) bajtowo bez zmian | 0 |
| Kontrolowane przeploty ACK | 1000, po 250 czterech kolejności; 2 wątki + identityHashCode monitora + rzeczywisty BLOCKED | 0 |
| Dodatkowe media replacement / close | 100 deterministycznych harmonogramów; Main=50, worker=50; replacement=50, close=50 | 0 |
| Pełny Rust workspace lib/bins/tests, synthetic-media-tests | 368 PASS / 0 FAIL / 17 ignored, 33 harnesses | 0 |
| Dwa osobno wybrane syntetyczne PCM ignored | 2 PASS; pozostałe 15 ignored nadal niewykonane | 0 |
| Skupiony produkcyjny adapter Android Rust | 11 PASS, w tym nowy cancelled late grant | 0 |
| Skupiona admission | 3 PASS | 0 |
| Android Slint preview | 16 PASS, 7 harnesses | 0 |
| Preview stron + login/registration/touch | 20 renderów stron, 4 rozmiary (390×844, 360×780, 844×390, 800×1200) | 0 |
| Clippy Linux workspace / Android ARM64 | Oba zakończone z domyślnymi ostrzeżeniami, bez -D warnings | 0 / 0 |
| ARM64 cargo check / cargo rustc link | Oba zakończone; świeżo wytworzone JNI z nowego Rust | 0 / 0 |
| Gradle assembleRelease ze świeżym JNI | Aktualny unsigned APK | 0 |
| Skompilowane JNI / APK audit | 12 deskryptorów; 6 JNI exports + 2 entrypoints; exact stripped JNI, ABI i DT_NEEDED | 0 / 0 |
| ELF i ZIP 16 KiB | Wszystkie 4 biblioteki AArch64; zipalign -c -P 16 -v 4 | 0 |
| Scoped rustfmt / git diff --check | Brak nowego długu, bez globalnego fmt | 0 / 0 |
| adb devices -l | Pusta lista; test dostępności, nie runtime acceptance | 0 |
| Android runtime / natywny Windows | NOT RUN | — |

W nowych dwóch przypadkach przy wywołaniu stopForeground z prawdziwego Java finish: **recording=false, published=false, pcm=0, Room released=true**. StopForeground i stopSelfResult są atrapami Android IPC. Testy wymagają kolejności Room.disconnect → Room.release → stopForeground, jednego zatrzymania i braku cross-token finish. Worker jest wstrzymany po enqueue rzeczywistego finish, a dodatkowy test zatrzymuje go jeszcze przed skutecznym ADM disable: wtedy FGS nie może być zatrzymany, a PCM już jest zerowane. Barierami sterują CountDownLatch, bez sleep.

Nowy stress: 100 żądań cleanup starej usługi, 100 stopForeground, 50 finish nowej usługi, pending=0. Liczba wejść do rzeczywistej metody finish starej usługi wynosi 150 (50 Main + 50 worker×2); nie oznacza 150 cleanup ani OS stops. Nowy test obejmuje także opóźnioną publikację zwolnionego Room, zachowanie nowej bramki oraz brak restartu ADM przez zamknięte StreamAudio. Fixture zatrzymuje tworzenie nowego silnika dopiero po krytycznym synchronicznym prefiksie; nie używa prawdziwego EGL/urządzenia.

Poprzedni stress ACK: finish(old)=1000, finish(new)=500, 1500 start requests IPC, 2000 atrap usług, 1500 zakończonych/anulowanych deferred, pending=0 / Idle / muted=true / foreground=false. Testy weryfikują dokładne liczby oraz tokeny. Stare asercje timeout 4999/5000 ms, Room-before-FGS dla End, stale callbacks i brak przywrócenia mikrofonu po reconnect pozostały GREEN. Nie sumowano powtórzeń focused i full do liczby unikalnych testów.

Środowisko: Linux x86_64, Rust1.98, Clang21, FFmpeg7.1.5; JDK17.0.17, Gradle8.11.1, SDK35, NDK27.2. Użyto zachowanego lokalnego toolchain/cache i istniejącego obrazu; bez instalacji systemowej, clean ani manipulacji mtime. Wspólny cache Cargo jest serializowany przez lock, Gradle działał niezależnie. DISABLE_TELEMETRY=1, bez capture gospodarza i widocznego GUI. Clippy PASS oznacza exit 0 z domyślną polityką ostrzeżeń; nie oznacza braku warnings.

Aktualny APK zawiera świeży Rust dev/debug=0, max-page-size=16384. Nie zastąpiono go poprzednim JNI: mtime linku jest po starcie zadania, kod ma SHA nowej poprawki, a bibliotekę APK porównano bajtowo z niezależnie stripowanym bieżącym buildem. ABI arm64-v8a, dev.flint, minSdk28/targetSdk35, APK unsigned i wyłącznie walidacyjny.

- JNI SHA256: `b8640b56deb3f796ed092c9ccea17cec30ec1cdf8b4cf124d07e7a301bdda6a8`.
- Niezależnie stripowane JNI: `ec540893bb8ba5edd2bcd31ced630fc93cad15fc45ac253a547d3d2f01ce3c67`.
- APK SHA256: `cb43a8154b2f59b5cee08547b4fdf1a53876133e7aa867fa347fcd85a2d43e2a`.


## Niepowodzenia zachowane w dowodach

- Oryginalny probe replacement na old: 2 FAIL / exit 1.
- Dwa promowane testy z wymaganym kontraktem na old: 2 FAIL / exit 1.
- Produkcyjny adapter Rust z anulowanym grantem na old: 1 FAIL / exit 101.
- Pierwszy nowy przebieg JVM po poprawce: 59 PASS / 3 FAIL / exit 1. Błędna nowa asercja zakładała jedno wejście do Java finish na workerze. W rzeczywistej implementacji jedno żądanie cleanup daje dwa wejścia (worker + Runnable Main), ale dokładnie jeden stopForeground i stopSelfResult. Poprawiono liczenie nowych testów na Main=1/worker=2; asercje gate PCM/ADM/Room i jeden OS stop zachowano. Wszystkie 58 wcześniejszych testów pozostało GREEN.
- Pierwszy scoped format: exit 1, nowe moduły/import oraz edytowany fragment error handling wymagały właściwej kolejności/formatowania. Poprawiono wyłącznie dotknięte miejsca, bez globalnego formatowania i bez zmiany kryterium kontroli.
- Skupiony test bramki `--lib --test android_microphone_state media_join` wykonał 3 unit testy i odfiltrował testy adaptera. Nie przedstawiano 0 testów adaptera jako GREEN dla grantu; adapter osobno uruchomiono w całości (11 PASS).

Dodatkowy RED callbacku Room: 1 FAIL / exit 1, opisany wyżej i zachowany w archiwum. Innych niepowodzeń produktu w końcowej walidacji nie pominięto; komplet rzeczywistych exit codes jest w tabeli i receipts.

## GitHub, publikacja i granice akceptacji

Odczyt polityki/review/checks: `2026-10-19T09:42:36.183726+00:00`. Ostatnia kontrola HEAD/bazy przed push: `2026-10-19T09:55:30.222619+00:00` (github-final-before-push.json). Remote #223 nadal old HEAD ed234fd, baza integration 30941683. Metadane i review/checks odczytano exit 0; reviews=[], requested reviewers/teams=[], reviewDecision pusty. Stary HEAD miał GitGuardian SUCCESS i Graphite AI Reviews SKIPPED; nie są to checks nowego kodu.

Protection integration, rulesets z includes_parents i efektywne rules/branches/integration zwróciły HTTP403 / CLI exit 1. Pełna polityka wymaganych approvals/checks: **UNKNOWN**. Pusty reviewDecision, CLEAN ani lokalne GREEN nie potwierdzają wymaganych zatwierdzeń. Nowe hosted checks nie są zastępowane lokalnymi wynikami. Nie wykonano APPROVE własnego kodu, nie użyto admin bypass, nie wyłączono checks ani ochrony.

Kod i raport publikowane na istniejącej gałęzi #223 wyłącznie zwykłym fast-forward push po ponownym sprawdzeniu remote HEAD. Commity mają [skip ci]. Opis PR aktualizowany o końcową implementację, wyniki i ograniczenia. Nie zlecano dispatch/rerun Actions; nie zmieniono workflowów. Nie scalono #223, nie dotykano #224, nie wykonywano release ani deploymentu.

READY FOR MERGE pozostaje NO: potrzebny jest nowy niezależny przegląd tej poprawki oraz potwierdzenie formalnych merge gates. READY FOR RELEASE pozostaje NO: brak Android runtime, natywnego Windows i zaakceptowanej docelowej paczki produkcyjnej.


## Dowody i odtwarzalność

[Nowe receipts, pełne logi, XML i runnery](evidence/stage-e-replacement-media-order/evidence.zip). Archiwum zawiera osobne XML oryginalnego RED, promowanego RED, pierwszego FAIL testów oraz końcowych 66 JVM; oryginalny niezmieniony probe; produkcyjny rtc.rs i harness z RED grantu; final-jvm-counts, test-counts, manifest SHA256 nowych wejść, audyt świeżego APK i odczyty GitHub. Pomiary pochodzą z headless-checks.py i task-report.py; czas poza pomiarami nie jest opisany jako idle.

Reprodukcja replacement na old: dodać zewnętrzny sourceSet z oryginalnym probe i filtrem dev.flint.ReplacementMediaReviewProbe — oczekiwane 2 FAIL / exit 1. Trwałe nowe testy są już w standardowym sourceSet, bez init.gradle. Dwa wymagane przypadki mają te same nazwy mainReplacementMustGateOldAudioBeforeFgsStop i jniWorkerReplacementMustGateOldAudioBeforeFgsStop; ich właściwa asercja wymaga wcześniejszego teardown, nie historycznego pozostawienia Room. Komendy wszystkich procesów zapisano w receipts i JSON poniżej; zadaniowe ścieżki tools/work należy dostosować przy odtwarzaniu w innym środowisku.

NOT RUN: fizyczny/emulowany Android FGS/while-in-use/RTP/mikrofon/MediaProjection, Home/blokada ≥5 minut, OEM/Doze, rzeczywiste recreation/process kill i account switch w rozmowie; natywny Windows. Budowa AndroidTest APK nie oznacza wykonania instrumentation. Pozostałe 15 ignored Rust pozostaje niewykonane. Modele i callback PCM potwierdzają porządek aplikacyjny, nie stan urządzenia ani transmisję RTP po zatrzymaniu FGS. Pozostają ryzyka zewnętrznego SDK/OS wymagające tych prób; nie potwierdzono nowego P0/P1 w wykonanym zakresie.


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
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/android-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/android-devices.json",
      "reason": "Pusta lista; Android runtime pozostaje NOT RUN."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-replacement-fix/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/compiled-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-replacement-fix/check-apk.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"ed234fd...HEAD\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/diff-check-callback-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"ed234fd...HEAD\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/diff-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/final-gradle-callback-fence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/final-gradle.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": [
        "gh",
        "api",
        "repos/socir9/OrbitChat/pulls/223",
        "--jq",
        "{head:.head.sha,base:.base.sha,state,merged,mergeable,mergeable_state,updated_at}"
      ],
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/github-final-before-push.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/green-android-adapter.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--test\", \"android_microphone_state\", \"media_join\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/green-grant-and-admission.json",
      "reason": "3 admission unit tests; filtr odrzucił wszystkie adapter tests. Adapter uruchomiono osobno w całości."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/green-jvm-initial.json",
      "reason": "59 PASS / 3 FAIL: błędne liczenie workerowego Java finish; gate i jeden OS stop pozostają wymagane."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/green-jvm-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/jni-arm64-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"cancelled_late_grant_cannot_replace_an_active_unmuted_call\", \"--\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/red-cancelled-grant.json",
      "reason": "1 FAIL na oryginalnym produkcyjnym adapterze Rust: anulowane A zastępuje aktywne B."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-post-fix-review/probes.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.ReplacementMediaReviewProbe\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/red-original-replacement.json",
      "reason": "2 FAIL na niezmienionym ed234fd: media-before-FGS RED."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.ReplacementMediaOrderTest.mainReplacementMustGateOldAudioBeforeFgsStop\", \"--tests\", \"dev.flint.ReplacementMediaOrderTest.jniWorkerReplacementMustGateOldAudioBeforeFgsStop\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/red-permanent-replacement.json",
      "reason": "2 FAIL na starym kodzie z promowanym wymaganym kontraktem."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.MediaIsolationTest.oldDisconnectedEventWaitingOnBridgeCannotCloseReplacement\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/red-stale-room-event.json",
      "reason": "1 FAIL: stary Disconnected po oczekiwaniu na monitor zamyka nową próbę."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--exit-code\", \"5c2b5fe\", \"HEAD\", \"--\", \"screenshare/src\", \"screenshare/android/src\", \"screenshare/ui\", \"screenshare/android/ui\", \"screenshare/android/preview\", \"screenshare/Cargo.toml\", \"screenshare/Cargo.lock\", \"screenshare/android/Cargo.toml\", \"screenshare/android/Cargo.lock\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/rust-source-equivalence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-replacement-fix/check-format.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/scoped-format-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-replacement-fix/check-format.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/scoped-format-initial.json",
      "reason": "Nowe wpisy modułów/import i edytowany fragment wymagają scoped format."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-replacement-fix/check-format.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/scoped-format-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; synthetic/headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-replacement-media-order/evidence.zip :: evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests --no-fail-fast -- --test-threads=1",
      "environment": "Brak natywnego Windows runnera.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Brak natywnego Windows runnera."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Android runtime: FGS/while-in-use/RTP/microphone/MediaProjection; Home/lock >=5min; OEM/Doze; recreation/process kill/account switch",
      "environment": "Brak podłączonego urządzenia/emulatora Android.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Brak podłączonego urządzenia/emulatora Android."
    }
  ],
  "limitations": [
    "Wszystkie wpisy self-reported / local-process; nie hosted CI.",
    "RED i pierwsze FAIL zachowane oddzielnie od końcowego GREEN.",
    "Android runtime, Windows i 15 ignored Rust nadal NOT RUN.",
    "APK unsigned z Rust dev/debug=0 nie jest paczką produkcyjną.",
    "Polityka GitHub UNKNOWN po 403; brak formalnego APPROVE."
  ]
}
```
