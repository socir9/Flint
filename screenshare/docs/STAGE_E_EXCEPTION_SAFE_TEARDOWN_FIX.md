# OrbitChat / Flint — Stage E: exception-safe SDK teardown

Data: 19 października 2026, Europe/Warsaw; receipts mają znaczniki UTC. Nowe procesy lokalne, headless i media syntetyczne.

**TECHNICAL FIX: PASS. READY FOR INDEPENDENT REVIEW: YES.** Naprawiono P2-01 wraz z trwałymi regresjami. Wyniki poniżej potwierdzają kontrakt aplikacji przy kontrolowanych wyjątkach, nie fizyczne zatrzymanie urządzenia po dowolnej awarii SDK. Nie wykonano formalnego APPROVE.

## Zamrożone źródła

| Rola | SHA |
|---|---|
| Stary HEAD #223, potwierdzony świeżym REST/fetch | `b4d6c8f22a95e7169d342fab9eb93c9e22e093fa` |
| Nowy commit kodu i trwałych testów | `5a99904ae0a1ed95a152baf1a1f5ab822c211cff` |
| Baza integration, odczytana z PR/origin | `30941683d3c74e82e240b1f23ed0c6c35d552f39` |
| Historyczne review i oryginalne probe, osobna gałąź docs | `352267cda268ff4e732a6000af291d15dd41af6c` |

Przeczytano właściwe AGENTS.md, CONTRIBUTING i format Test Evidence, [raport P2-01](https://github.com/socir9/OrbitChat/blob/352267cda268ff4e732a6000af291d15dd41af6c/screenshare/docs/STAGE_E_FINAL_INTEGRATION_REVIEW.md), oryginalny FinalIntegrationReviewProbe oraz wcześniejsze STAGE_E_FGS_RACE_FIX i STAGE_E_REPLACEMENT_MEDIA_ORDER_FIX z ACK, replacement i MediaJoin. Nie scalano gałęzi dokumentacyjnej. Diff naprawy obejmuje 7 plików Kotlin/testów, +724/−70. Rust, Slint, manifesty/locki, JNI Rust i dotychczasowe 66 testów są niezmienione. Pierwsza implementacja ma SHA b5a55482777c347c10423ac7c8cfcaecde836cb0. Ostatni commit przywraca wyłącznie przeciążenia konstruktorów Java (@JvmOverloads). Rust/Slint uruchomiono podczas b5a5548; receipt rust-inputs-final-unchanged potwierdza bajtowo te same wejścia poza platformą Kotlin także na końcowym 5a99904. Końcowy JVM/Gradle/APK dotyczą 5a99904. Końcowy commit raportu/evidence jest wyłącznie dokumentacyjny; nie zmienia testowanych źródeł. Manifest SHA256 i receipt rust-source-unchanged wiążą wyniki z kodem.

## Root cause i ponowne RED

Problem A: releaseResources zerowało Room, następnie wykonywało `disconnect(); release(); engine.close()` w jednym niechronionym ciągu. Wyjątek disconnect pomijał release/engine, a cleanup Session dochodził do finish przez finally. Owner i referencja Room były już odłączone, więc następny End nie mógł dokończyć pominiętych operacji. Replacement mógł zostać przerwany pomiędzy instalacją nowego Owner a dalszym startup.

Problem B: StreamAudio.close ustawiał closed=true przed unpublish, capturer release i ADM false. Wyjątek pierwszego SDK call pomijał kolejne kroki i zerowanie referencji. Kolejne close wracało natychmiast. Start dodatkowo mógł stracić pierwotny wyjątek, jeżeli jego cleanup rzucił drugi.

**Oryginalny niezmieniony probe pobrano z commitu 352267c. Na b4d6c8f ponownie wykonano oba testy: 2 FAIL / exit 1.** Zachowano źródło, log i XML. Odtworzono `Room.release=0, finish(old)=1` oraz `StreamAudio.active=true, ADM disables=0`. Na pierwszej poprawce ten sam zewnętrzny probe ma 3 PASS / exit 0, łącznie z reentrancy; końcowy zestaw trwały zawiera te same trzy testy i pełne pierwotne asercje, pod nazwą SdkTeardownTest.

## Architektura snapshotów i polityka ponowień

[RealtimeBridge.releaseResources:806](https://github.com/socir9/OrbitChat/blob/5a99904ae0a1ed95a152baf1a1f5ab822c211cff/screenshare/android/platform/app/src/main/java/dev/flint/RealtimeBridge.kt#L806) najpierw trwale retire stary gain i unieważnia intent/preview. Przejmuje wszystkie referencje do lokalnego snapshotu: Room, engine, StreamAudio, renderery, sinki, jobs, permission/deferred i capture fence. Zeruje pola i stan Bridge **przed** wywołaniem zewnętrznego kodu. Żadna późniejsza lambda snapshotu nie pobiera nowego Room/engine/gain z pól Bridge.

Wąski helper SdkCleanup wykonuje osobne nazwane kroki i kontynuuje po każdym Exception. To nie jest jeden catch wokół całego teardown. Każda zakończona operacja jest wykonywana tylko raz. Po zakończeniu helper usuwa lambdy, nie zatrzymując referencji do natywnych zasobów. Ponowne/reentrant run nie uruchamia ponownie trwającego lub zakończonego planu. CleanupDiagnostics zapisuje każdą porażkę do sanitizowanego Log.w oraz licznik i ostatnie 64 wpisy w pamięci; bez tokenów, wiadomości wyjątku i referencji do SDK. Pełne typy/kroki/numery prób pozostają dostępne do diagnostyki. Flaga uncertain oznacza brak poprawnego powrotu z kroku po zużyciu jego budżetu; false po udanym retry nie stanowi fizycznego potwierdzenia odwrócenia wcześniejszej częściowej awarii.

| Operacja | Polityka |
|---|---|
| ADM false, SDK microphone mute, usunięcie renderera/sinka, wymiana callbacku | Idempotentne ustawienie/usunięcie; po wyjątku najwyżej jedna natychmiastowa dodatkowa próba, przed dalszym teardown. Poprawna operacja nie jest ponawiana. |
| Room.disconnect | Najwyżej 2 próby. LiveKit sprawdza DISCONNECTED i nie wykonuje ponownie pełnego disconnect zakończonego wcześniej. Room.release samo także używa tego guardu. |
| Room.release, unpublishTrack(...,true), capturer release, GPU/native release | Jedna jawna próba. Wyjątek może wystąpić po częściowym zwolnieniu; ślepe powtórzenie mogłoby podwójnie zwolnić natywny zasób. Pozostałe kroki i bezpieczne fallbacki są wykonywane niezależnie. |
| Engine.close i worker.close | Jednokierunkowy closed plus osobne kroki dla obu workerów. Każdy GPU obiekt ma własną próbę release, a root completion i quit są niezależne. |
| Kolejny End/close | Nie powtarza zużytego budżetu ani niszczących operacji. Dokończenie przejściowego błędu następuje w ograniczonej drugiej próbie bezpiecznego kroku; destruktywne niejednoznaczne wyniki pozostają oznaczone jako niepewne. |

Nie wprowadzono kolejki nieograniczonych ponowień ani cleanup pobierającego aktualnego ownera. Dwie próby tego samego idempotentnego kroku dotyczą tej samej przechwyconej starej referencji. Jeśli nadal zawodzi, aplikacja przechodzi do niezależnych alternatyw i zapisuje wynik, zamiast zatrzymać się w połowie lub trzymać usługę bez końca.

## StreamAudio i spóźniona publikacja

[StreamAudio.close:95](https://github.com/socir9/OrbitChat/blob/5a99904ae0a1ed95a152baf1a1f5ab822c211cff/screenshare/android/platform/app/src/main/java/dev/flint/StreamAudio.kt#L95) oddziela closed od snapshotu track/capturer: nowe start/microphone(true) są blokowane, ale wcześniejsze błędy nie pomijają pozostałych prób. Referencje track/capturer są odłączane przed SDK, więc active=false nie udaje, że nieznany fizyczny stan został potwierdzony — oznacza brak aktywnego zasobu w ownerze aplikacji.

Callback odłączonego output dostaje własny nieodwracalny zero gain. Sam screen-audio stop nie retire wspólnego gain mikrofonu Room, więc późniejsze prawidłowe unmute Room nadal działa. Stary Mixer po closed nie pobiera playback. Wyjątek callback/unpublish nie pomija capturer release i ADM false. Start zachowuje pierwotny wyjątek i dołącza porażki cleanup jako suppressed, bez jego maskowania.

Jeśli publish jest zawieszony, close od razu zamyka callback, zwalnia capturer i wyłącza ADM, ale nie niszczy track w trakcie publish. Completion/finally przejmuje jedną próbę późnego unpublish oraz ponowne idempotentne ADM false, ponieważ SDK mogło zmienić stan po wcześniejszym close. Nie powtarza poprawnego unpublish/dispose. Pełne zamknięcie Room jest dodatkowym fallbackiem dla publikacji, która nie wróciła. Test wymusza opóźnione completion i wymaga: jedno unpublish, jedno capturer release, dwie uzasadnione bramki ADM false, żadnego ponownego ADM true.

## PCM, FGS i stan niepewny

W zwykłym Session End/replacement obowiązuje:

```text
owner detach / epoch + intent invalidated
→ permanent old PCM retire
→ ADM false
→ odłączenie rendererów/sinków + StreamAudio cleanup
→ Room.disconnect → Room.release
→ engine.close
→ old service.finish (Main bezpośrednio albo post na Main)
```

Także prefiks rtcClose trwale retire PCM przed ADM i odroczonym zwolnieniem Room. Stary deferred applyMicrophone nie może ponownie otworzyć retired gain. Istniejące identity/epoch/intent fences i owner-bound FGS pozostają w mocy.

Jeżeli ADM false lub Room.release rzuci wyjątek, niezależny fallback próbuje `JavaAudioDeviceModule.setMicrophoneMute(true)`, najwyżej dwukrotnie. To dodatkowa bramka starego, już odłączonego Room. Bytecode użytej wersji potwierdza, że setAudioRecordEnabled i setMicrophoneMute działają przez Java audio input; nie wykonujemy dodatkowego native release nieznanego ADM, którego wcześniejsze release mogło już częściowo zwolnić.

**Polityka zakończenia FGS:** aplikacja kończy stary owner po trwałym zamknięciu PCM oraz wykonaniu wszystkich dostępnych, bezpiecznych prób/fallbacków mediów. Przy zdrowym SDK testy potwierdzają Room-before-FGS i faktyczne wykonanie obu jawnych kroków Room. Przy błędach SDK nie deklarujemy fizycznego zatrzymania AudioRecord/Room/MediaProjection. Wynik końcowej próby takiego kroku jest niepewny; aplikacyjny capture/publish intent jest odwołany, callbacki starego ownera pozostają za zerującą bramką, Room/engine cleanup został niezależnie podjęty, FGS nie pozostaje bez ograniczenia. Trzymanie usługi bez końca ani ponowne potencjalne double-free nie rozwiązuje niejednoznaczności SDK. Taki przypadek wymaga diagnostyki/runtime, nie etykiety „physical stop PASS”. Kontrakt dotyczy Exception z SDK; fatalne błędy VM i zabicie procesu nie gwarantują wykonania cleanup.

Osobny test wymusza jednocześnie: ADM disable 2× FAIL, Room release 1× FAIL i SDK microphone mute 2× FAIL. Wymaga nadal PCM=0 po próbie starego muted=false, jednego engine.close i jednego finish, dokładnej kolejności oraz 5 zachowanych porażek. To dowód kontraktu software przy skrajnym fault-injection, nie dowód zatrzymania sprzętu.

[AndroidVideoEngine](https://github.com/socir9/OrbitChat/blob/5a99904ae0a1ed95a152baf1a1f5ab822c211cff/screenshare/android/platform/app/src/main/java/dev/flint/AndroidVideoEngine.kt#L106) zwalnia GPU obiekty na ich handlerze, niezależnie od błędu poprzedniego release. Błąd root release nie pomija quit. Jeśli handler odrzuci cleanup, próba zostaje oznaczona niepewnie, a completion/quit nadal są wykonywane. Akceptacja post oznacza zlecenie asynchronicznego GPU cleanup, nie potwierdzenie fizycznego zwolnienia GPU przed finish. GPU nie jest ścieżką przechwytywania mikrofonu.

## Reentrancy i graf blokad

Dodatkowy test znalazł kolejność w pierwszej wersji poprawki: synchroniczny Disconnected podczas unpublish od razu uruchamiał Bridge.close/callClosed, zanim zewnętrzny StreamAudio.close doszedł do capturer release. **1 FAIL / exit 1**, zachowany jako osobny RED wstępnej poprawki, nie przypisany końcowemu SHA.

SdkCleanup zaznacza bieżący stos SDK w ThreadLocal. handleRoomEvent z takiego stosu odracza dispatch na Main **przed próbą pobrania Bridge**. Pozwala wrócić z aktualnego unpublish/dispose i puścić monitor StreamAudio; nie czeka na własny stos SDK. Po odroczeniu Room identity/token/epoch i wykonanie eventu są ponownie razem pod Bridge. Zwykły stary event czekający na Bridge nadal zostaje odrzucony po replacement. Nowa regresja wymaga capturer cleanup przed finish oraz dokładnie jednego unpublish/disconnect/release/finish. Oryginalny synchroniczny event z disconnect/release także zachowano w trwałym zestawie.

Porządek pozostaje `RealtimeBridge → CallSession.ownership → CallLifecycle`. Ownership obejmuje wyłącznie transakcję token/lifecycle/pending/service i jest zwalniany przed deferred completion, Bridge/SDK/JNI/IPC. Capture snapshotów nie dodaje odwrotnej krawędzi. Bridge może brać monitory StreamAudio, gain, planu cleanup i silnika; gain/diagnostics są liśćmi. GpuFrames zwalnia własny lock przed pending frame release i handler.post. Cleanup SDK może wyemitować RoomEvent, lecz odroczenie następuje przed Bridge, więc nie tworzy cyklu StreamAudio → Bridge → StreamAudio przez synchroniczny callback.

CallSession.cleanup wykonuje osobno pending, captured old media, captured old service.finish i post nativeEndCall. Błąd jednego kroku nie pomija następnego; raportowany jest w diagnostyce. serviceFailed/serviceDestroyed/timeout nadal przejmują jeden owner i ten sam cleanup. callClosed po pełnym Bridge teardown nie zamyka mediów drugi raz. Native End pozostaje postowane, bez synchronicznego powrotu do mutexów Rust.

Rust nie został zmieniony. Dotychczasowe `Hub media_join → MediaJoin.gate → synchroniczne JNI → Bridge` nadal nie ma odwrotnej krawędzi z cleanup: nativeEndCall jest odroczony. Hub end_android_call zwalnia rtc slot przed media_join; identity/cancel/epoch commit i clear_if_current pozostają bez zmian. Nie znaleziono nowego konkretnego cyklu; testy nie są dowodem braku wszystkich deadlocków zewnętrznego SDK/OS.

## Trwałe testy i pełna regresja

Dodano **18 JVM**: 16 SdkTeardownTest i 2 VideoEngineCleanupTest. Dwa oryginalne RED i pierwotny reentrant test zachowują pełne asercje. Oprócz każdego wymienionego punktu SDK testy obejmują: serviceFailed/destroy/callClosed, timeout 4999/5000, zachowanie pierwotnego wyjątku start, late publish, niezależny output zero gate, dwa End i replacement, stare RoomEvent, porażki GPU release oraz odrzucony handler.

40 kontrolowanych harmonogramów błędów: 20 Main i 20 worker JVM modelujący wywołujący wątek JNI, bez losowych sleep. Nie jest to wykonanie natywnego JNI/instrumentation na Androidzie. Rzeczywisty Java finish i atrapione OS stop; worker jest zatrzymywany po enqueue finish, a test weryfikuje wcześniejsze próby Room/engine i PCM=0. Każdy przypadek wymaga dokładnych liczników, jednego OS stop i braku cross-token finish. Równoczesny replacement sprawdza rzeczywisty BLOCKED oraz identityHashCode monitora Bridge przez ThreadMXBean, następnie nietknięty nowy Room/gain/owner i pending=0.

GPU tests uruchamiają rzeczywiste metody close silnika i obu workerów na wstrzykniętych syntetycznych zasobach i kontrolowanej kolejce Handler. Konstruktor/EGL/host GPU nie są uruchamiane. Asercje obejmują po jednej próbie każdego release, kolejność target/frames/drawer/EGL/quit, jeden root release, dwa quit i diagnostykę każdego fault. Brak framework EGL w lokalnym JVM nie został przedstawiony jako wykonanie Android runtime.

| Kontrola | Wynik | Exit |
|---|---|---:|
| Oryginalne RED na b4d6c8f | 2 FAIL | 1 |
| Końcowy focused fault-injection | 18 PASS / 0 FAIL / 0 skipped | 0 |
| Pełny JVM + AndroidTest APK + lintVitalRelease na 5a99904, --rerun-tasks | **84 PASS / 0 FAIL / 0 skipped**, 55 tasks wykonane | 0 |
| Zachowane ACK / media / nowe fault schedules | 1000 / 100 / 40 kontrolowanych harmonogramów | 0 |
| Rust workspace lib/bins/tests, synthetic-media-tests | **368 PASS / 0 FAIL / 17 ignored**, 33 harnesses | 0 |
| Dwa wybrane ignored synthetic PCM, osobno | 2 PASS; pozostałe 15 ignored niewykonane | 0 |
| Android Slint preview | **16 PASS / 0 FAIL / 0 ignored**, 7 harnesses | 0 |
| Preview stron / login / registration / touch | 20 renderów, 4 rozmiary | 0 |
| Clippy Linux workspace / Android ARM64 | Domyślne warnings, bez -D warnings | 0 / 0 |
| ARM64 cargo check / cargo rustc link | Bieżące wejścia Rust, cache | 0 / 0 |
| Gradle assembleRelease | Nowy APK, 5 tasks wykonane / 44 up-to-date | 0 |
| JNI descriptors i exports / APK audit | 12 deskryptorów + 6 exports + 2 entrypoints; 4 ELF/ZIP 16 KiB | 0 / 0 |
| Scoped rustfmt / git diff --check | Brak nowego długu / whitespace | 0 / 0 |
| Źródła Rust przed użyciem cache / równoważność po Java ABI fix | Bajtowo bez zmian | 0 / 0 |
| adb devices -l | Lista pusta; tylko kontrola dostępności | 0 |
| Android runtime / natywny Windows | NOT RUN | — |

Poprzednie 66 testów i wszystkie ich asercje są zachowane. Stary stress ACK nadal wymaga 1000 przeplotów (4×250), dwóch wątków, rzeczywistego blokowania na ownership i tożsamości monitora; finish(old)=1000, finish(new)=500, start IPC=1500, 1500 zakończonych/anulowanych deferred, pending=0. Stary media stress nadal wymaga 100 harmonogramów (Main/worker po 50, replacement/close po 50), old cleanup=100, real Java finish entries=150, OS stop doubles=100, finish(new)=50, pending=0. Nie sumowano powtórzeń jako nowych unikalnych testów.

Default muted, explicit unmute, microphonePrivacyEpoch/reconnect fencing, CaptureFence C/D, niezależne camera/screen/voice/playback, procesowy owner i Activity recreation są nadal w puli. Testy adaptera Rust ponownie obejmują anulowany late grant i MediaJoin admission/cancel; workspace także snapshot ACK/reconciliation. Instancyjne thumbnail JNI i procesowe JNI sprawdzono skompilowanymi deskryptorami/flagami. Nie jest to formalne zatwierdzenie przez niezależną uprawnioną osobę.

## Zachowane niepowodzenia i ograniczenia

- Oryginalne b4d6c8f: 2 wymagane FAIL, exit 1.
- focused-sdk-v1: 8 testów, 5 PASS / 3 FAIL; `any()` przekazało null do nienullowego Kotlin removeSink w nowym fixture. Użyto rzeczywistego captured sink; asercje niezmienione.
- focused-sdk-v2: 11 testów, 10 PASS / 1 FAIL; brak matchera domyślnego PublishListener w nowym stubie publish. Dodano isNull i użyto rawArguments dla Continuation; bez zmiany asercji.
- focused-sdk-v3: 11 PASS, exit 0.
- focused-sdk-v4: 16 testów, 14 PASS / 2 FAIL; Mockito nie mogło instrumentować EglBase z powodu brakującego legacy javax.microedition EGLContext w mockable Android JVM. Nie dodawano frameworku/dependency/stubów do produktu. Test GPU został oparty na rzeczywistych metodach close z syntetycznymi, odłączonymi zasobami i bez konstruktora EGL; zachowano liczniki, kolejność, root i quit.
- Dodatkowy RED reentrant StreamAudio: 1 FAIL, exit 1; przed odroczeniem eventu FGS dochodziło przed capturer cleanup.
- Pierwszy pełny Gradle: exit 1 podczas compileReleaseAndroidTestJavaWithJavac, zanim wykonano pełną pulę JVM. Nowy opcjonalny argument silnika usunął stary dwuargumentowy konstruktor z Java API; przywrócono przeciążenia @JvmOverloads dla silnika i StreamAudio. Nie zmieniono DeviceChecks ani jego asercji.
- focused-sdk-v5 i focused-sdk-final: po 17 PASS, exit 0. Końcowy focused-sdk-complete: 18 PASS, exit 0, obejmuje również awaryjną bramkę SDK mute.

Wszystkie te receipts, źródła nieudanych fixture i XML zachowano. Żadnego historycznego FAIL nie przepisano na PASS. Dawne raporty ACK/replacement/grant pozostają na swoich commitach i nie były modyfikowane.

## APK i pochodzenie artefaktów

APK zbudowano ponownie po zmianach Kotlin na końcowym 5a99904: SHA256 `4cd1e4a0cadc71c3bb5247c4ee15ef63592a404204fd7a630e419c96c49eccfa`, 99803955 B. Poprzedni APK miał cb43a815…; nie wykorzystano go jako aktualnego produktu.

**JNI nie wytworzono ponownie:** cargo rustc zakończył się z cache (0,43 s), natywny plik poprzedza to zadanie. Jego SHA256 `b8640b56deb3f796ed092c9ccea17cec30ec1cdf8b4cf124d07e7a301bdda6a8` odpowiada poprzedniemu buildowi, a źródła Rust/manifesty/locki/UI przed użyciem cache i po końcowym ABI fix są identyczne. Nowe audyty ponownie niezależnie stripują plik do `ec540893bb8ba5edd2bcd31ced630fc93cad15fc45ac253a547d3d2f01ce3c67` i porównują bajtowo z JNI w nowym APK. Zgodność jest potwierdzona, nie wywnioskowana wyłącznie z nazwy lub mtime.

Wszystkie cztery biblioteki są AArch64, każdy LOAD ma co najmniej 0x4000, DT_NEEDED jest domknięte. `zipalign -c -P 16 -v 4` exit 0. Sprawdzono sześć eksportów JNI, ANativeActivity_onCreate/android_main oraz 12 skompilowanych deskryptorów i flag static/instance. DeviceChecks.java ponownie kompiluje stare dwuargumentowe API silnika. Pakiet dev.flint, minSdk28/targetSdk35; APK unsigned, Rust dev/debug=0, wyłącznie walidacyjny — nie paczka produkcyjna.

Środowisko: Linux x86_64, istniejący kontener orbitchat-stage-e-p2:local, Rust1.98/Clang21/FFmpeg7.1.5; JDK17.0.17, Gradle8.11.1, SDK35, NDK27.2. DISABLE_TELEMETRY=1, headless/synthetic. Cargo target jest serializowany; Gradle działa niezależnie. Bez instalacji narzędzi, clean, manipulacji mtime, zmian trust/proxy lub capture gospodarza. Clippy stosuje domyślną politykę warnings, bez -D warnings. Scoped rustfmt nie oznacza globalnego formatowania całego repozytorium.

**NOT RUN:** Android runtime/emulator: rzeczywisty AudioRecord/RTP, FGS/while-in-use, MediaProjection/screen audio, Home/lock ≥5 min, OEM/Doze, recreation/kill/logout w rozmowie; natywny Windows. Pusta lista adb to kontrola dostępności, nie PASS runtime. AndroidTest APK zbudowano, instrumentation nie wykonano. Pozostałych 15 ignored Rust nie zaliczono do PASS po osobnym wykonaniu dwóch wybranych syntetycznych PCM.

## GitHub, publikacja i decyzja

Odczyt szczegółowej polityki `2026-10-19T13:55:43.614727+00:00` dotyczył nadal zdalnego b4d6c8f, przed publikacją. Reviews=[], requested users/teams=[], reviewDecision puste, PR open/unmerged, mergeable=true/CLEAN. Ten brak APPROVE nie jest dowodem określonej wymaganej liczby zatwierdzeń.

| Odczyt | Wynik | Exit |
|---|---|---:|
| REST PR / gh GraphQL reviews/checks | Dostępne | 0 |
| Stare hosted checks na b4d6c8f | GitGuardian SUCCESS, Graphite SKIPPED | 0 |
| Actions runs dla b4d6c8f | total_count=0 | 0 |
| branches/integration/protection | HTTP403 Resource not accessible by integration | 1 |
| rulesets?includes_parents=true / rules/branches/integration | HTTP403, funkcja niedostępna dla planu prywatnego repo | 1 / 1 |
| GraphQL repository.branchProtectionRules | FORBIDDEN, Resource not accessible by integration | 1 |

Pełna polityka approvals/checks: **UNKNOWN**. Nie obchodzono ograniczeń. Stare hosted checks nie są checks nowego 5a99904 ani późniejszego dokumentacyjnego HEAD. Lokalna regresja jest oddzielona od hosted CI; bieżący status po publikacji odczytano ponownie i podano w opisie #223/końcowym wyniku, bez przedstawiania tego raportu jako APPROVE.

Źródła opublikowano wyłącznie na istniejącej gałęzi #223, zwykłym fast-forward, z [skip ci]. Bez rebase/force push, merge, admin bypass, zmian zabezpieczeń, #224, integration, F, deploymentu lub release. Nie zlecano Actions dispatch/rerun. Opis #223 zaktualizowano do końcowej implementacji i wyników. Końcowy read-back potwierdza HEAD/bazę i treść opisu. Końcowy commit dokumentacyjny dodaje raport/evidence bez zmiany produktu.

[Nowe receipts, logi, XML i runnery](evidence/stage-e-exception-safe-teardown/evidence.zip). Archiwum jest jawnie ograniczone do danych zadania; nie zawiera cache, SDK, credentials ani binariów APK/JNI. Oryginalny probe jest bajtowo zachowany. Czasy i JSON Test Evidence pochodzą z headless-checks.py/task-report.py, bez przypisywania lokalnym wynikom autorytetu hosted CI.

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
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/android-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/android-devices.json",
      "reason": "Empty list; Android runtime NOT RUN."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-teardown-fix/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/compiled-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-teardown-fix/check-apk.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39...HEAD\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\", \"--tests\", \"dev.flint.VideoEngineCleanupTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-complete.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\", \"--tests\", \"dev.flint.VideoEngineCleanupTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-v1.json",
      "reason": "5 PASS / 3 fixture FAIL: null Mockito matcher for Kotlin nonnull removeSink."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-v2.json",
      "reason": "10 PASS / 1 fixture FAIL: missing matcher for default PublishListener."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-v3.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\", \"--tests\", \"dev.flint.VideoEngineCleanupTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-v4.json",
      "reason": "14 PASS / 2 fixture FAIL: missing legacy EGLContext prevents Mockito EglBase instrumentation; final tests retain real close methods/count/order with detached synthetic resources."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest\", \"--tests\", \"dev.flint.VideoEngineCleanupTest\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/focused-sdk-v5.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/full-gradle-java-abi.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/full-gradle.json",
      "reason": "Java AndroidTest compilation FAIL before full JVM run: optional constructor argument removed Java 2-argument overload. Restored @JvmOverloads; separate final run PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-teardown-fix/historical.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.FinalIntegrationReviewProbe\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/green-original-sdk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/jni-arm64-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"/workspace/work/stage-e-teardown-fix/pr-evidence-event.json\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/pr-evidence-format.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-teardown-fix/historical.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.FinalIntegrationReviewProbe.disconnectFailureMustStillReleaseDetachedRoom\", \"--tests\", \"dev.flint.FinalIntegrationReviewProbe.unpublishFailureMustStillDisableStreamAudioAdm\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/red-original-sdk.json",
      "reason": "2 expected product FAIL on original b4d6c8f; original assertions unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.SdkTeardownTest.reentrantDisconnectDuringStreamCloseWaitsUntilAllStreamCleanupWasAttempted\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/red-reentrant-stream.json",
      "reason": "1 product FAIL in initial fix: synchronous RoomEvent finishes FGS before remaining StreamAudio cleanup."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--exit-code\", \"b5a55482777c347c10423ac7c8cfcaecde836cb0\", \"HEAD\", \"--\", \"screenshare\", \":!screenshare/android/platform\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/rust-inputs-final-unchanged.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--exit-code\", \"b4d6c8f22a95e7169d342fab9eb93c9e22e093fa\", \"--\", \"screenshare/src\", \"screenshare/android/src\", \"screenshare/ui\", \"screenshare/android/ui\", \"screenshare/android/preview\", \"screenshare/Cargo.toml\", \"screenshare/Cargo.lock\", \"screenshare/android/Cargo.toml\", \"screenshare/android/Cargo.lock\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/rust-source-unchanged.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-teardown-fix/check-format.py\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/scoped-format.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64; local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless and synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-exception-safe-teardown/evidence.zip :: evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Native Windows workspace and packaging — NOT RUN",
      "environment": "Native Windows runner unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No native Windows runner."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Android FGS/while-in-use/RTP/AudioRecord/MediaProjection; Home/lock >=5min; OEM/Doze/recreation/process kill/logout",
      "environment": "No Android device/emulator",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "adb devices list empty."
    }
  ],
  "limitations": [
    "All entries self-reported/local-process; no hosted Actions execution or formal APPROVE.",
    "All RED and fixture/build failures retained; final complete suites PASS.",
    "17 workspace ignored; two selected synthetic PCM separately PASS; remaining 15 NOT RUN.",
    "Android runtime and native Windows NOT RUN.",
    "Opaque partial native release cannot be physically confirmed after SDK exception; no blind destructive retry.",
    "APK rebuilt for Kotlin; native JNI cache reused only with byte/input equivalence and fresh ELF/ZIP/ABI audit.",
    "Rust/Slint inputs unchanged between initial implementation and final Java ABI commit.",
    "GitHub policy UNKNOWN after REST403 and GraphQL FORBIDDEN."
  ]
}
```

- **TECHNICAL FIX: PASS** — kontrakt aplikacji i wszystkie wymagane lokalne regresje GREEN, z jawnymi stanami niepewnymi SDK.
- **READY FOR INDEPENDENT REVIEW: YES** — wymagany nowy przegląd tego SHA; bez self-APPROVE.
- **MERGE GATES: UNKNOWN** — niedostępna pełna polityka; wymaganej liczby zatwierdzeń nie zgadywano.
- **READY FOR MERGE: NO** — nowy kod wymaga niezależnego review i ustalenia formalnych bramek.
- **READY FOR RELEASE: NO** — Android runtime i Windows NOT RUN; unsigned artefakt walidacyjny.
