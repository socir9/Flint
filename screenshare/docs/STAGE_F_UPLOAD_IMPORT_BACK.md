# Etap F — upload, własność importów i Android Back

Raport po polsku. Baza: `integration` **14a5b5a46886976b5ee0e4697225d6ee0758ccfb**. Osobna gałąź `fix/stage-f-upload-import-back`. PR: [#224](https://github.com/socir9/OrbitChat/pull/224). Bez merge, wydania, deploymentu, zmian backendu i kontraktów HTTP/realtime.

| ID | Priorytet | Status | Testy | PR | Pozostałe ryzyko |
|---|---|---|---|---|---|
| OC-11 | P2 | **ALREADY FIXED — verified by regression tests** dla deadline; dodatkowo naprawiono niepewne ponowienie complete | Rzeczywiste HTTP loopback, czas transportu przesuwany o 1/31/299/301 s, 401, reset po POST, 504, cancel/logout, inne konto, pending, multipart/resume | ten PR | 300 s dotyczy nagłówków pojedynczego żądania; patrz poniżej |
| OC-13 | P2 | IMPLEMENTED, JVM/adapter verified; review i natywna akceptacja oczekują | Strumieniowy import, błędy, restart, referencje, dzienniki, izolacja kont i filesystem | ten PR | SAF dostawcy, pełny APK/RSS i crash na urządzeniu NOT RUN |
| OC-15 | P3 | IMPLEMENTED, mobile Slint verified; review i natywna akceptacja oczekują | Właściwości i renderowanie rzeczywistego UI, rzeczywisty przycisk Add friend, kolejność warstw, draft/call | ten PR | Hardware Back i gest Androida NOT RUN |

## OC-11: rzeczywista ścieżka i deadline

Nie zmieniano konfiguracji timeoutów bez potrzeby. Istniejący routing przechodzi test przekraczający dawny limit 30 s. Test używa prawdziwego reqwest/HTTP i pętli zwrotnej, a nie mocka metody API. Czas Tokio jest zatrzymywany dopiero po otrzymaniu POST przez serwer; przesunięcie zegara sprawdza rzeczywisty timer transportu. Serwer pozostaje za kontrolowaną bramką. Po przywróceniu zegara zwalniana jest odpowiedź. Nie korzystano z produkcyjnego API.

| Krok | Klient i ograniczenia |
|---|---|
| Hash pliku | Strumieniowo 64 KiB; sprawdzenie zmiany pliku; cancellation i epoch |
| `uploads/prepare` | `http`: connect 10 s, request 30 s, nagłówki 30 s; brak ponowienia niepewnego prepare |
| POST storage | `file_http`: connect 10 s, brak globalnego request timeout; idle 30 s od ostatniego postępu; kontrola storage origin |
| `uploads/{id}/complete` | `file_http`: connect 10 s; brak globalnego request timeout; `open_response_range` 300 s na `send()`/nagłówki |
| Body JSON complete | Limit 4 MiB; 30 s bezczynności na kolejny fragment; osobny od nagłówków, nie skraca oczekiwania na complete do 30 s |
| Verification | Do 60 iteracji: stan ready/rejected/deleted, przerwa 1 s, authenticated GET `uploads/{id}` przez zwykły `http` (30 s każde żądanie); potem `scan_pending` |
| 401 | Jedno ponowienie po jawnym odrzuceniu autoryzacji; single-flight refresh przez `http`; complete nadal przez `file_http` i z 300 s |
| Semafory HTTP | Dwie pule, pliki nie zabierają zwykłych slotów. Oczekiwanie na slot nie ma osobnego deadline; jest anulowalne przez sesję |
| Cancel/logout | Zewnętrzny select `resume_upload`, token operacji, token sesji, scoped epoch; stara operacja nie przechodzi na nową sesję |

Nie jest to 300 s na całą operację: osobne są kolejka, refresh, body i polling. Polling nie ma wspólnego bezwzględnego zegara 60 s; jego czas obejmuje także kolejne GET. Transfer dużego pliku zachowuje idle deadline zamiast limitu całkowitego czasu. Multipart zachowuje istniejący kontrakt v2, nonce, potwierdzone części, hash i account-specific journal.

Odrębny, odtworzony błąd: po 504/cancellation wcześniejszego complete, jawne ponowienie `UploadAttempt` ponownie wykonywało POST. Pole `complete_started` jest ustawiane przed wysłaniem. Następna próba odczytuje znany upload przez GET i kontynuuje polling; nie powtarza complete, storage ani prepare. Niepewny pending pozostaje do sprawdzenia/discard zamiast niebezpiecznego POST. Stan jest wewnętrzny, nieserializowany; małe transfery nadal wymagają ponownego wyboru po restarcie zgodnie z dotychczasowym kontraktem. Jawny 401 przed mutacją nadal może być obsłużony istniejącym bezpiecznym retry. Idempotentne operacje multipart z nonce nie zostały przebudowane.

## OC-13: właściciele kopii

`ImportStore` jest procesowym magazynem prywatnych kopii. Nie przechowuje URI SAF i nie usuwa oryginału użytkownika. Własność wynika z referencji lub poprawnego dziennika, nigdy z samego TTL.

1. SAF jest źródłem tylko do odczytu. Bufor kopiowania i SHA-256 ma 64 KiB.
2. Nowy UUID ma `.staging` i ochronę aktywnej operacji. Błąd odczytu/zapisu, odmowa, anulowanie lub zmiana sesji uruchamia cleanup w `finally`.
3. Gotowy plik jest przemianowywany atomowo; prywatne metadata `.ownership` (wersja, konto, nazwa, bajty, SHA-256) publikowane są atomowo. Wewnętrzni czytelnicy otrzymują ścieżkę po pełnym commit. Restart pomiędzy tymi krokami jest obsługiwany przez reconciliation.
4. Odbiór pickera staje się `Arc<ImportLease>` w `Attachment`. Draft, kolejka, aktywny send i retry współdzielą tę referencję. Usunięcie draftu nie usuwa źródła trwającego transferu.
5. Reset sesji usuwa cały timer pickera: samo `stop()` zachowuje callback i nieodebrany wynik z referencją do pliku. Regresja RED wykazała dwie referencje po resecie zamiast jednej. Nowy reset niszczy receiver, a spóźniony wynik jest zwalniany. Odczyt root i release używają statycznego managera, także w przerwie pomiędzy Activity.

   Ostatni drop zleca release/cleanup na pojedynczym executorze Java poza UI. JNI używa referencji do klasy, dzięki czemu release działa także po zniszczeniu Activity; nie trzyma jej procesowo przy życiu.
6. Po restarcie nie istnieją drafty ani aktywne wątki poprzedniego procesu. Plik może być nadal potrzebny dla istniejącego dziennika v2: konto, filename, rozmiar i SHA muszą się zgadzać. Taki plik pozostaje. Poprawne resume nadal wymaga ponownego wyboru zgodnie z istniejącą funkcją transferów. Po sukcesie/discard znika journal, a kolejny cleanup usuwa również poprzednią kopię.
7. Starsze importy bez metadata są rozpoznawane po strumieniowym SHA i dzienniku. Dotychczasowe ustawienia dźwięku także są jawnym trwałym właścicielem, aby migracja nie usunęła wybranego dźwięku. Nowy wybór dźwięku trafia do jednego z trzech trwałych slotów ustawień, a import jest zwalniany. Zdjęcie profilu ma referencję do czasu istniejącego zapisu w profilu konta.
8. Logout unieważnia generację pickera i czyści nieodebrane handoff; aktywna referencja i uzasadniony journal nadal chronią źródło. Nowe konto nie może odebrać starego importu. Account invalidation nie czeka na skan filesystem na UI.

Ścieżki usuwania są ograniczone do UUID bezpośrednio pod kanonicznym `imports/`. Root-symlink jest odrzucany; walk nie podąża za linkami. Nazwy są sanitizowane, metadata ma limit, pliki metadata używają CREATE_NEW/NOFOLLOW i atomic move. Nie wykonuje się kasowania całego root. Aktualny stan referencji jest sprawdzany w tej samej sekcji synchronizacji co cleanup. Model zakłada prywatny sandbox Androida bez obcego procesu mającego możliwość równoczesnego przepisywania katalogów tej aplikacji.

`importStats` udostępnia liczbę katalogów, bajty (łącznie z metadata), zwolnione bajty i czas cleanup; po skutecznym przebiegu osierocone pliki/bajty wynoszą zero. Błąd usunięcia jest błędem, nie fałszywym zerem. Błąd praw dostępu albo miejsca jest przekazywany do UI. Nie udaje się natywnego ENOSPC: test zapisuje część danych i wstrzykuje błąd sink, aby nie zapełniać środowiska.

Testy obejmują mały i 128 MiB import, częściowy błąd, odmowę SAF adaptera, brak miejsca, anulowanie pickera/importu, usunięcie draftu, success/failure/cancel uploadu, restart staging/draft/transfer, ponowny wybór i resume, logout/zmianę konta także podczas kopiowania, traversal, symlink root/katalogu/pliku, cleanup podczas aktywnej operacji i idempotencję. Odrębnie testowany jest rzeczywisty parser bounded JSON journal/settings oraz release dopiero po ostatniej referencji Rust. Przy nieuzasadnionej własności sprawdzana jest również rzeczywista liczba wpisów katalogu = 0.

## OC-15: dokładnie jedna warstwa

Handler w małym module `mobile_back.rs` zachowuje jeden łańcuch else-if. Priorytet odpowiada stosowi widocznych komponentów: login/register, incoming, modalne media, theme, profile account/color/public profile, Add friend, Friend requests, okno call, call fullscreen, drawer, emoji, inline media, reply, strona, background. Prawdziwe zaproszenie do call wymaga jawnej odpowiedzi i nie odsłania niższej warstwy przez Back.

Friend requests jest zamykane zmianą właściwości. Nie ma przejścia strony, wywołania backendu zaproszeń, kończenia call ani utraty draftu/reply. Add friend pozostaje przed requests, zgodnie z renderowaniem. Test odrysowuje prawdziwy AppWindow przed/po zamknięciu; klika rzeczywisty przycisk Add friend, a nie jego kopię w fixture. Pozostałe asercje sprawdzają właściwości i pojedynczą akcję, nie tylko liczbę wywołanych callbacków.

Istniejące `onBackPressed` i systemowy `OnBackInvokedDispatcher` wywołują ten sam native Back; manifest ma `enableOnBackInvokedCallback=true`. Nie zmieniono tej rejestracji. Nie jest to dowód wykonania gestu na systemie Android.

## RED/GREEN, ograniczenia i pomiary

| Sprawdzenie | Wynik i dowód |
|---|---|
| Rust libraries/binaries/integration, końcowy przebieg | **FAIL: 326 PASS, 1 FAIL, 16 ignored**, `rust-final.json`; `--no-fail-fast` wykonało wszystkie 31 suites |
| Upload RED/GREEN | RED 2 FAIL / 2 PASS (`upload-red-controlled`), następnie 7 nowych regresji complete PASS w końcowej suite; w tym pełny prepare → storage → uncertain complete → GET, każdy POST dokładnie raz |
| Import RED/GREEN | Bazowy algorytm pozostawił 70 000 B (RED); 19 scenariuszy JVM PASS; osobno 11 asercji rzeczywistych journal/settings PASS |
| Picker lifecycle RED/GREEN | `picker-owner-red-actual` FAIL, końcowy test resetu PASS w aplikacji i w integracji używającej wspólnego modułu chat |
| Back RED/GREEN | Stary handler FAIL; 5 testów preview PASS; końcowe Back/JNI/lease 3 PASS; po statycznym root dodatkowo test lease PASS |
| Android ARM64 | `cargo check --lib --target aarch64-linux-android` PASS na końcowym kodzie (`android-arm64-head.json`) |
| Java/Kotlin/Gradle | `testReleaseUnitTest`, `compileReleaseJavaWithJavac`, `compileReleaseKotlin`: **PASS**, JUnit 2 testy obejmujące powyższe scenariusze; bez APK/publikacji |
| Clippy | Linux workspace lib/bin **PASS**; Android ARM64 lib **PASS**. Istniejące ostrzeżenia: 9 lib + 9 bin i build-script Linux, 10 Android; dotyczą konstrukcji istniejących w bazie, nie nowych modułów |
| Format | Nowe moduły/testy Rust PASS; globalny fmt FAIL. Siedem wybranych zmienianych plików jest także dirty w niezmienionej bazie; nie formatowano hurtowo reszty klienta |
| Natywny Android / Windows | **NOT RUN**. Nie ma urządzenia, emulatora, USB ani KVM; kompilacja nie zastępuje sprzętowego Back/gestu i SAF |

**Snapshot ACK pozostaje regresją do osobnego PR.** Pierwsza suite `rust-all-tests` miała 325 PASS/0 FAIL, a izolowany `snapshot-ack-exact` wykonał jeden test i przeszedł. Ostatnia suite ponownie zgłosiła `controlled fixture did not reach its checkpoint: Elapsed(())` w `stage_b_snapshot_ack_waits_for_newer_dirty_unread`. Nie ogłasza się całego workspace jako PASS. W `stage_b_tests.rs` zmieniono wyłącznie literal załącznika dla nowego pola Androida; synchronizacja i checkpoint nie zostały zmienione. Wcześniejszy raport E dokumentuje ten sam FAIL na niezmienionej D; w F nie uruchamiano ponownie archiwum D.

| Pomiar kontrolowany | Wynik |
|---|---|
| Kopiowanie strumieniowego 128 MiB | 240.579 ms; jedna próba JVM/Linux |
| Cleanup po release | 6.322 ms; zwolniono 134217939 B logicznych (payload + metadata) |
| Peak procesu importu | 45556 KiB VmHWM; JVM z maks. stertą 33554432 B (32 MiB) |
| Osierocone importy po restart/operacjach bez właściciela | 0 katalogów/0 B, potwierdzone również enumeracją filesystem w testach |
| Back, 200 wywołań handlera | p50 1462 ns; p95 1473 ns; bez pomiaru systemowego wejścia i prezentacji klatki |

Źródła: [metryki importu](evidence/stage-f/import-metrics.json), [Back](evidence/stage-f/back-metrics.json), [timingi z procesu](evidence/stage-f/timings.md), [snapshot kodu](evidence/stage-f/source-snapshot.json), [archiwum surowych logów i receipt](evidence/stage-f/raw-evidence.zip).

Wczesne wywołania z zerem testów nie są dowodem regresji. Archiwum zachowuje także błędną bramkę fixture, tymczasowy błąd częściowego formatowania, nieobsługiwane `--release` w okrojonym JRE, poprawiony `Files.writeString` w testach Android API oraz braki konfiguracji NDK/curl/SDK w obrazie. Szeroki `cargo test --workspace` przerwano podczas kompilowania niepotrzebnych przykładów UI, przed wykonaniem testów (exit -2); zastąpił go pełny wymagany zestaw `--lib --bins --tests --no-fail-fast`. Żaden test nie został wyłączony ani usunięty.

Po korektach kodu wynik końcowy opisują wskazane wyżej receipts; wcześniejsze FAIL pozostają w archiwum. Trwałe kopie z ważnym journal są zachowywane do resume/discard. Uszkodzone lub niedostępne metadata powodują jawny błąd cleanup, a nie deklarację zera. Anulowanie SAF jest sprawdzane pomiędzy odczytami; zachowanie blokującego dostawcy wymaga akceptacji natywnej.


Wszystkie pomiary są syntetyczne, na Linux cloud, bez prawdziwego telefonu. Import 128 MiB jest generowany strumieniowo, bez pełnej tablicy w RAM. Peak to HWM procesu JVM (obejmuje JVM/JIT), a nie RSS APK. Back mierzy handler w headless Slint, nie latencję sprzętu, systemu czy prezentacji klatki.

Wpływ na HTTP: normalny complete nadal wykonuje jeden POST z niezmienionymi klientami/deadline. Zmienia się wyłącznie jawna kolejna próba niepewnego wyniku (GET zamiast powtórzenia POST). Nie przedstawia się syntetycznego czasu loopback jako pomiaru produkcyjnej sieci.

## Integracja i konflikty

Na początku: #218–#220 MERGED; #221 OPEN/CONFLICTING; #222 OPEN do integration; #223 DRAFT/OPEN do gałęzi D. F nie zawiera niescalonych C/D/E. Przy końcu sprawdzono je ponownie: #218–#220 MERGED; #221 OPEN/CONFLICTING; #222 OPEN/MERGEABLE; #223 DRAFT/OPEN/MERGEABLE na D. `integration` nadal 14a5b5a; nie było nowego merge wymagającego aktualizacji F.

Potencjalne konflikty: `FlintActivity.java` (pola/init/destroy/request/picker), `native.rs` (referencje JNI), `mobile.rs` (session callbacks i wydzielony Back), `chat.rs` (Attachment i generacja pickera), `profile.rs` oraz `lib.rs`. Przy scalaniu E zachować jego procesowego właściciela Room/Hub i FGS, a także procesowy ImportStore i statyczne zwalnianie importu po Activity. Nie kopiować starego onDestroy/onPause z F na wersję E. D zachowuje izolację źródeł i generacje capture. C musi przenosić lease przy klonowaniu Attachment i zachować nową obsługę JNI. Rozstrzygać semantycznie; nie używać hurtowo ours/theirs.

Jeśli baza integration się zmieni wskutek merge C/D/E, należy zaktualizować F i powtórzyć odpowiednie testy transportu, JVM, Back, ARM64/Gradle oraz lifetime uploadu. F nie zmienia zachowania RTC w tle; natywne Home/blokada i background call pozostają zakresem E i wspólnej akceptacji.

## Stan całego audytu OC-01–OC-15

Statusy poprzednich etapów pochodzą z ich PR/raportów; nie oznaczają ponownej natywnej akceptacji w F.

| ID | Implementacja/integracja | Potwierdzenie i dalsza bramka |
|---|---|---|
| OC-01 | Etap prywatności #218, scalony | Regresje sesji; native/Windows acceptance nadal osobno |
| OC-02 | Etap prywatności #218, scalony | Mute przy starcie, regresje wcześniejszego etapu; fizyczny mikrofon poza F |
| OC-03 | B #220, scalony | Concurrency tests; historyczna regresja snapshot ACK: wcześniejsze PASS, końcowy FAIL; osobny PR naprawczy |
| OC-04 | A #219, scalony | Verified download + fake SAF i UI; native SAF do akceptacji |
| OC-05 | C #221, zaimplementowany, oczekuje review/integracji, konflikt | Raport C: bounded cache/headless, native i integracja oczekują |
| OC-06 | E #223 draft na D, oczekuje review/integracji | Raport E: JVM/ARM64/Gradle; background call na urządzeniu NOT RUN |
| OC-07 | A #219, scalony | Wszystkie karty UI + indeksy; natywny dotyk/scroll nadal do akceptacji |
| OC-08 | D #222, zaimplementowany, oczekuje review/integracji | Raport D: źródła mediów/adaptery; urządzenie oczekuje |
| OC-09 | D #222, zaimplementowany, oczekuje review/integracji | Generacje/lifecycle, ARM64/Gradle wg raportu D; urządzenie oczekuje |
| OC-10 | D #222, zaimplementowany, oczekuje review/integracji | PCM/gain/mix wg raportu D; prawdziwy RTP i odsłuch oczekują |
| OC-11 | Deadline już naprawiony w bazie; F dodaje regresje i guard niepewnego POST | F: real HTTP/virtual transport clock; review/integracja F oczekują |
| OC-12 | B #220, scalony | Realtime/reconciliation; snapshot ACK: końcowy FAIL, wcześniejsza kontrola PASS; blokada pełnego green i osobny PR |
| OC-13 | F, zaimplementowany | JVM/filesystem/journal/lease; review/integracja i native SAF oczekują |
| OC-14 | C #221, zaimplementowany, oczekuje review/integracji, konflikt | Raport C: deadline/cancel/reap; natywne platformy do akceptacji |
| OC-15 | F, zaimplementowany | Real mobile Slint render/properties; review/integracja i hardware/gesture oczekują |

Zaimplementowane i scalone są etapy prywatności, A i B. C/D/E oraz F mają kod i testy, lecz oczekują review/integracji; C ma konflikt, E jest draft na D. Testy natywne pozostają osobną bramką dla funkcji platformowych. Pełna zielona regresja jest **zablokowana przez snapshot ACK**, którego naprawę należy wykonać w oddzielnym PR.

## GitHub Actions i wersja sprawdzonego kodu

Kod: `b256ef64fc5295f771ec10414ba6311582e169b2`; końcowy snapshot plików źródłowych pozostaje taki sam po uzupełnieniu dokumentacji. PR #224 jest OPEN do integration; nie wykonano merge.

Dla tego kodu cztery joby mają `steps: []` oraz adnotację **The job was not started because an Actions budget is preventing further use.** Oznacza to **BLOCKED / NOT RUN**, choć GitHub pokazuje conclusion FAILURE. Nie jest to wykonany test ani PASS/FAIL produktu:

- [Integration / compose-validation](https://github.com/socir9/OrbitChat/actions/runs/39042157742).
- [Test evidence / evidence-format](https://github.com/socir9/OrbitChat/actions/runs/39042157743).
- [ScreenShare Linux i Windows](https://github.com/socir9/OrbitChat/actions/runs/39042157746).

[Stan jobów, SHA i adnotacje](evidence/stage-f/github-actions.json). Struktura lokalnego Test Evidence została osobno zweryfikowana przez repozytoryjny validator; nie ustanawia to autorytetu CI. Historyczne receipts i timingi są w [raw-evidence.zip](evidence/stage-f/raw-evidence.zip), pod `receipts/`; indeks archiwum podaje SHA256. Nowe pliki `.json` w katalogu dowodów to wybrane bezpośrednie odwołania końcowego raportu.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/rust-final.json",
      "reason": "326 PASS, 1 FAIL, 16 ignored. Existing Stage B snapshot ACK fixture timed out: controlled fixture did not reach its checkpoint: Elapsed(()). Earlier full run and isolated control passed; failure retained, not repaired in F."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/android-arm64-head.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/gradle-lifetime-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"screenshare/android/scripts/test-import-ownership.sh\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/java-memory-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"back_navigation\", \"--test\", \"import_leases\", \"--test\", \"native_boundary\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/android-preview-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"import_leases\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/import-lease-head.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-b576a9ddb276bd90\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/snapshot-ack-exact.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"--check\", \"screenshare/android/src/import_lease.rs\", \"screenshare/android/src/mobile_back.rs\", \"screenshare/src/network/upload_completion_tests.rs\", \"screenshare/android/preview/tests/back_navigation.rs\", \"screenshare/android/preview/tests/import_leases.rs\", \"screenshare/android/preview/tests/native_boundary.rs\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-final-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-global.json",
      "reason": "Inherited whole-workspace formatting differences; selected unchanged integration files also fail. New modules pass formatting."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-f/check-baseline-format.py\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-baseline.json",
      "reason": "Expected baseline debt: seven selected, unchanged integration files fail rustfmt."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"network::api::upload_completion_tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/upload-red-controlled.json",
      "reason": "Expected RED: uncertain completion repeats POST; cancellation retry produced two completion calls."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-f/legacy-import-red.py\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/import-baseline-red.json",
      "reason": "Expected RED: production baseline copy algorithm leaves 70000 bytes after a partial read failure."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"back_navigation\", \"--\", \"--nocapture\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/back-red.json",
      "reason": "Expected RED against the original production handler: requests dialog remains open."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"chat::tests::session_reset_drops_undelivered_picker_sources\", \"--\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Linux cloud; Docker Rust 1.98 test/dev; Android SDK35/NDK27/JDK17 for Android compilation; headless fixtures, no device",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/picker-owner-red-actual.json",
      "reason": "Expected RED: stopped timer retains its callback/queued source after session reset (two references instead of one)."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — cargo test --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --no-fail-fast",
      "environment": "No Windows runner available",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Only Linux cloud is attached; cross-platform source checks do not prove Windows runtime behavior."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN — Android device: SAF import/cancel/revoke/no-space/restart/resume/account switch; hardware Back and system gesture across dialogs/call/login/main",
      "environment": "Android device/emulator unavailable; no USB bus or /dev/kvm",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "SDK/NDK/Gradle/JVM and software-rendered Slint checks are not native device acceptance."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "NOT RUN — GitHub Actions for this PR",
      "environment": "GitHub Actions for PR #224, code b256ef64fc5295f771ec10414ba6311582e169b2",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/github-actions.json",
      "reason": "BLOCKED/NOT RUN: all four jobs have no steps and annotation: The job was not started because an Actions budget is preventing further use."
    }
  ],
  "limitations": [
    "All PR/report entries are self-reported. Local receipts are not GitHub machine-evidence authority.",
    "Final Rust sweep FAIL from the existing intermittent snapshot ACK fixture; no test was removed or disabled.",
    "Sixteen default ignored Rust tests remain ignored; no real production API or host capture was used.",
    "Native Android hardware/gesture/SAF/provider/RTP/whole-app RSS and Windows are NOT RUN.",
    "JVM and headless Slint timings are synthetic Linux measurements, not Android device measurements.",
    "Early zero-case invocations are not counted as coverage; intermediate build/configuration/formatter failures and interrupted broad example compilation are retained in the raw archive."
  ]
}
```
