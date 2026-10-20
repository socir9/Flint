# OrbitChat / Flint — Stage E P2-02: własność i dispose screen-audio tracka

Data: 19 października 2026; receipts i API w UTC. Nowe procesy lokalne, headless i media syntetyczne. Zakres ograniczono do jednego ręcznie tworzonego LocalAudioTrack, jego disposal oraz granicy Room/FGS potrzebnej do utrzymania RTCThreadToken. Nie wykonywano kolejnego ogólnego audytu.

**TECHNICAL FIX: PASS. READY FOR INDEPENDENT REVIEW: YES.** Dwa oryginalne RED są GREEN w zwykłej puli JVM. To kontrakt odpowiedzialności aplikacji i bezpiecznych prób, nie potwierdzenie fizycznego zwolnienia po dowolnym wyjątku SDK. Ten automatyczny wynik nie jest formalnym APPROVE innej uprawnionej osoby.

## Zamrożenie i zakres

| Rola | SHA |
|---|---|
| Świeżo odczytany stary HEAD #223 | `7aba62ce9ea53784a63db62b189dde3693264325` |
| Poprzedni commit produktu | `5a99904ae0a1ed95a152baf1a1f5ab822c211cff` |
| Końcowy kod poprawki + trwałe testy | `084996ae296e25b4bc124e446070b0a4b643c127` |
| Pierwszy commit disposal/lifetime | `ba7dfb9633182825a192f6d835d860fc0d02c0c5` |
| integration, REST i origin/integration | `30941683d3c74e82e240b1f23ed0c6c35d552f39` |
| Oryginalny raport i probes P2-02 | `0a022f487b55c95b74a3ee8f1af024fef61984c9` |

Przeczytano root/screenshare/android AGENTS.md, CONTRIBUTING/Test Evidence oraz istniejące raporty P2-01 i [review P2-02](https://github.com/socir9/OrbitChat/blob/0a022f487b55c95b74a3ee8f1af024fef61984c9/screenshare/docs/STAGE_E_EXCEPTION_SAFETY_FINAL_REVIEW.md). Ich wyniki historyczne pozostają niezmienione. Zmiany produktu obejmują wyłącznie StreamAudio.kt, RealtimeBridge.kt i CallSession.kt; dodano StreamAudioDisposalTest.kt. Brak zmian Rust, Slint, manifestów/locków, zależności SDK, workflowów i wcześniejszych plików 84 testów. Dokumentacja/evidence są osobnym końcowym commitem, bez zmiany testowanego produktu.

## Root cause i wymagane RED

Ręczne createAudioTrack("screen-playback",...) tworzy zasób spoza defaultAudioTrack. LiveKit 2.29.0 `unpublishTrack(output, true)` usuwa publikację, anuluje jej job, usuwa sender i wykonuje stopOnUnpublish. Nie wywołuje dispose. Późniejszy LocalParticipant.cleanup iteruje publikacje/republishes/default tracks; output usuniętego z publikacji już nie znajduje. Gdy publish zwróci false albo rzuci przed rejestracją, SDK unpublish jest no-op. W obu wariantach aplikacja traciła właściciela próby zwolnienia.

Na niezmienionym 7aba62c uruchomiono niezmieniony ExceptionSafetyReviewProbe z 0a022f4, wybierając dokładnie:

- screenOutputMustBeDisposedAfterRealSdkUnpublishAndRoomCleanup
- neverPublishedOutputMustBeDisposedAfterRealSdkNoopUnpublish

**2 FAIL / exit 1**, obie asercje na dispose=0 zamiast dispose=1; bez błędów fixture. Źródło, log i XML zachowane. Ten sam fixture i oba ciała testów przeniesiono bajtowo do zwykłego StreamAudioDisposalTest (zmiana nazwy klasy i dodatkowe importy nie zmieniają asercji). Końcowe wykonanie nie używa external Gradle sourceSet. Receipt original-probes-preserved potwierdza identyczność porównanego fragmentu.

## Właściciel LocalAudioTrack i jedna próba

| Faza | Odpowiedzialność |
|---|---|
| Przed utworzeniem output | Brak zasobu do dispose. Closed blokuje start/admission. |
| Utworzony, publish jeszcze się nie zaczął | StreamAudio.track. Close odłącza go do jednego lokalnego planu. Check closed przed publish nie pozwala użyć odłączonego output. |
| Publish rozpoczęty | Publishing pod monitorem StreamAudio. Podczas suspend żadnego dispose ani Room.release. |
| Close w trakcie publish | Natychmiast closed, własny retired closedGain, odłączenie track/capturer, release capturera i ADM false. pendingOutput przejmuje jeden plan unpublish/dispose; completion/finally jest jego jedynym wykonawcą. |
| Publish success/false/throw/cancel oddał sterowanie | Finally zeruje publishing i wykonuje przejęty plan, jeśli close wygrało. W pozostałych przypadkach close po błędzie lub późniejsze close przejmuje zwykły plan. |
| Unpublish zakończone, output nie jest już zarejestrowany | Osobny nazwany krok stream.dispose wywołuje LocalAudioTrack.dispose dokładnie raz, bez retry. |
| Unpublish rzuciło po usunięciu z publikacji | Błąd nie pomija warunkowego stream.stop.fallback i oddzielnego bezpiecznego kroku dispose. SDK usuwa membership przed senderem/stop, więc brak membership sam nie wystarcza do zatrzymania starego sendera. |
| Unpublish rzuciło przed usunięciem; output nadal zarejestrowany | Aplikacja najpierw niezależnie próbuje stop starego output, ale nie niszczy nadal zarejestrowanej publikacji. Diagnostyka stream.dispose oznacza niepewne przekazanie odpowiedzialności do SDK Room cleanup; rzeczywisty cleanup może wykonać jedno dispose po bezpiecznym wycofaniu publikacji. |
| SDK już zwolniło native handle | Publiczny isDisposed pozwala pominąć ponowne wywołanie app-level dispose. Sam SDK ponownie sprawdza handle na RTC executorze. |
| Dispose rzuciło | Jedna zużyta próba; żadnego ślepego ponowienia. Stan fizyczny pozostaje niepewny, pozostały teardown trwa. |

Closed jest jednokierunkowe. Pending plan jest usuwany z pola przed wykonaniem; SdkCleanup usuwa lambdy po próbach. closing i finishingOutput zapobiegają reentrant signal w połowie SDK call. Kolejny close/End nie odnawia budżetu. Wyjątki dispose są zachowane w cleanupErrors/diagnostyce stream.dispose, uncertain=true; start zachowuje pierwotny wyjątek i dołącza błędy własnego cleanup jako suppressed. Do Log/diagnostyki nie trafiają wiadomości SDK, tokeny ani zasoby.

Dodatkowy kontrolowany RED częściowej poprawki ba7dfb9 wykazał enabled=true po błędzie unpublish przed i po removal: **2 FAIL / exit 1**. Same dispose/handoff nie zatrzymywały aktywnego sendera, a ADM callback może być później użyty dla voice. Końcowy 084996a dodaje niezależny, warunkowy stream.stop.fallback (idempotentne, najwyżej dwie próby) przed dispose/handoff. Dwie dodatkowe trwałe regresje są GREEN. Zdrowe unpublish nie dostaje dodatkowego stop: pierwotne stop=1/0 i dispose=1 pozostają niezmienione. W handoff z błędem test wymaga stop=1 przed SDK cleanup oraz łącznie stop=2 po jego własnym stop; to dodatkowa wymagana próba, bez osłabiania asercji.

## RTCThreadToken, in-flight publish oraz Room/FGS

Sam dodany dispose w dotychczasowym finally byłby niewystarczający: Room.release zamyka CloseableManager/PeerConnectionFactoryManager, a RTCThreadTokenImpl deleguje isDisposed do tego managera. Track.dispose sprawdza token i handle również na executorze RTC. Po przedwczesnym Room.release późniejszy SDK dispose mógłby tylko wrócić bez zwolnienia uchwytu.

Dlatego StreamAudio udostępnia completion outputClosed/beforeRoomRelease. Sygnał oznacza koniec własnych bezpiecznych prób albo przekazanie wciąż zarejestrowanego zasobu do SDK; nie jest pomiarem fizycznego zwolnienia. Complete i jego callbacki wykonywane są **po wyjściu z monitora StreamAudio**. RealtimeBridge najpierw odłącza snapshot i zamyka PCM/capturer/ADM/renderery/sinki, potem kończy snapshot Room/engine dopiero po sygnale. Ten plan nie pobiera później nowego Room/gain/engine z pól Bridge.

CallSession przechwytuje stary owner/pending/service jak wcześniej. Osobny jednorazowy plan finish/nativeEnd jest uruchamiany po zakończeniu jego mediów. RealtimeBridge.retiringMedia wiąże opóźnione completion z dawnym UUID: jeśli Bridge.close już odłączyło id, późniejsze End dołącza do tej samej operacji. Zapobiega to wcześniejszemu finish przez drugą ścieżkę. W zdrowym przebiegu wpis jest usuwany po completion. CallClosed/End starego UUID nie zabiera nowego ownera.

Stop samego screen audio utrzymuje referencję w Bridge do powrotu z close. End/replacement z innego wątku nadal przejmuje ten sam StreamAudio i czeka na jego monitor zamiast ominąć kończący się disposal. Warunkowe usunięcie referencji pod Bridge nie usuwa zastępcy. Nie wprowadzono await pod monitorami.

```text
normalny End/replacement bez pending publish:
retire PCM → ADM/capturer/sinki → unpublish → dispose → Room → engine → finish(old)

End/replacement podczas publish:
retire PCM → zamknięty callback + capturer/ADM/sinki
→ oddanie publish (success/false/throw/cancel)
→ jeden unpublish/dispose + late ADM false
→ stary Room/engine → finish(old)
```

MicrophoneGain.retire nie został zmieniony. Screen-only stop używa własnego closedGain i pozostawia wspólny gain Room użyteczny dla późniejszego explicit unmute. Spóźniony microphone(true) na starym StreamAudio jest ignorowany. Stare completion dotyka wyłącznie captured Room. Java finish nadal sprawdza token na Main: nawet gdy ten sam obiekt Service przyjął nowy UUID, finish(old) nie zatrzymuje nowego FGS.

Graf blokad pozostaje Bridge → ownership → Lifecycle, oraz Bridge → StreamAudio → plan/SDK. Completion StreamAudio nie bierze Bridge pod monitorem StreamAudio. Snapshots późnego Room cleanup nie wymagają odczytu aktualnych pól Bridge. Native End pozostaje postowane na Main, bez synchronicznego powrotu do mutexów Rust. SdkCleanup ThreadLocal/RoomEvent dispatch i identity/epoch zachowano. LiveKit.create tworzy osobny komponent z overrides, więc stary captured factory/token/engine nie jest managerem nowego Room; współdzielony executor RTC serializuje operacje przez SDK.

W użytym publishTrackImpl native negotiate jest wykonywane przez withContext na RTC dispatcherze, a równoległy wariant przez coroutineScope z dziećmi. Po powrocie/cancellation tego suspend API nie pozostaje strukturalne dziecko native negotiate do zakończenia przez caller. Dispose korzysta z tego samego executora RTC i jego powtórnych guardów; serwerowy requestAddTrack operuje identyfikatorem, a wznowiona anulowana coroutine nie dochodzi do instalacji publikacji. To analiza rzeczywistego bytecode zależności uzupełniająca kontrolowane testy, nie sama flaga inPublish z fixture.

Korzystamy wyłącznie z SDK LocalAudioTrack.dispose i jego dispatch/guardów. Nie zwalniamy raw native pointer ani nie zastępujemy RTCThreadToken. Nowe testy wykonują rzeczywiste LocalAudioTrack/Track.dispose i executor SDK, a na ostatniej granicy native używają kontrolowanego WebRTC AudioTrack. Sprawdzają wątek LK_RTC_THREAD, przejście native isDisposed, publikacje i żywy token; nie są wykonaniem JNI/AudioRecord na telefonie.

## Stany niepewne i ograniczenia

- Jeżeli publish nie wróci nawet po anulowaniu, nie wykonujemy niebezpiecznego dispose pod aktywnym SDK. Callback PCM jest trwale zamknięty, capturer release i ADM false podjęte, ale pending plan, stary Room/token i jego FGS są zatrzymane do oddania sterowania. Nie ma bezpiecznej ogólnej operacji wymuszenia końca takiego SDK. Może to zatrzymać FGS/zasoby; **nie deklarujemy fizycznego release ani ograniczonego czasu zakończenia w tym przypadku**. Jest to świadoma kwarantanna lifetime, bez nieograniczonych retry. Test utrzymuje zawieszenie mimo cancel, wymaga braku dispose/Room release/finish i PCM=0, po czym oddaje sterowanie kontrolowanym błędem, by sprawdzić końcowe cleanup.
- Jeżeli unpublish pozostawi publikację w SDK albo odczyt membership jest niepewny, app-level dispose nie jest bezpieczne. Room cleanup pozostaje fallbackiem. Jeżeli również ono zawiedzie, stan jest niepewny; nie raportujemy fizycznego zwolnienia. Przy samym stop screen audio odpowiedzialność SDK może pozostać do końca Room. Jeśli również fallback stop zawiedzie albo publiczny SDK setter nie zdoła zatrzymać sendera, nie potwierdzamy jego fizycznego wyłączenia; zamknięty callback i ADM to oddzielne dostępne bramki, a Room teardown pozostaje fallbackiem.
- Po niejednoznacznym native dispose nie próbujemy ponownie. Testy wstrzykują zarówno błąd przed, jak i po kontrolowanej zmianie native state; oba muszą pozostawić jedną próbę i pełny capturer/ADM cleanup.
- Token zamknięty wcześniej przez zewnętrzny teardown jest diagnostykowany; nie omijamy SDK guardów, by wymusić native release.
- SDK może samodzielnie kończyć zasoby; jego publiczne guards na executorze RTC pozostają ochroną native handle. Nie deklarujemy uniwersalnego dowodu wszystkich wewnętrznych wyścigów SDK/OS ani skutków fatalnego VM Error/process kill.

## Trwałe regresje i pełny zestaw

Dodano **24 unikalne JVM**, łącznie **108 = 84 + 24**, 10 klas. Nie sumujemy powtórzeń focused/full. Poprzednie 84 pliki i asercje pozostają niezmienione. Zwykły sourceSet zawiera oba oryginalne testy z rzeczywistymi LocalParticipant.unpublishTrack/cleanup, a dodatkowy fixture wykonuje także rzeczywiste LocalAudioTrack/Track.dispose i executor SDK, z kontrolowaną ostatnią granicą native.

Pokryto: healthy publish i screen-only stop; never-published; false/throw; close przed publish; late success/false/exception; cancellation; dwa concurrent close i completion worker; End; Bridge.close następnie End; replacement; unpublish fail przed i po removal; dispose fail przed/po kontrolowanym native state change; reentrant close i RoomEvent; już SDK-disposed track; nieoddający sterowania publish; zamknięty token; ten sam rebound FGS; concurrent screen stop i End.

Asercje sprawdzają stop/unpublish/dispose, natywny release boundary=1, native isDisposed oraz RTCThreadToken, puste publikacje po cleanup, capturer release=1, dokładne ADM true/false dla danego harmonogramu, PCM=0 po close oraz działający wspólny gain po screen-only stop. W realnym teście dwóch wątków End jest rzeczywiście BLOCKED na monitorze StreamAudio, z identityHashCode sprawdzonym przez ThreadMXBean; Room i finish jeszcze nie mogły się wykonać. Następnie jeden dispose poprzedza Room i FGS. Testy nie używają losowych sleep.

Istniejące stress zachowano: 1000 ACK (4×250, realne dwa wątki/BLOCKED/tożsamość ownership, finish(old)=1000, finish(new)=500, 1500 completed/cancelled deferred, pending=0); 100 media schedules (Main/worker 50/50, replacement/close 50/50, old cleanup=100, Java finish(old) entries=150, OS stop doubles=100, finish(new)=50, pending=0); 40 fault schedules (20 Main/20 JVM worker modelujący JNI, stare Room/engine próby przed właściwym finish). Nie są to pomiary Android IPC/RTP na urządzeniu.

Przechodzą także stare gwarancje RoomEvent identity/epoch, timeout 4999/5000 ms, MediaJoin admission/cancel, default muted/explicit unmute, privacy epoch/reconnect bez automatycznego odciszenia, MicrophoneGain.retire, niezależne camera/screen/audio, Activity recreation i CallSession ownership. Nie wprowadzono zmian w ich implementacji poza konieczną granicą zakończenia przechwyconych mediów.

| Nowe wykonanie | Wynik | Exit |
|---|---|---:|
| Oryginalne probes na starym 7aba62c | 2 FAIL, dispose=0 | 1 |
| Częściowa poprawka ba7dfb9: unpublish nie zatrzymuje output | 2 FAIL, native enabled=true | 1 |
| Końcowy focused disposal | 24 PASS / 0 FAIL / 0 skipped | 0 |
| Pełny JVM + AndroidTest APK + lintVitalRelease, --rerun-tasks | 108 PASS / 0 FAIL / 0 skipped; 55 tasks wykonanych | 0 |
| Zachowane ACK / media / fault schedules | 1000 / 100 / 40, pełne asercje | 0 |
| Rust workspace lib/bins/tests, synthetic-media-tests | 368 PASS / 0 FAIL / 17 ignored, 33 harnesses | 0 |
| Wybrane ignored synthetic PCM, osobno | 2 PASS; pozostałe 15 NOT RUN | 0 |
| Android Slint preview / layout stron i touch | 16 PASS w 7 harnessach; 20 renderów stron, 4 rozmiary | 0 / 0 |
| Clippy Linux / Android ARM64 | Domyślne warnings, bez -D warnings | 0 / 0 |
| ARM64 check / JNI cargo rustc link | Bieżące niezmienione wejścia Rust | 0 / 0 |
| Gradle assembleRelease / compiled JNI / APK audit | Nowy APK, 12 deskryptorów, 6 JNI exports + 2 entrypoints; 4 ELF/ZIP 16 KiB | 0 / 0 / 0 |
| Scoped rustfmt / diff --check / final Rust input equality | Brak nowego długu/whitespace; wejścia identyczne | 0 / 0 / 0 |
| adb devices -l | Lista pusta; kontrola dostępności, nie runtime | 0 |
| Android runtime / natywny Windows | NOT RUN | — |

Focused candidate: 18 PASS (2 oryginalne +16 poprzednich SDK faults), następnie 19, 21, 22 i końcowe 24 PASS. Pierwszy pełny 106 na ba7dfb9 był GREEN; końcowy pełny zestaw zawiera 108. Końcowy pełny Gradle wykonał wszystkie 55 actionable tasks z --rerun-tasks, bez external init script i bez filtra testów. Wszystkie te procesy mają exit 0. Oryginalny stary RED ma exit 1 i pozostaje zachowany. Nie wyłączono, nie osłabiono ani nie odwrócono asercji.

Pomocnicze porównanie fragmentu pierwotnego probe początkowo objęło dodatkową pustą linię oddzielającą nowy member i zakończyło się exit 1. Poprawiono wyłącznie granicę porównania do końca ostatniej pierwotnej linii testu, z exit 0; fixture i ciała obu testów są identyczne. Nie był to błąd produktu ani testów JVM. Szczegóły w workflow-notes, bez przepisywania historii wyników.

Rust workspace uruchomiono równolegle podczas finalizacji Kotlin/testów. Rust, Slint i manifesty/locki są bajtowo niezmienione od 7aba62c do 084996a; receipt rust-inputs-final-unchanged-v2 potwierdza finalne wejścia. Końcowe Gradle/JVM/JNI deskryptory/APK dotyczą 084996a. Wyników z historycznych raportów 5a99904/7aba62c nie zastąpiono nowymi etykietami: tabela zawiera nowe procesy tego zadania. Wszystkie receipts zachowują komendy, UTC, process exit i źródło local-process.

Środowisko: Linux x86_64, istniejący orbitchat-stage-e-p2:local, Rust1.98/Clang21/FFmpeg, JDK17.0.17/Gradle8.11.1/SDK35/NDK27.2, serializowany persistent Cargo cache, DISABLE_TELEMETRY=1, headless/synthetic. Bez instalowania narzędzi, czyszczenia cache, zmiany trust/proxy czy host capture. Clippy to istniejąca polityka warnings, nie -D warnings. Scoped rustfmt odróżnia odziedziczony dług formatowania od nowych zmian; nie oznacza globalnego fmt PASS.

## Bieżący APK i ABI

Nowe linkowanie JNI podczas zadania. Nie zmieniano mtime dla cache hit. APK jest nowym pakowaniem bieżącego Kotlin 084996a; nie użyto starego APK jako dowodu produktu.

- APK SHA256 `1492c00f026f1931079e2a4687b4d11f5e8e046c38befc04cf2ea23c8827d1d5`, 99803955 B.
- JNI SHA256 `b8640b56deb3f796ed092c9ccea17cec30ec1cdf8b4cf124d07e7a301bdda6a8`.
- Niezależnie stripowany JNI `ec540893bb8ba5edd2bcd31ced630fc93cad15fc45ac253a547d3d2f01ce3c67`; bajtowo identyczny z libflint_android.so wyjętym z tego APK.

Wszystkie cztery ELF AArch64, wszystkie LOAD align ≥0x4000, domknięte DT_NEEDED; `zipalign -c -P 16 -v 4` exit 0. Zweryfikowano 12 deskryptorów i static/instance flags, 6 eksportów JNI oraz ANativeActivity_onCreate/android_main. dev.flint, minSdk28/targetSdk35; unsigned APK i Rust dev/debug=0 służą walidacji, nie są produkcyjnym release.

**NOT RUN:** rzeczywisty Android/emulator — FGS/while-in-use, RTP/AudioRecord, MediaProjection, Home/blokada ≥5 min, OEM/Doze/recreation/kill/logout w rozmowie; natywny Windows. adb devices -l zwróciło pustą listę: exit 0 dotyczy wyłącznie kontroli dostępności. Budowa AndroidTest APK nie uruchamia instrumentation. Z 17 ignored Rust dwa syntetyczne PCM sprawdzono osobno; 15 pozostałych pozostaje NOT RUN.

## GitHub i publikacja

Odczyt przed publikacją `2026-10-19T18:57:40.056587+00:00`: stary źródłowy HEAD nadal 7aba62c, baza 30941683/integration, open/unmerged, draft=false, mergeable=true/CLEAN; reviews=[], requested users/teams=[], reviewDecision puste. Dostępne zapytania REST/GraphQL zakończyły się exit 0. Hosted checks tego starego SHA: GitGuardian Security Checks SUCCESS, Graphite / AI Reviews SKIPPED. Actions runs starego HEAD: 0. To nie są hosted checks nowego lokalnego 084996a.

Pełna polityka approvals/required checks pozostaje UNKNOWN. Nie powtarzano niedostępnych zapytań: ostatni odczyt protection/rulesets miał HTTP403 w poprzednim review (0a022f4); nie jest to nowy odczyt polityki w tym zadaniu. Uprawniony maintainer musi potwierdzić efektywne reguły integration/organizacji, wymagane approvals/CODEOWNERS i konteksty/machine-evidence dla opublikowanego nowego HEAD. Nie zgadujemy liczby zatwierdzeń. Puste reviews i CLEAN nie oznaczają spełnienia formalnych bramek. Bieżące hosted statusy nowego HEAD oraz brak Actions są sprawdzane ponownie po publikacji i podane w opisie #223/końcowym read-back.

Publikacja wyłącznie na istniejącym `fix/android-stage-e-background-call` / #223, zwykłym fast-forward po ponownym odczycie starego HEAD. Historia bez rebase/force push, baza integration. Opis PR aktualizowany do finalnego produktu i nowych lokalnych dowodów. Nowy raport/evidence nie zmienia dawnych raportów P2-01/P2-02. Zdalne SHA i treść opisu są ponownie odczytywane po publikacji.

Brak merge, deploymentu, release, GitHub Actions dispatch/rerun i zmian #224. Nie zmieniono ochrony, required checks ani ustawień repo i nie użyto admin bypass. Commity mają [skip ci]. Nie wysłano review/APPROVE; lokalny GREEN nie stanowi hosted machine-evidence ani zatwierdzenia innego uprawnionego recenzenta.

[Nowe receipts, XML, logi, runnery, bytecode SDK i źródła oryginalnych probes](evidence/stage-e-screen-audio-track-disposal/evidence.zip). Archiwum obejmuje jawną listę danych zadania; bez credentials, cache, SDK jars i binariów APK/JNI.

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
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/android-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/android-devices.json",
      "reason": "Empty list; Android runtime NOT RUN."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-track-disposal-fix/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/compiled-jni-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-track-disposal-fix/check-jni-descriptors.py\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/compiled-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-track-disposal-fix/check-apk-final.py\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/current-apk-audit-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-track-disposal-fix/check-apk.py\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39\", \"HEAD\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/diff-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39\", \"HEAD\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/focused-disposal-complete-v1.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/focused-disposal-complete.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/focused-disposal-final-24.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/focused-disposal-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest\", \"--tests\", \"dev.flint.SdkTeardownTest\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/focused-disposal-first.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/full-gradle-jvm-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\", \"--rerun-tasks\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/full-gradle-jvm.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/gradle-apk-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/jni-arm64-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"--init-script\", \"/workspace/work/stage-e-track-disposal-fix/original.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.ExceptionSafetyReviewProbe.screenOutputMustBeDisposedAfterRealSdkUnpublishAndRoomCleanup\", \"--tests\", \"dev.flint.ExceptionSafetyReviewProbe.neverPublishedOutputMustBeDisposedAfterRealSdkNoopUnpublish\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/red-original-dispose.json",
      "reason": "2 expected product RED on unchanged 7aba62c: missing dispose; original assertions retained."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.StreamAudioDisposalTest.unpublishBeforeRemovalFailureStillStopsSdkOwnedOutput\", \"--tests\", \"dev.flint.StreamAudioDisposalTest.unpublishAfterRemovalFailureStopsSenderBeforeDisposingOwnHandle\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/red-unpublish-stop.json",
      "reason": "2 expected product RED on partial ba7dfb9: output remains enabled after unpublish failure; fixed in 084996a."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/report-diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"/workspace/work/stage-e-track-disposal-fix/report-event.json\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/report-structure.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--exit-code\", \"7aba62ce9ea53784a63db62b189dde3693264325\", \"HEAD\", \"--\", \"screenshare\", \":(exclude)screenshare/android/platform\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/rust-inputs-final-unchanged-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--exit-code\", \"7aba62ce9ea53784a63db62b189dde3693264325\", \"HEAD\", \"--\", \"screenshare\", \":(exclude)screenshare/android/platform\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/rust-inputs-final-unchanged.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-track-disposal-fix/check-format.py\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/scoped-rustfmt.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64, local-process; Rust1.98/JDK17/Gradle8.11.1/SDK35/NDK27.2; headless/synthetic",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/stage-e-screen-audio-track-disposal/evidence.zip :: evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Native Windows workspace/packaging — NOT RUN",
      "environment": "No native Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No native Windows runner."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Android FGS/while-in-use/RTP/AudioRecord/MediaProjection; Home/lock >=5min; OEM/Doze/recreation/kill/logout",
      "environment": "No Android device/emulator",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "adb devices list empty; instrumentation APK build is not execution."
    }
  ],
  "limitations": [
    "All entries self-reported/local-process, no Actions execution or formal APPROVE.",
    "108 unique JVM =84 unchanged +24 new; focused repeats not counted again.",
    "17 workspace ignored; two selected synthetic PCM separately PASS, remaining15 NOT RUN.",
    "Uncooperative never-returning publish keeps old Room/token/FGS; PCM closed, physical release/time bound not claimed.",
    "Still-published output transfers responsibility to SDK cleanup; failed/partial native disposal remains uncertain with no blind retry.",
    "Android runtime/native Windows NOT RUN.",
    "Rust/Slint inputs unchanged during final Kotlin work; final JVM/APK tied to 084996a.",
    "Full GitHub approvals/required checks policy UNKNOWN."
  ]
}
```

## Decyzja

- **TECHNICAL FIX: PASS** — oba pierwotne RED i 24 trwałe nowe testy GREEN; zdrowa własność disposal i granica RTCToken/Room/FGS potwierdzone. Nie oznacza fizycznego release po niejednoznacznym SDK wyjątku lub niekończącym się publish.
- **READY FOR INDEPENDENT REVIEW: YES** — kod, reprodukcje i pełne nowe wyniki gotowe do oceny innej osoby.
- **MERGE GATES: UNKNOWN** — pełna efektywna polityka nie jest dostępna; lokalne wyniki nie zastępują formalnych approvals/checks.
- **READY FOR MERGE: NO** — potrzebne niezależne review poprawki i potwierdzenie formalnych bramek przez uprawnionego maintainera.
- **READY FOR RELEASE: NO** — także brak runtime/device/native Windows acceptance i produkcyjnej paczki.
