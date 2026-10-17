# Etap B — współbieżne polecenia i niezależne przetwarzanie realtime

Baza: `integration` **36c8fce1c4addab0303dd6a673e93c1a1a858dc7**. Osobna gałąź
`fix/stage-b-command-realtime`. PR #219 był otwarty podczas rozpoczęcia; raport A
z `4c6cac0` przeczytano, jego gałęzi ani zmian nie włączono. PR #218 jest w bazie.
Zakres: wspólny klient Rust używany przez Windows, Linux i Android. Bez zmian
backendu, kontraktów HTTP/realtime, wersji, release, merge i deploymentu.

## Status i przyczyna

OC-03: pojedynczy konsument bounded mpsc wykonywał `hub.execute(...).await`.
Upload, oczekiwanie na weryfikację i wolne REST zatrzymywały pozostałe polecenia.
OC-12: uporządkowany konsument WebSocket oczekiwał GET read-state, compact edit
oraz nieznanego celu peer read. Kanał 128 zdarzeń mógł wypełnić się za tym GET.
Dodatkowo transport wysyłał ACK po przekazaniu do kanału, przed zastosowaniem
wymaganego stanu.

Oba problemy odtworzono na bieżącej bazie testami RED. Status końcowy i wyniki
kontroli są w tabeli niżej. Akceptacja natywna Windows i Android pozostaje
NOT RUN; wyniki Linux headless nie są certyfikacją pozostałych platform.

## Architektura i granice

`backend/command_lanes.rs` zastępuje jednego konsumenta czterema kolejkami.
Permit obejmuje **łącznie** pracę aktywną i oczekującą, a nie tylko bufor mpsc.
Nie powstaje task dla każdego oczekującego polecenia. Koordynator uruchamia
jedynie ograniczony `JoinSet`; klucz zajętej rozmowy nie blokuje innych
przyjętych kluczy. Każda kolejka ma własnych workerów, więc control nie odbiera
wszystkich zasobów transferom i odwrotnie.

| Klasa | Przyjęte maks. | Workery maks. | Serializacja |
|---|---:|---:|---|
| Control: call, video | 16 | 2 | call globalnie; video oddzielnie |
| Interactive: tekst, edit/delete/reaction/read, profile/friends | 64 | 4 | mutacje per conversation; pozostałe globalnie |
| Transfer: send z załącznikami, discard cleanup | 16 | 2 | per conversation |
| Snapshot/refresh | 2 | 1 | jeden snapshot, skumulowane żądanie ponowienia |

Łączny limit nowych wykonawców poleceń: 9. FIFO obowiązuje wśród kluczy, które
mogą ruszyć; zablokowany klucz jest pomijany. Osobne limity HTTP są tworzone
**raz** na Hub: control 2, transfer 2, reconciliation 4, snapshot 1. Zwykła pula
API nadal ma 6 slotów, a istniejące odwołania logout własne 2. Wszystkie klony
zachowują wspólną autoryzację, epoch i cancellation. Sam podział kolejek bez
rezerwacji HTTP pozwalałby wolnemu REST ponownie zagłodzić accept call.

Zachowano istniejącą zasadę jednej nierozstrzygniętej wysyłki per conversation.
Druga wiadomość podczas pierwszej jest jawnie odrzucana; po potwierdzeniu pierwszej
można wysłać następną. Nie dodano nieograniczonego bufora wiadomości. Niepewny wynik
zachowuje treść, załączniki, upload attempt i nonce. Retry używa tego samego nonce;
innej treści nie można wysłać przed retry/discard. Odrzucone przyjęcie nowej
operacji nie zostawia wpisu pending. Cancel upload przerywa transfer i pozwala
ponowić ten sam attempt z nowym tokenem cancellation. Anulowanie klienta nie cofa
już przyjętej mutacji serwera.

`backend/reconciliation.rs` gromadzi dirty intents per unread conversation,
compact message ID i peer-read conversation. Maksymalnie 512 kluczy i 4 aktywne
GET; krótka 20 ms zwłoka scala burst. Dalsze zgłoszenia nie przesuwają bez końca
terminu pierwszej pracy. Na klucz działa jeden request; zmiana generacji podczas
GET odrzuca odpowiedź i planuje aktualny odczyt. Każdy request ma deadline 10 s,
a budżet błędów wynosi 3 próby. Nowe zdarzenie lub reconnect może rozpocząć nowy
budżet; nie ma nieskończonej pętli ponawiania jednego GET. Błąd po wyczerpaniu
budżetu jest widoczny i nie upoważnia do ACK niegotowego stanu.

Read-state snapshotu oraz reconciliation korzystają z tych samych freshness
tickets i canonical unread cache. Spóźniony snapshot nie zastępuje nowszego
unread. Compact GET nie cofa nowszych timestamp/reaction revisions, a tombstone
uniemożliwia wskrzeszenie usuniętej wiadomości. Snapshot/poll call ma revision
fence wobec nowszych zdarzeń call. Bieżąca pętla WS stosuje szybko pełne wiadomości,
delete, presence, typing i call, z zachowaniem kolejności.

Transport dostaje osobny watch z **zastosowanym** cursor. ACK może przejść tylko
przez ciągły prefiks zdarzeń bez zaległych zależności canonical. Snapshot czeka
również na nowsze dirty unread, które powstało podczas jego REST. Resync baseline
jest potwierdzany po tej barierze; następny sequence jest przyjmowany poprawnie.
Reconnect prosi o replay od applied cursor; deduplikacja obejmuje także zdarzenia
przyjęte lokalnie, których reconciliation nie jest jeszcze gotowe. Niepotwierdzone
koperty są ograniczone do 512, kanał dostarczenia nadal do 128. To jawne
backpressure, a nie utrata zdarzeń ani przedwczesny ACK. ACK dotyczy canonical
stanu Hub i przyjętych aktualizacji UI, nie ukończenia renderowania klatki.

Sesja ma token cancellation oraz generation niezależnie od API epoch. Logout
unieważnia aktywne i oczekujące zadania poprzedniej sesji. Deskryptory UI zachowują
pochodzący z adaptera epoch/generation; stary adapter nie przyjmuje nowego konta.
UploadAttempt zachowuje binding epoch i destination; próba użycia po zmianie
konta zwraca `upload_session`. Stan, pliki i intents są czyszczone. Spóźnione
reconciliation, snapshot i ACK-continuations ponownie sprawdzają konto pod
blokadą. Sekcje stosujące stan nie zawierają await; kolejność nowych blokad to
reconciliation → session_apply → revisions/identities/remote. RAII oddaje permits
i liczniki pracy. Ostatni worker może zwolnić Hub na wątku Tokio; właściciel
runtime używa `shutdown_background`, zamiast blokującego Drop z panic.

## Testy RED/GREEN i przebiegi pośrednie

`b1-red-online`: **2 FAIL, exit 101** zgodnie z oczekiwaniem. Wstrzymany upload
uniemożliwiał dotarcie tekstu i accept call do HTTP; wstrzymany read-state
uniemożliwiał zastosowanie zaproszenia call. Przed tym próbą offline nie udało
się wystartować testów z powodu brakującego `md-5` w cache; to nie dowód RED.

Testy końcowe używają produkcyjnego Hub/API/WS, loopback Axum HTTP/WebSocket,
własnych danych i bramek Semaphore. Obejmują transfer zatrzymany przed dokończeniem
odczytu body przez storage, stan verifying, tekst i accept call podczas blokady,
ordering dwóch wysyłek w rozmowie, niepewny commit i ten sam nonce, cancel/retry,
logout i inne konto, odrzucenie starego adaptera i starych ACK-continuations,
1000 prób przy pełnej kolejce, 4 ograniczone GET, burst 128, compact edit/delete,
odwrotną kolejność odpowiedzi snapshot/unread, HTTP 503 i limit prób, prawdziwy
10-sekundowy timeout, cancellation, reconnect, replay, gap, server resync i barierę
snapshot/nowszy unread. Stan wiadomości porównuje się z canonical fixture, a unread
z canonical HTTP; testy jawnie sprawdzają brak ACK przed wymaganymi wynikami.

Zachowano wszystkie wcześniejsze FAIL. Obejmują one błędy przygotowania testów
(sygnatura handlera WS, brak konsumowania body/keep-alive i przepisywanie pliku
fixture w trakcie transferu), kompilację po zmianie typu kolejki, korekty
formatowania, założenie testu o synchronicznym compact edit oraz brak konta UID
1000 w początkowym obrazie. Nie zmieniano updatera ani wyłączano testów. Obraz
pochodny dodaje tylko konto/grupę UID/GID 1000 z własnym katalogiem `/workspace`.
Clippy wskazał także lexical lifetime mutex guards w nowym teście; zastosowano
jawny zakres bez await, zachowując asercje. Pełna historia jest w Test Evidence.

## Wyniki końcowe (Linux headless)

| Kontrola | Wynik |
|---|---|
| Rust workspace, 31 zestawów | **322 PASS, 0 FAIL, 17 domyślnie ignored**, exit 0 |
| Powtórzenie całej aplikacji po przeglądzie lock order | **104 PASS**, w tym 16 nowych testów etapu B, exit 0 |
| Osobne synthetic microphone PCM | **2 PASS**, exit 0 |
| Clippy workspace, lib/bins/tests, domyślne linty | **PASS**, exit 0; istniejące ostrzeżenia (9 w binarium), bez wyłączania lintów |
| rustfmt nowych 3 plików | **PASS**, exit 0 |
| rustfmt całego workspace | **FAIL**, exit 1; również niezmieniona baza FAIL |
| Rozdzielenie residual formatting | **PASS**: 0 hunks w zmienionym kodzie; bazowe: backend 74, api 23, realtime 2, backend-live 16 |
| RED OC-03 i OC-12 | **2 oczekiwane FAIL** przed poprawką |
| Benchmark przed/po, overload | **PASS**, rzeczywiste wartości poniżej |
| Windows / natywny Android | **NOT RUN** |

OC-03 i OC-12: **FIXED w implementacji wspólnego klienta, zweryfikowane Linux headless**.
Końcowy przegląd diffu sprawdził session fences, nonce, serializację, limity,
porządek mutexów i ACK. Ostatnia korekta uwalnia identities przed session admission
w mark_read; po niej powtórzono wszystkie 104 testy aplikacji i Clippy. Nie zmieniano
pozostałych modułów po pełnym przebiegu workspace.


## Wydajność: ten sam harness, dane i środowisko

Pomiary to **harness headless**, nie E2E natywnej aplikacji, JNI ani transportu
Internetowego. 20 próbek: kontrolowana blokada storage/read-state 80 ms, tekst
oraz accept call, następnie 128 message events i presence. 60 próbek enqueue-to-
execution, 2560 próbek handlera zdarzenia. Medianę/p95/max wylicza kod testu
(górna próbka środkowa dla parzystego N; nearest-rank p95); pomiar tekst/call kończy się na wejściu do handlera HTTP.
Pomiar realtime dotyczy szybkiej pętli zastosowania, nie późniejszego ACK/paint.

Baza jest uruchamiana w oddzielnym worktree z tym samym fixture i minimalną
instrumentacją czasu/liczników, bez zmiany modelu jednego konsumenta. Patch tej instrumentacji, źródło
harnessu, komendy, logi, receipts i środowisko są w archiwum. Czas kompilacji i
oczekiwania na Cargo lock nie jest doliczany do prób responsywności. Nie podano
wymyślonych procentów przyspieszenia.

| Pomiar | N | Przed: mediana / p95 / max [ms] | Po: mediana / p95 / max [ms] |
|---|---:|---:|---:|
| Command enqueue → execution | 60 | 83.742 / 85.000 / 86.569 | 0.077 / 0.303 / 0.526 |
| Tekst podczas transferu → HTTP | 20 | 84.172 / 86.096 / 142.221 | 0.677 / 1.747 / 2.676 |
| Accept call podczas transferu → HTTP | 20 | 84.911 / 89.683 / 142.231 | 0.793 / 1.749 / 4.366 |
| Handler pojedynczego message event | 2560 | 0.622 / 0.909 / 82.802 | 0.053 / 0.123 / 2.632 |
| 128 eventów + presence | 20 | 164.788 / 180.871 / 195.930 | 10.939 / 12.924 / 13.897 |

GET read-state: **2560 → 20** na 20 burstów, czyli 128 → 1 na burst w tej próbie. Maks. aktywne commands w harnessie: 1 → 3; backlog bazowego testu: 2, po zmianie maks. 1 per używana lane. Test 8 dirty rozmów potwierdza 4 aktywne reconciliation GET i max. 8 pending intents.

Przeciążenie 1000 prób: przed 65 przyjętych / 935 jawnie odrzuconych, backlog 64, accept i tekst nie mogły wejść do pełnej kolejki. Po 16 / 984, maks. transfer active/backlog/admitted = [2, 15, 16]; accept i tekst doszły do HTTP przed odblokowaniem storage. Wszystkie przyjęte wysyłki zakończyły się po zwolnieniu bramek. Różnica liczby przyjętych wynika z jawnych pojemności, nie z pomiaru przepustowości.


## Regresje, ryzyka i testy natywne

OC-01/02 są dostępne po #218: pełny workspace obejmuje testy logout, revocation,
vault, epoch, suspended/muted microphone i syntetycznych lifecycle RTC. Osobno
uruchamiane testy PCM są wyszczególnione w wynikach. OC-04/07 z #219 pozostają poza
bazą tak długo, jak PR jest otwarty; nie twierdzimy, że te regresje wykonano.
Konflikt przy późniejszym scalaniu A może dotyczyć podłączenia modułu testowego
w backend.rs i widoczności fixture_hub. Nie przepisano zmian A.

- Zachowano ograniczenie jednej nierozstrzygniętej wysyłki na rozmowę. To świadomy
  kontrakt UI, nie obietnica przyjęcia wielu wiadomości do jednej rozmowy naraz.
- Wyczerpany REST budget zatrzymuje odpowiedni prefiks ACK. Przy 512 zaległych
  durable envelopes pojawia się zamierzone backpressure; realtime nie może
  rosnąć bez ograniczeń, gdy serwer nie pozwala odtworzyć canonical stanu.
- Limity 9 command workers / 4 reconciliation workers dotyczą tych ścieżek,
  nie wszystkich istniejących tasków klienta ani tasków fixture HTTP.
- Windows: build/test i natywna akceptacja **NOT RUN** — brak runnera Windows.
  Polecenie na natywnym Windows: `cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests -- --test-threads=1`;
  następnie ten sam `cargo clippy --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests`.
- Android: APK/NDK/JNI/Keystore i urządzenie **NOT RUN** — brak SDK/NDK i urządzenia.
  Zbudować `bash screenshare/android/scripts/build-apk.sh` w środowisku projektu;
  shared backend/network są włączane bezpośrednio z tych samych plików Rust.
- Natywna próba Windows i Android powinna użyć wyłącznie izolowanego backendu
  i dwóch własnych kont: zatrzymać duży upload oraz verifying, wysłać tekst do
  innej rozmowy, przyjąć i zakończyć call, wykonać edit/delete/reaction/read,
  anulować/retry, wylogować i zalogować inne konto. Następnie wstrzymać read-state,
  wysłać 128 zdarzeń i zaproszenie, odtworzyć WS oraz sprawdzić canonical unread,
  historię, brak duplikatów i brak starych plików. Testy tutaj nie potwierdzają
  fizycznego audio, UI telefonu ani zachowania OS przy background/resume.
- Domyślnie ignored testy usług/GPU/urządzeń/podpisanych instalatorów nie są PASS.
  Nie użyto produkcyjnych credentials/usług, widocznego GUI ani capture hosta.
- Pełny rustfmt ma istniejące różnice również na czystym integration. Nowe pliki
  sprawdzono oddzielnie; lokalne zmiany formatowania nie są ogólnym porządkiem repo.

Etapy **C–F: NOT STARTED** w tym zadaniu. Brak implementacji cache/decoder,
generacji Android capture, foreground lifecycle, import ownership i Back.

## Pull request i GitHub Actions

[PR #220 do integration](https://github.com/socir9/OrbitChat/pull/220).
Kod: `fab1bc8da353d51edc71da5f7521d0f8aab0610b`. PR #219 nadal OPEN; baza pozostała
`36c8fce`. Nie wykonano merge ani deploymentu.

Dla commitu kodu GitHub pokazuje FAILURE w trzech workflow, lecz wszystkie cztery
joby mają puste `steps` i adnotację: **The job was not started because an Actions
budget is preventing further use.** Klasyfikacja: **NOT RUN**, nie FAIL produktu
ani PASS. [Zapis odpowiedzi GitHub](evidence/stage-b/ci-github.json).

- [Headless windows-2022](https://github.com/socir9/OrbitChat/actions/runs/38977438942/job/117230162253): NOT RUN — budżet Actions.
- [Headless ubuntu-24.04](https://github.com/socir9/OrbitChat/actions/runs/38977438942/job/117230162777): NOT RUN — budżet Actions.
- [compose-validation](https://github.com/socir9/OrbitChat/actions/runs/38977438974/job/117230162823): NOT RUN — budżet Actions.
- [evidence-format](https://github.com/socir9/OrbitChat/actions/runs/38977439053/job/117230162515): NOT RUN — budżet Actions.

To stan CI dla commitu kodu, odrębny od lokalnych testów i późniejszego commitu dokumentacji.

## Test Evidence

Dokładne argv i wszystkie FAIL/NOT RUN z receipts. Środowisko końcowe:
Docker Debian GNU/Linux 13, x86_64, Rust 1.98.0; stały cache, dev/test bez release/LTO.
[Archiwum surowych dowodów](evidence/stage-b/raw-check-artifacts.zip),
[pomiary i hashe źródeł](evidence/stage-b/measurements.json),
[środowisko](evidence/stage-b/environment.json), [timings](evidence/stage-b/timings.json).
Archiwum zawiera również logi i patch instrumentacji bazy; wyniki nie są atestacją CI.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure_controlled_latency\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b1-benchmark.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b1-final-fixed-fixture.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure\", \"--timings\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b1-final-measurements.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_blocked\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b1-red-online.json",
      "reason": "Oczekiwany RED na integration: OC-03 i OC-12, 2 FAIL."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_blocked\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b1-red.json",
      "reason": "Brak md-5 w cache offline; testy nie wystartowały. Powtórzono online."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-complete-third.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_blocked\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-expanded-compile.json",
      "reason": "Fixture WS zwracał Response zamiast Future; poprawiono sygnaturę handlera."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-expanded-first.json",
      "reason": "Fixture przepisywał wybrany plik podczas transferu; poprawiono. Log zachowuje też panic Drop runtime, usunięty przez WorkerRuntime."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-expanded-second.json",
      "reason": "Fixture nie konsumował części body/keep-alive, powodując losowe błędy HTTP; poprawiono. Asercję błędu dostosowano do istniejącej sanitizacji 503."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_blocked\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-focused-first.json",
      "reason": "Przebudowa API kolejki: pozostały wywołania capacity/max_capacity/reserve_many. Poprawiono."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_blocked\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-focused-second.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_bounded_overload\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b3-overload-diagnostic.json",
      "reason": "Potwierdzono losowe błędy keep-alive w fixture pod obciążeniem. Dodano pełne konsumowanie body bez zmiany produktu."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-app-regressions-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure_controlled_latency\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-benchmark-after-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-benchmark-before-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_measure\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-benchmark-before.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-clippy-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-clippy-first.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-clippy-post-lock-review.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-b-environment.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-environment.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/command_lanes.rs\", \"screenshare/src/backend/reconciliation.rs\", \"screenshare/src/backend/stage_b_tests.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-final-fmt-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"work/stage-b-format/base/backend.rs\", \"work/stage-b-format/base/api.rs\", \"work/stage-b-format/base/realtime.rs\", \"work/stage-b-format/base/backend-live.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-fmt-base.json",
      "reason": "Różnice rustfmt w niezmienionych plikach integration 36c8fce, wyeksportowanych przez git show."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/stage_b_tests.rs\", \"screenshare/src/backend/reconciliation.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-fmt-final-test.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/command_lanes.rs\", \"screenshare/src/backend/reconciliation.rs\", \"screenshare/src/backend/stage_b_tests.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-fmt-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-fmt-workspace.json",
      "reason": "Istniejące różnice rustfmt także na czystej bazie. Nowe pliki i residual scan sprawdzono osobno."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-focused-all.json",
      "reason": "Selektywne formatowanie przeniosło import ComponentHandle niekompletnie; import przywrócono."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/format-stage-b.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-changed-hunks.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/stage_b_tests.rs\", \"screenshare/src/backend/reconciliation.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-epoch.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/format-stage-b.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/format-stage-b.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-frozen.json",
      "reason": "Niekompletna para zmian formatowania closure Video; składnię poprawiono ręcznie i zaprzestano mutowania częściowych hunks."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/command_lanes.rs\", \"screenshare/src/backend/reconciliation.rs\", \"screenshare/src/backend/stage_b_tests.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-new-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/scan-format-stage-b.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-residual-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/scan-format-stage-b.py\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-format-residual-scan.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend/stage_b_tests.rs\", \"screenshare/src/backend/reconciliation.rs\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-last-format.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--features\", \"synthetic-media-tests\", \"microphone::tests\", \"--\", \"--ignored\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-microphone-pcm.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"backend::stage_b_tests::stage_b_bounded_overload_preserves_control_and_drains_without_starvation\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-overload-after-exact.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_b_bounded_overload_preserves_control_and_drains_without_starvation\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-overload-after-final.json",
      "reason": "Proces exit 0, ale 0 testów: --exact wymagało pełnej nazwy. Nie stanowi dowodu. Poprawne b4-overload-after-exact wykonało 1 test PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-rust-workspace-final.json",
      "reason": "Ta sama niesparowana zmiana formatowania closure Video; poprawiono przed final2."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-rust-workspace-final2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Docker Debian 13 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1; wyłącznie headless/loopback i własne dane. Obraz z UID 1000 od final2.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/raw-check-artifacts.zip — b4-rust-workspace-first.json",
      "reason": "Dwa FAIL: brak getent UID 1000 w obrazie oraz stary test oczekujący synchronicznego compact GET. Dodano konto w obrazie; test oczekuje canonical wyniku z zachowaniem asercji."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests -- --test-threads=1",
      "environment": "Brak natywnego runnera Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Nie wykonano kompilacji ani uruchomienia na Windows."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "bash screenshare/android/scripts/build-apk.sh; testy upload/verifying/call, logout/account switch i REST/WS na urządzeniu opisane w raporcie",
      "environment": "Android: brak SDK/NDK oraz urządzenia/emulatora",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Shared Rust headless i atrapy JNI na Linux nie są natywną akceptacją APK/Keystore/UI Androida."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / Headless windows-2022",
      "environment": "GitHub Actions, code commit fab1bc8; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/ci-github.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38977438942/job/117230162253",
      "reason": "GitHub pokazuje FAILURE, lecz adnotacja potwierdza: The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / Headless ubuntu-24.04",
      "environment": "GitHub Actions, code commit fab1bc8; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/ci-github.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38977438942/job/117230162777",
      "reason": "GitHub pokazuje FAILURE, lecz adnotacja potwierdza: The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions / compose-validation",
      "environment": "GitHub Actions, code commit fab1bc8; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/ci-github.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38977438974/job/117230162823",
      "reason": "GitHub pokazuje FAILURE, lecz adnotacja potwierdza: The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / evidence-format",
      "environment": "GitHub Actions, code commit fab1bc8; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-b/ci-github.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38977439053/job/117230162515",
      "reason": "GitHub pokazuje FAILURE, lecz adnotacja potwierdza: The job was not started because an Actions budget is preventing further use."
    }
  ],
  "limitations": [
    "Wyniki lokalne SELF-REPORTED, receipts pochodzą z exit procesu; nie ustanawiają autorytetu GitHub CI.",
    "Windows oraz Android APK/NDK/JNI/urządzenie NOT RUN. Nie używano produkcji ani urządzeń/GUI hosta.",
    "Pełny Rust workspace: 322 PASS, 17 domyślnie ignored; po końcowej korekcie zakresu identities przed session admission powtórzono 104 testy aplikacji i Clippy. Późniejsze zmiany Rust są wyłącznie formatowaniem tego wyrażenia.",
    "Osobne syntetyczne PCM: 2 PASS. Inne ignored fixture usług/GPU/instalatorów nie były uruchamiane.",
    "Globalny rustfmt FAIL także na bazie. Nowe 3 pliki PASS; residual scan: 0 nowych hunks, pozostają niezmienione bazowe różnice.",
    "Benchmarki mierzą harness z 80 ms blokadą, nie natywną aplikację. Mediana dla parzystego N jest górną próbką środkową; p95 nearest-rank.",
    "PR #219 nadal otwarty; brak jego kodu i regresji OC-04/07. Etapy C–F NOT STARTED.",
    "Budget reconciliation: 3 próby na dirty intent; nowy event/reconnect może wznowić budżet. Nieukończony stan zatrzymuje ACK; 512 uncommitted envelopes powoduje jawne backpressure.",
    "Przebiegi setup/format oraz błędy pośrednie zachowano; nie są dodatkowymi testami produktu. Jeden błędny exact filter uruchomił 0 testów i ma NOT RUN w raporcie.",
    "Czasy task-report obejmują lokalne okno do wygenerowania raportu; nie są benchmarkiem i nie obejmują późniejszej publikacji PR.",
    "Sprawdzono cztery zadania GitHub Actions dla fab1bc8: wszystkie NOT RUN z powodu budżetu; FAILURE nie jest wykonanym testem produktu."
  ]
}
```

