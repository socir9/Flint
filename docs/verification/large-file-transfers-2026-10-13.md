# OrbitChat / Flint — duże transfery i niezawodność, 13 października 2026

Baza: aktualny, ponownie pobrany `origin/integration`,
`feca8559041b4eb0607f617c70b76783ed23a6cd` (PR #180).
Branch: `feat/resumable-large-transfers`. Testy wykonano w odizolowanym Linux Docker.
Godziny w tym raporcie: Europe/Warsaw; surowe receipts zachowują UTC.
Testy wykonano 13 października; raport i publikację PR dokończono 14 października.

Wprowadzono rzeczywiste zmiany backendu i wspólnego klienta Rust. Zachowano
`ORBITCHAT_MALWARE_SCANNER_MODE=disabled` i `not_scanned`. Nie zainstalowano ani
nie uruchomiono antywirusa. Nie wykonano deploymentu, publikacji updatera ani
zmian produkcyjnego MinIO/Caddy/DNS/PostgreSQL. GitHub Actions nie uruchamiano.
Commity, tytuł PR i merge używają `[skip ci]`.

## Tabela zmian

PASS oznacza rzeczywisty exit code 0 w opisanym zakresie; nie poświadcza transferu
100 GB ani akceptacji na urządzeniach. Szczegóły protokołu i konfiguracji:
[LARGE_FILE_TRANSFERS.md](../LARGE_FILE_TRANSFERS.md).

| Tier | Problem | Poprawka | Skutek | Test | Status |
| --- | --- | --- | --- | --- | --- |
| S1 | Pojedynczy POST, ograniczenie S3 5 GiB | Autoryzowany protokół multipart v2; bezpośrednie PUT do MinIO, domyślnie 64 MiB, geometria do 10 000 części | Obsługa metadanych do 5 TiB; części poza HTTP API | Rzeczywisty MinIO, Rust/API 19 MiB; metadane >2^32, 10/50/100 GB i 5 TiB | PASS w tym zakresie; 100 GB NOT RUN |
| S2 | Ponowny upload po przerwaniu/restarcie | Prywatny journal owner/API/wybór/nonce; lista potwierdzonych części w MinIO; świeży URL przy retry; trwały zamiar inicjalizacji przed S3 | Zapisane części pomijane; zagubiona odpowiedź S3 odzyskiwana po dokładnym kluczu; sekrety nie trafiają do journal | Symulowany restart klienta, retry/403, rzeczywisty wygasły podpis 403→nowy 200, utracona odpowiedź CreateMultipartUpload | PASS |
| S3 | Completion blokuje do 300 s | Szybkie idempotentne 202 bez storage RPC; trwałe stany i leasing workera, polling postępu | Brak pięciominutowego deadline; restart hashowania bez ponownego uploadu części; brak transakcji SQL podczas I/O | Awaria/restart workera, idempotencja, lease fencing, shutdown podczas checkout | PASS |
| S4 | ETag multipart i TOCTOU | Content-MD5 części, geometria/lista części, CompleteMultipartUpload zamyka stare URL, pełny SHA-256/rozmiar zamrożonego klucza przed READY | Stary URL nie podmienia gotowego obiektu; błędny plik pozostaje niedostępny | SHA/rozmiar/auth/cancel/concurrent finalization, stary PUT po complete, Range/If-Range | PASS |
| S5 | MinIO→spool API→MinIO | Streaming SHA-256 w 64 KiB; jeden pełny odczyt, brak pełnego spool i ponownej publikacji bajtów | Zero plikowego spool API i zero drugiego uploadu obiektu dla v2 | Rzeczywisty benchmark 16 MiB, 3 powtórzenia; pomiar zapisów/odczytów/alokacji | PASS; pomiar nie jest RSS ani testem 100 GB |
| A1 | Klient bez multipart/retry/progress | Jeden strumień części na transfer, dwa istniejące sloty operacji plikowych; backoff, token refresh, URL refresh, stan verifying | Ograniczona równoległość; restart po ponownym wyborze tego samego pliku; anulowanie/discard | Workspace Rust, cztery regresje transferów i rzeczywisty roundtrip Rust/API/MinIO | PASS Linux; Windows/Android native NOT RUN |
| A2 | Pobieranie od zera | Prywatny .part + zsynchronizowany checkpoint co ok. 8 MiB, Range/If-Range, ponowny hash prefiksu, końcowy SHA; atomowy rename do unikalnego pliku | Niezweryfikowany fragment nie jest udostępniany; kolejny download nie uszkadza poprzedniego wyniku | Resume od 8 MiB, Range, zerowanie po błędnym SHA, dwa równoległe żyjące wyniki tego samego obiektu | PASS |
| A3 | Ogromny film kopiowany do cache | Kopia oryginału po uploadzie tylko do 64 MiB; zachowane istniejące limity preview obrazu 32 MiB / filmu 8 MiB | Brak automatycznej kopii 100 GB i pełnego odczytu filmu po uploadzie; oryginał bez zmian | Workspace Rust; istniejące headless preview/media regresje | PASS headless; remote Range playback niewdrożony |
| A4 | Budżet spool lokalny dla procesu | Wspólne rezerwacje PostgreSQL, expiry/renewal/finally; globalny limit weryfikacji; zachowane lokalne/free-disk guards | Kontrola kilku instancji, odtwarzanie po awarii; żadnego nowego małego limitu pojedynczego załącznika | Dwa niezależne budżety DB, expiry, odmowa przy presji, anulowanie i zwolnienie | PASS |
| A5 | Osierocone części i usunięte gotowe multipart | Bounded cleanup po 20 rekordów, row locks/lease fencing, dokładny klucz; uwzględnienie DELETED także po READY | Aktywne/reference/ready obiekty chronione; anulowane/wygasłe/usunięte czyszczone; trwały intent usuwa lukę create→DB | Restart/expiry/cancel/reference/deletion; rzeczywiste exact-key recovery i abort | PASS; upływ provider retention 192h NOT RUN |
| B1 | Jeden SELECT na każde WS co 2 s | Batch bieżących rekordów konta i urządzenia w oknie 10 ms, do 1000; bez positive cache i zależności od Redis | Znacznie mniej SQL przy wspólnym przebudzeniu, zachowane revocation/fail-closed | Realny PG: 100/500/1000 różnych urządzeń; logout/logout-all/hasło/account/device; rzeczywisty pojedynczy WS | PASS; pełny socket load-test NOT RUN |
| B2 | Redis await w transakcji outbox | Krótkie transakcje przed/po publish; session advisory lock na fizycznym połączeniu; RPC deadline 2 s | Brak otwartej transakcji przy oczekiwaniu Redis; ordering/replay/retry/at-least-once zachowane | Realny PG/Redis, timeout/utracony ACK, PG disconnect po ACK, współbieżni publisherzy/cancellation | PASS; wymaga direct PG/session pooling |
| B3 | Brak telemetrii multipart | Metryki aktywnych sesji, parts/URLs, retry/errors, storage, verification bytes/time, finalization/abandonment; istniejące HTTP/disk metryki | Stałe etykiety bez użytkowników/plików; direct ingress obserwowany w MinIO | Pełny backend; testy whitelist/bez sekretów | PASS; scraper/dashboard/operator alerts poza zakresem |
| API | Stare klienty i małe uploady | Dodatkowe endpointy v2, bez zmiany starych enum/realtime; małe/avatar/voice legacy; fallback na stary serwer do 5 GiB | Możliwa stopniowa aktualizacja backend→klient | Stary mały upload w rzeczywistym roundtrip, stara suite i generated OpenAPI parity | PASS |
| Test harness | Stare headless przykłady nie kompilowały się; brak route mocka | Adapter syntetycznego profile color, prawidłowy diagnostics import, brakujące pole avatara, empty friends/requests mock | Cały workspace da się zweryfikować bez GUI; bez przebudowy produkcyjnej funkcji | Naprawione przykłady, 24 backend snapshot tests i cały workspace | PASS; wcześniejsze FAIL zachowane |

## Transfer 100 GB

Architektura używa 64-bitowych rozmiarów/liczników i obsługuje ten rozmiar.
100 GB przy częściach 64 MiB mieści się w 10 000 części; geometria większych
obiektów rośnie do limitu S3 5 GiB/część. Limit protokołu wynosi konserwatywnie
5 TiB. Metadane dużych rozmiarów rzeczywiście przetestowano.
**Nie utworzono ani nie przesłano rzeczywistego pliku 100 GB.**

Wznowienie: po restarcie zaloguj to samo konto i ponownie wybierz ten sam plik
i cel. Journal odnajduje nonce; MinIO zwraca zapisane części. Nie ma konieczności
ponownego wysłania poprawnych 87 GB ze 100 GB. Klient ponownie hashuje lokalny
plik, a następnie wznawia brakujące części. Cancel zachowuje journal; discard
usuwa go niezależnie od dostępności backendu, który ma własne retention/cleanup.

RAM: backend i klient streamują fragmenty 64 KiB; nie buforują części 64 MiB
ani całego pliku. Backend ma bufor inspekcji najwyżej 8 MiB wyłącznie dla małych
plików; duży załącznik jest opaque download. Całkowity RSS obejmuje runtime,
TLS/socket/SDK/SQL i metadane części, więc nie jest równy rozmiarowi fragmentu.
Nie zmierzono RSS dla 100 GB i nie podano wymyślonego wymogu RAM.

Dysk: nowy upload potrzebuje **0 GB plikowego spool API**. MinIO potrzebuje
100 GB oryginału oraz narzutu erasure coding/versioning i miejsca na części
w czasie completion; rzeczywisty szczyt zależy od storage. Klient uploaduje
istniejący oryginał bez drugiej dużej kopii preview. Pobieranie utrzymuje prywatny
plik częściowy; obecny Save UI następnie kopiuje zweryfikowany plik do celu,
więc na osobnych wolumenach może wymagać około 200 GB łącznie na cache i wynik.
Nie usunięto kontroli SHA, rozmiaru, uprawnień ani bezpiecznej finalizacji Save.

Koszt odczytów: backend czyta pełny obiekt raz dla SHA-256; nie odsyła go ponownie
do MinIO. Crash workera powtarza pełny odczyt/hash, zachowując części. Klient
przed wysyłaniem liczy cały SHA-256, następnie czyta każdą część dla Content-MD5
i ponownie dla streamu PUT: w normalnym uploadzie trzy pełne lokalne odczyty.
Resume download ponownie hashuje lokalny potwierdzony prefiks; nie pobiera go
ponownie z sieci. Nie ma pełnego dodatkowego odczytu filmu na preview po uploadzie.

Czas: weryfikacja/polling nie mają deadline 5 min. Pojedyncze RPC, idle read,
podpis i retry mają ograniczenia; po wyczerpaniu retry użytkownik może wznowić.
Download ma idle timeout 30 s i checkpoint. Leasing workera: 90 s, renewal 15 s.
Retencja wznowienia domyślnie 7 dni, konfigurowalna do 30 dni. Operator musi
dopasować retencję MinIO do tej polityki; przykład provider cleanup to 192h/1h.

Konfiguracja operatora: migracje do `20261013_0016`, backend przed klientem;
co najmniej jeden worker; identyczne globalne limity między instancjami;
MinIO bucket-scoped uprawnienia multipart, publiczny signing origin/TLS,
pojemność/quota/alerty; Caddy PUT i query bez zmian, body limit >= rozmiar części,
streaming i sensowne idle timeouts. Nie trzeba podnosić limitu JSON API do 100 GB.
Podpis PUT nie ogranicza rozmiaru body: złośliwy nadawca może zużyć tymczasowe
storage mimo odrzucenia przy końcowej weryfikacji; operator musi stosować quota.
Nie zmieniono działającej infrastruktury ani produkcyjnych danych.

## Pomiary przed i po

Lokalne odizolowane usługi, syntetyczny workload, bez ruchu produkcyjnego.
Wyniki nie są prognozą czasu 100 GB. Dane i receipts:
[large-file-transfers-2026-10-13/](large-file-transfers-2026-10-13/).

| Weryfikacja/publikacja 16 MiB, 3 powtórzenia | Legacy mediana | Multipart mediana |
| --- | ---: | ---: |
| Przyjęcie finalizacji | 125,712 ms | 14,012 ms |
| READY | 125,713 ms | 64,254 ms |
| Dodatkowy Python tracemalloc peak (nie RSS) | 10 601 764 B | 354 927 B |
| Pełny odczyt storage | 16 777 216 B | 16 777 216 B |
| Ponowna publikacja API→MinIO | 16 777 216 B | 0 B |
| Plikowy spool API | 16 777 216 B | 0 B |

Przygotowanie pliku/PUT jest poza tym pomiarem; nie jest to czas całego uploadu.
Globalnie najwyżej 4 weryfikacje (konfigurowalne); jeden reader/instancję.
Flint ma dwa istniejące sloty operacji plikowych i jedną część na transfer.
Limit SDK pool 16 i bounded RPC zmniejszają presję; nadal wymagany jest dobór
pul i liczby instancji do rzeczywistego ruchu. Nie wykonano pomiaru host RAM/RSS.

| Syntetyczna liczba WS, różne DeviceSession, rzeczywisty PG | SQL / okres 2 s przed→po | Mediana burst ms przed→po |
| --- | ---: | ---: |
| 100 | 100→1 | 64,887→14,106 |
| 500 | 500→1 | 278,258→23,286 |
| 1000 | 1000→1 | 515,756→32,823 |

Trzy powtórzenia, zsynchronizowany burst, 1000 różnych rekordów urządzeń,
jedno konto; **nie 1000 fizycznych połączeń WebSocket**. Naturalny jitter może
utworzyć więcej batchy. Koszt PG opisano liczbą SQL i wall time; nie wykonano
osobnego profilowania CPU PostgreSQL. Rzeczywisty pojedynczy WS przy domyślnym
guard 2 s zamknął się po logout w **2056,461 ms**. Nie zastąpiono autoryzacji cache.

Outbox: podczas wymuszonego oczekiwania Redis 250 ms otwarte transakcje outbox
spadły **1→0**. Producer insert 4,431→4,476 ms, publisher wall 288,222→289,000 ms.
Pomiar potwierdza skrócenie transakcji, nie poprawę latency producenta. Session
advisory lock wymaga direct PostgreSQL albo session pooling, nie transaction
pooling PgBouncer. Ambiguous ACK może dać duplikat, dlatego replay/seq dedup pozostaje.

## Rzeczywiste wyniki i przegląd

- Baseline backend: **373 PASS**, exit 0, 106,41 s pytest.
- Końcowy backend: **391 PASS**, exit 0, 238,41 s pytest, branch coverage **95,82%**
  przy wymaganym >=90%; proces z Docker startup 256,886 s.
- Końcowy `cargo test --workspace`: **exit 0**, 95,058 s. Testy wymagające
  natywnego/device/fixture środowiska pozostały jawnie ignored; nie zaliczono ich do PASS.
- Rzeczywisty Rust–FastAPI–MinIO: **1 PASS**, exit 0, 19 MiB multipart,
  1 MiB legacy i sprawdzony resumable download. Fixture test uruchomiono jawnie `--ignored`.
- Durable intent/expiry/worker/budget: **41 PASS**, exit 0; targeted suite przed pełną suite.
- Ruff format/check: PASS, Pyright: 0 errors/warnings; `alembic check`: brak drift;
  generated OpenAPI parity i produkcyjny przykład Compose: exit 0.
- Android: `cargo metadata --locked --offline --no-deps` exit 0; to sprawdzenie
  manifest/lockfile, **nie native build ani test Android**.

Dwa niezależne read-only przeglądy: zgodność z wymaganiami oraz standardy i
security/integrity. Immutable v3 patch SHA-256:
`e3a2f5627030e789437eb41a6d78359661cdc55e7a80470f615787e58b8ea08b`.
Oba zakończyły się bez potwierdzonych blockerów. Poprawiono trzy wcześniejsze
findings: truncation wcześniej zwróconego downloadu, discard zależny od sieci,
cleanup logically deleted multipart po READY. Regression tests sprawdzają poprawki.

### Nieudane próby zachowane w receipts

Pierwsze multipart tests wykryły FK flush order. Początkowe kompilacje Rust wykryły
przeniesiony progress callback i brak importu. Regresja checkpoint miała zbyt
szybki fixture, który nie otrzymywał progress; checkpoint raportuje teraz progress.
Szerszy workspace ujawnił istniejące uszkodzone headless przykłady/mock routes;
naprawiono harness i ponownie wykonano workspace z exit 0.

Pierwsza pełna backend suite zawisła przy cancellation workera w świeżym asyncpg
checkout podczas TestClient shutdown; diagnostyczny proces zakończono exit 137.
Własność/shield claim i cleanup oraz regresja naprawiły problem. Kolejna suite
384 PASS/3 FAIL ujawniła stare stałe migration head i fake resources; poprawiono
oczekiwania do aktualnego kontraktu i ostateczne 391 testów przeszło.

Eksperymentalny prefix janitor nie przeszedł na rzeczywistym MinIO, ponieważ
ta wersja listuje multipart tylko po dokładnym kluczu; nie dostarczono nieskutecznego
CLI. Zastąpiono lukę trwałym intent i exact-key adoption/cleanup; realny test przeszedł.
Początkowe benchmark commands miały niewłaściwy path/read permission/PYTHONPATH;
retained FAIL to błędy przygotowania, nie wyniki pomiaru. Próba formatowania nowych
modułów z edition 2024 była błędna — repo używa edition 2021. Właściwy scoped check
przeszedł. `cargo fmt --all --check` ujawnił szeroki istniejący formatting debt
w niezmienionych modułach (m.in. packaging/windows-version-resource.rs oraz
android/mobile_media.rs, potwierdzone również w bazowym feca855); nie wykonano
niepowiązanego repo-wide format refactoringu. Ten FAIL pozostaje jawny.

## Pozostałe ograniczenia

Największy nowy realny multipart roundtrip: 19 MiB. Brak realnego testu 10/50/100 GB,
restartu komputera ani 1000 socket load testu. Nie wykonano Windows native build,
Android native build/device ani fizycznej akceptacji Linux GUI. Wspólny kod Rust
przeszedł na Linux. Realny Caddy/public TLS/CORS i upływ retencji 192h wymagają
akceptacji operatora. Nie uruchamiano testów release/updater ani GitHub Actions.

Pobrany oficjalny digest MinIO był niedostępny przez registry; użyto przygotowanego
lokalnego obrazu z rzeczywistym MinIO RELEASE.2025-09-07T16-13-09Z oraz SDK 7.2.20.
PG/Redis/LiveKit w test Compose są digest-pinned. To nie jest attestation oficjalnego
obrazu MinIO. Dostarczone receipts mają provenance `local-process`, nie hosted CI.

Monitoring counters są process-local; aktywne globalne gauge nie powinny być sumowane
między replikami. Retry parts są client-reported. Direct-MinIO ingress throughput
wymaga metryk MinIO. Legacy completion zachowuje spool/re-upload; oszczędności
dotyczą v2. Streaming remote playback nie został dodany. Operator powinien wykonać
100 GB acceptance dopiero na wystarczająco pojemnym środowisku i za odrębną zgodą.

## Repozytorium

Testowana treść źródeł jest identyczna z reviewed v3; kolejne commity dokumentują
wyniki i nie zmieniają wykonania kodu. Commity źródłowe:

```text
5cbcda19d2ee158ee6ed051092d85e0059c21b9c feat(storage): add durable multipart transfers and shared resource budgets [skip ci]
abba9bf844960e9e13387ebab9c367c8a0c6188e feat(client): resume streamed uploads and verified Range downloads [skip ci]
6ffeeb47f40a05f57a98ba2e7df1e8f99e46aab7 docs(deploy): configure multipart capacity and stale-part retention [skip ci]
```

PR do `integration`: [#181](https://github.com/socir9/OrbitChat/pull/181).
Ostateczny stan merge i merge SHA są dostępne w metadanych PR oraz końcowej
odpowiedzi zadania. Krytyczne lokalne testy i oba review nie mają blockerów;
nie jest to zgoda na deployment produkcyjny.
Nie usunięto istniejących `client/artifacts/`, branchy, worktree ani danych użytkowników.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo metadata --manifest-path screenshare/android/Cargo.toml --locked --offline --no-deps --format-version 1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/android-lock-validation.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e COVERAGE_FILE=/tmp/.coverage backend-test pytest -q -W error -p no:cacheprovider -o faulthandler_timeout=45 --tb=short --cov=orbitchat --cov-branch --cov-fail-under=90 --cov-report=term:skip-covered --cov-report=json:/evidence/large-transfer-coverage-final.json",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/backend-full-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e COVERAGE_FILE=/tmp/.coverage backend-test pytest -q -W error -p no:cacheprovider --tb=short --cov=orbitchat --cov-branch --cov-fail-under=90 --cov-report=term:skip-covered --cov-report=json:/evidence/large-transfer-coverage.json",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/backend-full-first.json",
      "reason": "Actual process exit 137; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e COVERAGE_FILE=/tmp/.coverage backend-test pytest -q -W error -p no:cacheprovider -o faulthandler_timeout=45 --tb=short --cov=orbitchat --cov-branch --cov-fail-under=90 --cov-report=term:skip-covered --cov-report=json:/evidence/large-transfer-coverage.json",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/backend-full-worker-fixed.json",
      "reason": "Actual process exit 1; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/baseline.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_shared_upload_budget.py tests/integration/test_uploads_api.py tests/integration/test_upload_streaming_api.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/budget-legacy-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_multipart_orphans.py tests/unit/test_foundation_faults.py tests/unit/test_upload_no_scanner.py tests/unit/test_moderation_unit.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/corrected-fixtures-orphan.json",
      "reason": "Actual process exit 1; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_multipart_api.py tests/integration/test_reliability_batches.py tests/unit/test_foundation_faults.py tests/unit/test_upload_no_scanner.py tests/unit/test_moderation_unit.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/durable-intent-regressions.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_multipart_orphans.py tests/integration/test_multipart_api.py tests/integration/test_reliability_batches.py tests/unit/test_multipart_adapter.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/expiration-orphans-pg-faults.json",
      "reason": "Actual process exit 1; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -v /workspace/work/large-transfers:/transfer-work:ro backend-test python /transfer-work/final_checks.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/final-static-contract-migrations.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/guard_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/guard-before-pythonpath.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/guard_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/guard-before-readable.json",
      "reason": "Actual process exit 1; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/guard_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/guard-before.json",
      "reason": "Actual process exit 2; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/guard_benchmark.py --mode after",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/guard-distinct-after.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/guard_benchmark.py --mode before",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/guard-distinct-before.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -v /workspace/OrbitChat/server/migrations:/app/migrations:ro -e PYTHONPATH=/app/src migrate-test alembic upgrade head",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/migrate-budget.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -v /workspace/OrbitChat/server/migrations:/app/migrations:ro -e PYTHONPATH=/app/src migrate-test alembic upgrade head",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/migrate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider tests/integration/test_multipart_api.py tests/integration/test_upload_no_scanner_api.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/multipart-first.json",
      "reason": "Actual process exit 1; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_multipart_api.py tests/integration/test_upload_no_scanner_api.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/multipart-second.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/outbox_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/outbox-after.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro backend-test python /transfer-evidence/outbox_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/outbox-before.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose --env-file deploy/server.env.example -f compose.production.example.yaml config --quiet",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/production-example-config.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib real_fastapi_minio_rust_transfer_roundtrip --timings -- --ignored --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/real-rust-api-minio-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib real_fastapi_minio_rust_transfer_roundtrip --timings -- --ignored --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/real-rust-api-minio-first.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -s -W error -p no:cacheprovider --tb=short tests/integration/test_reliability_batches.py tests/integration/test_realtime.py tests/unit/test_realtime_unit.py tests/unit/test_realtime_publisher_faults.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/reliability-revocation-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider --tb=short tests/integration/test_multipart_api.py tests/integration/test_shared_upload_budget.py tests/integration/test_upload_no_scanner_api.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/reviewed-multipart-budget-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --manifest-path screenshare/Cargo.toml --all -- --check",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-format-final.json",
      "reason": "Exit 1: existing repo-wide formatting debt outside this scope, confirmed in base feca855. New transfer modules pass scoped edition-2021 rustfmt. No runtime blocker."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-full-workspace-diagnostics.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-full-workspace-examples.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-full-workspace-fixtures.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-full-workspace-repaired.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-full-workspace.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network:: --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-multipart-first.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network::api::transfer_tests --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-resume-regressions-first.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network::api::transfer_tests --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-resume-regressions-second.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network:: --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-reviewed-regressions.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare backend::tests:: --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-snapshot-regressions.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "rustfmt --edition 2021 --config skip_children=true --check screenshare/src/network/multipart.rs screenshare/src/network/resumable_download.rs screenshare/src/network/transfer_tests.rs screenshare/examples/support/profile.rs",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-transfer-format-edition2021.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "rustfmt --edition 2024 --config skip_children=true --check screenshare/src/network/multipart.rs screenshare/src/network/resumable_download.rs screenshare/src/network/transfer_tests.rs screenshare/examples/support/profile.rs",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-transfer-format.json",
      "reason": "Exit 1: command used edition 2024; repository uses 2021. Correct edition-2021 scoped command actually exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network:: --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-transfers-second.json",
      "reason": "Actual process exit 101; historical failed attempt retained. See failure analysis above; final critical suites rerun with exit 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml -p screenshare --lib network:: --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-transfers-third.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-workspace-final-candidate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --workspace --timings -- --test-threads=1",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/rust-workspace-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e PYTHONPATH=/app/src:/app -v /workspace/work/large-transfers:/transfer-evidence:ro -v /workspace/work/large-transfers/bench-results:/results backend-test python /transfer-evidence/transfer_benchmark.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/transfer-measurements.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e COVERAGE_FILE=/tmp/.coverage backend-test pytest -q -W error -p no:cacheprovider -o faulthandler_timeout=30 --cov=orbitchat --cov-branch --cov-report=term:skip-covered tests/unit/test_multipart_worker.py tests/integration/test_foundation.py",
      "environment": "Codex Cloud Linux x86_64 / isolated headless Docker; source checkout; local-process receipt, no hosted CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/worker-checkout-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — cargo test --manifest-path screenshare/Cargo.toml --workspace on native Windows",
      "environment": "Unavailable or explicitly excluded environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No Windows executor or physical desktop attached"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN — physical Linux desktop transfer/preview/Save acceptance",
      "environment": "Unavailable or explicitly excluded environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Headless-only environment; no GUI/device access"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — Android native cargo/Gradle build and device acceptance",
      "environment": "Unavailable or explicitly excluded environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Android metadata/lock validation only; no device/native build in this task"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "NOT RUN — end-to-end actual 100 GB transfer and machine reboot",
      "environment": "Unavailable or explicitly excluded environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Explicit user prohibition on creating 100 GB in this constrained cloud; metadata and smaller actual transfers used"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN — GitHub Actions and production deployment",
      "environment": "Unavailable or explicitly excluded environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Explicit user prohibition; local tests used, no updater/release publication"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node .github/scripts/test-evidence.mjs validate /workspace/work/large-transfers/pr-event.json",
      "environment": "Local Node process; structure validation only, no CI authority",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/large-file-transfers-2026-10-13/pr-evidence-validation.json"
    }
  ],
  "limitations": [
    "Receipts are local-process provenance; PR text is self-reported and does not establish hosted CI evidence.",
    "No actual 100 GB transfer, 1000 physical WebSockets, native Windows/Android or physical Linux GUI acceptance.",
    "Prepared actual MinIO release image used because canonical registry digest was unavailable; no official image attestation.",
    "No production changes, GitHub Actions, release/updater or antivirus execution.",
    "Repo-wide rustfmt fails on existing unrelated formatting debt; scoped new-module check passes with repository edition 2021.",
    "Real Caddy/public TLS, 192h provider retention and infrastructure quotas require operator acceptance."
  ]
}
```
