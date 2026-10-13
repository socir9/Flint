# OrbitChat — backend remediation, 13 października 2026

Baza: pobrany aktualny `origin/integration`,
`5d4f510cd5e3526188ce4a38411c6eba705c3837`.
Gałąź: `fix/backend-reliability-2026-10-13`.
Zakres: backend, kontrakt kompatybilnego Range i **przykłady** deploymentu.
Nie zmieniono GitHub Actions, działającego serwera, DNS, Caddy, danych,
poświadczeń produkcyjnych, release ani updatera. Wszystkie commity używają `[skip ci]`.

## Tabela zmian

Ścieżki modułów w tabeli są względne wobec `server/src/orbitchat/`, chyba że wskazano inaczej.
`ALREADY FIXED` odnosi się do konkretnego istniejącego mechanizmu, a nie całego wiersza.

| Tier | Problem | Plik/funkcja | Status przed zmianą | Wykonana poprawka | Wynik testu | Efekt |
|---|---|---|---|---|---|---|
| S | S1: spool i read-only | `compose.production.example.yaml`, `uploads/spool.py`, `uploads/service.py` | CONFIRMED: brak mountu spool; tmpfs zapisany jako osobne elementy YAML | Dyskowy named volume, UID/GID 10001, poprawny tmpfs; rezerwacja liczby i bajtów operacji, próg wolnego miejsca, kontrola podczas zapisu | 9 PASS w UID10001/read-only; 28 PASS celowanych testów spool/upload | Przygotowanie, completion, transfer oryginalnych bajtów, Range i usuwanie działają; brak małego limitu pliku |
| S | S2: ClamAV | `deploy/server.env.example`, Compose, `uploads/scanner.py` | CONFIRMED: przykład wymuszał ClamAV bez potwierdzonych limitów; backend domyślnie disabled | Przykład świadomie używa disabled/not_scanned; scanner opt-in przez profil; VERIFIED=false; ustawienia env_file respektowane | Walidacja Compose PASS; testy scanner fail-closed w zestawie; rzeczywisty daemon NOT RUN | Nie poświadczono limitów nieuruchomionego skanera; nie zmieniono działającej polityki produkcji |
| A | A1: N+1 uprawnień | `permissions/service.py`, `messages/service.py`, `communities/channel_service.py`, `messages/search.py` | CONFIRMED | Wsadowe członkostwa/role/override; kontekst dla kanałów i serwerów w obrębie operacji; odczyt wiadomości, pinów i autorów reakcji bez wyliczania odbiorców | 44 PASS celowanych testów; rozszerzona macierz obejmuje timeout administratora i ban | 100 odbiorców: 400→5 SQL; 20 kanałów: 84→5 SQL; brak długotrwałego cache autoryzacji |
| A | A2: blokada wiadomości | `messages/service.py:create` | CONFIRMED: FOR UPDATE także bez slowmode | Współdzielona blokada kanału chroni ustawienia/usunięcie; advisory lock tylko dla autora z aktywnym slowmode bez bypass | 30 PASS messages/realtime; test dwóch autorów przy trzymanej współdzielonej blokadzie; istniejące retry/conflict/slowmode | Brak wyłącznej serializacji kanału; atomowy slowmode, idempotencja i kolejność strumieni pozostają |
| A | A3: outbox/fanout | `realtime/outbox.py`, `publisher.py`, `adapters/redis.py` | CONFIRMED | Posortowane wsadowe upsert+RETURNING, ten sam atomowy przydział pojedynczy; Redis pipeline; round-robin odbiorców i ograniczony backoff | Replay/reconnect/queue/failure tests PASS; mieszane single→single→bulk→single i rollback; przerwanie po pierwszej publikacji | Fanout 100: 202→2 SQL; trwały outbox pozostaje źródłem prawdy |
| A | A4: limity auth | `auth/service.py`, `config.py` | CONFIRMED: limit pary IP+identyfikator można było omijać rotacją jednego składnika; fail-closed/HMAC ALREADY FIXED | Oddzielne limity IP i konta/tokenu, rodziny sesji refresh, globalnej rejestracji; szerszy konfigurowalny budżet IP | 33 PASS auth/range; regresje rotowanych nazw, IP, tokenów i globalnej rejestracji PASS | Identyfikatory pozostają HMAC; błąd Redis nadal zamyka auth |
| A | A5: disk/storage | `uploads/spool.py`, `uploads/orphans.py`, `adapters/storage.py`, `infra/minio/README.md` | CONFIRMED dla zasobów spool i orphanów po crash/replayed POST; metadata cleanup ALREADY FIXED | Budżet process-local, próg wolnego miejsca, metryki; ograniczony dry-run sweep z grace>=1 dzień i fencing lock; przykład quota bucketu | Testy pojemności, zamykania pliku i zachowania referenced/quarantined/recent keys PASS | Bez limitu aplikacyjnego zwykłego załącznika; operator ustala fizyczną pojemność |
| A | A6: unieważnianie WS | `api/dependencies.py`, `realtime/gateway.py` | CONFIRMED: po handshake tylko expiry JWT | Co 2 s ponowna autoryzacja sesji/konta/password epoch; fail-closed przy DB failure; owned/shielded check i teardown wszystkich workers | Dwa urządzenia: logout, logout-all, terminate, hasło, disabled account; coverage-enabled regresje 32 PASS | HTTP i WS używają tego samego stanu autoryzacji; JWT nie zapewnia dostępu po revocation |
| B | B1: heartbeat presence | `presence/service.py:heartbeat` | CONFIRMED: powtarzane SQL i status event przy każdym heartbeat | TTL urządzenia odnawiany zawsze; publikacja przy zmianie agregatu lub odnowieniu expires_at po połowie TTL | Realtime multi-device/Invisible i regresja suppression/renewal PASS | W obrębie TTL brak powtarzanego fanoutu SQL; kontrakt expires_at zachowany |
| B | B2: polling/telemetry | `realtime/publisher.py`, `core/metrics.py` | CONFIRMED dla braku backoff/telemetrii; idle polling zachowany po analizie | Fair processing, error backoff, pending count najwyżej co 5 s, próby/ponowienia/lag | Retry/fairness/ambiguous pipeline failure PASS | 100 ms bazowy polling zachowany dla producentów z innych procesów; nie dodano opóźnienia do pustej kolejki |
| B | B3: Range | `api/uploads.py`, `uploads/ranges.py`, adapter storage, `contracts/openapi.yaml` | CONFIRMED: wyłącznie pełny transfer | Pojedynczy zakres prefix/suffix/open-ended; 206/Content-Range i 416; pełny transfer oraz If-Range fallback; każdorazowa autoryzacja | 33 PASS auth/storage/range; 8 PASS na ograniczonym koncie MinIO; kontrakt w pełnym zestawie | Strumień z MinIO, 64 KiB reads, bez całego filmu w RAM; oryginalne bajty |
| B | B4: middleware body | `core/middleware.py:_body_within_limit` | CONFIRMED: bytearray i końcowa kopia | Liczenie fragmentów przed kopiowaniem, reuse pojedynczego fragmentu, jeden join dla wielu | 17 PASS foundation/metrics/capacity; stream overflow i reuse tests PASS | Dodatkowa pamięć 1 MiB body: ~2.1 MiB→1.3 KiB single / ~1.06 MiB chunked |
| B | B5: unread COUNT | `messages/service.py:unread_state` | MEASURED, brak uzasadnienia przebudowy | Kod zachowany; istniejący indeks scope/cursor ALREADY FIXED | EXPLAIN ANALYZE 50k rekordów: 8.787 ms; po zmianach 8.221 ms bez modyfikacji COUNT | Brak nowego licznika/migracji i ryzyka synchronizacji przy delete/read-state |
| B | B6: listy | `relationships/service.py`, `media/calls.py:list` | CONFIRMED | Wsadowe summaries/participants/block queries; bez blokad user-row dla listy połączeń; format i kolejność odpowiedzi zachowane | 10 PASS relationships/calls; istniejące testy prywatności i blokad | 25 znajomych 26→2; rozmów 76→3; połączeń 100→3 SQL; bez zmiany kontraktu paginacji |
| B | B7: monitoring | `core/metrics.py`, `db/session.py`, `resources.py`, gateway/storage/spool | HTTP/authenticated metrics ALREADY FIXED, pozostałe brakowały | Ograniczone nazwy metryk, OTHER dla nieznanych metod; SQL latency/error, pool usage/timeouts, WS, spool i outbox | Foundation/metrics PASS; realny SQL error i wyczerpanie puli w pełnym zestawie | Brak etykiet user/path/query/filename; storage latency obejmuje stat, nie całe pobieranie strumienia |
| B | B8: MinIO privilege | Compose, `infra/minio/api-policy.example.json`, acceptance script | CONFIRMED: API używało root | Oddzielny user bucket-scoped; tylko initializer ma root; polityka obejmuje bucket i potrzebne operacje multipart | 8 PASS: upload/download/delete; AccessDenied create/obcy bucket; lista bucketów filtrowana przez MinIO | Nie zmieniono ani nie rotowano poświadczeń produkcyjnych |
| C | Config dev/prod i instrukcje | `config.py`, przykłady deploymentu, deployment docs | Strict production validation ALREADY FIXED; przykłady były sprzeczne | Ujednolicenie scanner/spool/MinIO docs; zachowano walidację hosta/TLS/secrets; nie dodano staging o słabszej walidacji | Config/production HSTS/Compose PASS | Konfiguracja istniejącej produkcji pozostaje poza zakresem |
| C | Alembic revision drift | `api/health.py`, test downgrade | CONFIRMED: ręcznie kopiowany head i stare założenie testu | Wymagana rewizja z ScriptDirectory; test sprawdza rzeczywisty head sprzed nieudanego downgrade | 15 PASS foundation/migration; brak nowej migracji | Dodanie migracji nie wymaga ręcznej aktualizacji stałej API |
| C | Duże moduły | Usługi | Brak uzasadnienia szerokiego refaktoringu | Wydzielono tylko range parsing, spool capacity i ograniczony orphan sweep | Celowane regresje i pełny smoke | Zachowano FastAPI/SQLAlchemy i istniejące API |
| D | Zachowanie działających mechanizmów | auth/messages/realtime/storage | ALREADY FIXED: Idempotency-Key, trwały outbox/replay, token hashing/rotation, Argon2, roles/overrides, trigram, keyset, file authorization | Bez przepisywania tych mechanizmów | Zestaw regresyjny | Brak przepisania na Rust/Go/TypeScript |

## Wydajność

Pięć powtórzeń, syntetyczne dane, lokalny PostgreSQL, rozgrzany cache i jeden proces;
nie są to wyniki load-testu produkcji. Przed i po użyto tego samego przygotowanego
środowiska. Dla list porównano oryginalne klasy z `5d4f510` i aktualne w tym samym
procesie/zbiorze. Zapytania policzono `before_cursor_execute`.

| Operacja | SQL przed→po | Mediana ms przed→po |
|---|---:|---:|
| Uprawnienia, 100 odbiorców | 400→5 | 100.845→3.159 |
| Lista 20 kanałów | 84→5 | 22.493→1.912 |
| Outbox, 100 odbiorców | 202→2 | 62.213→9.358 |
| Lista 25 znajomych | 26→2 | 8.088→1.435 |
| Lista 25 rozmów | 76→3 | 21.710→2.001 |
| Lista 25 połączeń | 100→3 | 29.495→1.277 |

Tracemalloc mierzył **dodatkowe** alokacje middleware, po utworzeniu wejściowych
fragmentów. Dla 1 MiB single chunk: 2,098,146→1,336 B. Dla fragmentów 16 KiB:
2,100,087→1,055,089 B. Body nadal jest w pełni ograniczone i buforowane przed
wywołaniem endpointu; nie jest to przebudowa ASGI na obsługę bez buforowania.

Potential regressions: ograniczenie auth per konto może utrudniać logowanie
podczas celowego ataku na to konto; IP ma osobny większy budżet. Rezerwacje spool
są process-local i konserwatywnie odejmują jeszcze zarezerwowane bajty od wolnego
miejsca: przy presji mogą zwrócić retryable 503 wcześniej. Przy wielu workerach
należy podzielić budżety i stosować wspólny filesystem quota. Kontrola WS dodaje
jedno zapytanie na aktywne połączenie co 2 s (konfigurowalne 0.05–10 s). Shared
channel locks nadal blokują zmiany ustawień/usunięcie do commit; sekwencje outbox
muszą serializować wspólnych odbiorców. Redis+SQL pozostaje at-least-once:
niejednoznaczna awaria pipeline/commit może powtórzyć zdarzenie, a istniejąca
sekwencja/event_id/replay umożliwia deduplikację. Nie obiecano exactly-once.

## Środowisko i odtwarzanie

Linux w Codex Cloud; Python 3.12.13/Alpine, UID10001. Zablokowane zależności
z `uv.lock`. PostgreSQL/Redis/LiveKit mają digest z `compose.test.yaml`.
Rejestr odrzucił pobranie przypiętego MinIO i mirroru. Wykorzystano przygotowane
lokalne obrazy MinIO RELEASE.2025-09-07T16-13-09Z (Go1.24.6) i mc
RELEASE.2025-08-13T08-35-41Z. Nie zweryfikowano zgodności digestu tego lokalnego
obrazu z obrazem produkcyjnym. Override nie uruchamia usług hosta ani test API
publisher konkurującego z pytest na tej samej bazie.

[Ewidencja](backend-remediation-2026-10-13/receipts.json),
[pomiar przed](backend-remediation-2026-10-13/benchmark-before-clean.json),
[pomiar po](backend-remediation-2026-10-13/benchmark-verified.log),
[pomiar pamięci](backend-remediation-2026-10-13/body-benchmark-verified.log).
Obok zapisano dokładne skrypty pomiarowe, oryginalne klasy bazowe, Dockerfile z
build-only CA mount oraz override testowy. Absolutne ścieżki `/workspace` i
`/evidence` w tych artefaktach odpowiadają tej sesji; przy odtwarzaniu należy je
przepiąć do własnego checkoutu. Dane/hasła w Compose są wyłącznie fixtures testowymi.

Pomiar `_body_within_limit` porównuje oryginalną klasę z aktualną.
`PYTHONPATH=/app/src` w override jest wymagany dla skryptów spoza pytest,
żeby badały source checkout zamiast starego kodu z zainstalowanego wheel.
Pytest używa tego samego source przez `pythonpath` w pyproject.

## PASS / FAIL / NOT RUN

PASS: końcowy zestaw **373 PASS / 0 FAIL**, exit 0, **97.12%** statement+branch coverage
(wymagane >=90%); Ruff, format i Pyright **PASS**, exit 0. Końcowy smoke, Alembic check
i parity wygenerowanego OpenAPI **PASS**, exit 0. Celowane komendy i finalne
receipts poniżej. Po pełnym zestawie usunięto jeszcze fanout z dwóch access-only
odczytów: piny i autorzy reakcji; **12 PASS**, exit 0, Ruff/format/Pyright PASS.
Pełnego zestawu nie powtarzano dla tej zmiany, a wynik373 dotyczy stanu przed tym
ostatnim odczytowym follow-up. FAIL z historii pozostaje jawny:

- Bazowy zestaw: **349 PASS / 2 FAIL**, exit 1. Nieaktualny test hosta LiveKit i
  oczekiwanego head po atomowo odrzuconym downgrade; poprawione, 15 PASS, exit 0.
- Pierwszy wspólny benchmark/test fixture: deadlock z TRUNCATE; pomiary przeniesiono
  do osobnego, sekwencyjnego uruchomienia. Nie użyto błędnego pomiaru.
- Setup: błędny `compose run --no-build`, brak uprawnień do plików w fixture image,
  brak curl w lokalnym MinIO i wget próbujący użyć proxy dla localhost. Poprawiono
  wyłącznie środowisko testowe, bez zmian sieci produkcji/wyłączenia TLS.
- Pierwsza próba nowych regresji: **19 PASS / 1 FAIL** (fixture używała
  niezarejestrowanego typu zdarzenia); zmieniono fixture na istniejący `server.updated`.
- Pierwszy zakres revocation: **8 PASS / 2 FAIL**, wykryty realny wyciek połączenia.
  Teardown oraz owned check naprawione; nie wyciszono ostrzeżeń.
- Pierwszy końcowy zestaw: **365 PASS / 7 FAIL**, exit 1, 96.46% coverage.
  Jeden wyścig cancellation oraz sześć atrap nieobsługujących opcjonalnej telemetrii.
  Poprawiono lifecycle i signature fixtures; celowany przebieg z coverage: **32 PASS**, exit 0.
- Review wykrył single→single/single→bulk duplicate sequence z autoflush=False.
  Przydział obu ścieżek ujednolicony; regresja bez caller-managed flush i rollback PASS.
- Test scope MinIO: pierwsza fixture niewalidowany SecretStr; druga błędnie zakładała,
  że list_buckets musi odmówić zamiast filtrować listę. Poprawiono fixture/oczekiwanie
  do rzeczywistej semantyki, bez rozszerzenia polityki. Finalnie **8 PASS**, exit 0.
- Pierwsze skrypty poza pytest ładowały stary wheel, a pierwszy fixture list benchmarku
  miał błędną nazwę direct_key. Odrzucono te pomiary; poprawiono PYTHONPATH i fixture.
- Pierwszy lint/typecheck zgłaszał format/importy, typy kwargs/callbacks i niejawne sety;
  poprawione. Nie wyłączono reguł Ruff/Pyright.

NOT RUN: GitHub CI (jawny zakaz użytkownika), rzeczywisty ClamAV daemon i jego
limity/EICAR/oversize probes, produkcyjne wdrożenie, natywne Windows, Android,
fizyczne desktopowe urządzenia i pełne testy UI Flint/ScreenShare. Nie zmieniono
kodu klienta; dotychczasowy pełny download 200, kształt obiektów i realtime v1
pozostają kompatybilne. Backend contract tests obejmują aktualny OpenAPI/realtime.
Nie twierdzimy, że sprawdzono natywne renderowanie filmu ani pobieranie Range przez
konkretny klient Windows/Android. Sweep orphanów sprawdzono na syntetycznych
starych timestampach i metadata mocks; rzeczywiste stare obiekty produkcji są
poza zakresem i najpierw wymagają dry-run.

## Review

Dwie niezależne osie zgodnie z `code-review`: Standards i Spec. Pierwszy immutable
patch SHA256 `5c706b10da558c9eb1dfea9a9c11919050c049d86277bc158f92b97cf824a3ba`.
Standards: blocker cancellation checkout. Spec: blocker mieszanych przydziałów
single/bulk. Oba naprawiono. Re-review immutable patch
`b79e36375409f8eb6db97cebf3be8587288a2ff55bcda3b4c011144348df120b`: obie osie
potwierdziły usunięcie blockerów i brak nowych w tych poprawkach. Review read-only
nie zastępuje wyników wykonanych testów.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e COVERAGE_FILE=/tmp/.coverage backend-test pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90 --cov-report=term:skip-covered --cov-report=json:/evidence/coverage-final.json",
      "environment": "Codex Cloud / isolated Docker, source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/final-suite-verified.log",
      "reason": "Actual process exit_code=0; local-process receipt, no hosted CI provenance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test /bin/sh -ec 'pytest -q -W error -p no:cacheprovider tests/integration/test_message_pins.py tests/integration/test_message_interactions.py tests/unit/test_message_service_defensive.py && ruff check --no-cache src tests scripts && ruff format --check --no-cache src tests scripts && pyright'",
      "environment": "Isolated Codex Cloud Docker / source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/read-only-final.log",
      "reason": "Process exit_code=0; final access-only pins/reaction follow-up:12 PASS, Ruff/format/Pyright PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm -v /workspace/OrbitChat/server:/source:ro -w /source orbitchat-remediation-test /bin/sh -ec 'ruff check --no-cache src tests scripts && ruff format --check --no-cache src tests scripts && pyright'",
      "environment": "Codex Cloud / isolated Docker, source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/final-static-verified.log",
      "reason": "Actual process exit_code=0; local-process receipt, no hosted CI provenance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm backend-test /bin/sh -ec 'python /evidence/smoke.py && alembic check && python scripts/export_openapi.py --output /evidence/openapi.final.yaml && diff /contracts/openapi.yaml /evidence/openapi.final.yaml'",
      "environment": "Isolated Codex Cloud Docker; real dependencies",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/final-smoke-contract-migrations.log",
      "reason": "Process exit_code=0: readiness/auth/metrics smoke, alembic check and generated OpenAPI parity"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml -f /workspace/work/backend-remediation/readonly.yaml --profile test run --no-deps --rm backend-test pytest -q -W error -p no:cacheprovider tests/integration/test_upload_no_scanner_api.py tests/unit/test_spool_capacity.py",
      "environment": "Codex Cloud / isolated Docker, source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/readonly-upload.log",
      "reason": "Actual process exit_code=0; local-process receipt, no hosted CI provenance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/backend-remediation/compose.override.yaml --profile test run --no-deps --rm -e ORBITCHAT_MINIO_ACCESS_KEY=remediation-api -e ORBITCHAT_MINIO_SECRET_KEY=remediation-test-only-storage-password-32 backend-test pytest -q -W error -p no:cacheprovider scripts/test_storage_identity.py tests/integration/test_upload_no_scanner_api.py",
      "environment": "Codex Cloud / isolated Docker, source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/service-identity-verified.log",
      "reason": "Actual process exit_code=0; local-process receipt, no hosted CI provenance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose --env-file deploy/server.env.example -f compose.production.example.yaml config --quiet",
      "environment": "Codex Cloud / isolated Docker, source checkout",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/backend-remediation-2026-10-13/receipts.json",
      "reason": "Actual process exit_code=0; local-process receipt, no hosted CI provenance"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN — native Windows Python / pytest",
      "environment": "No Windows executor attached",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Only Linux Codex Cloud / Docker available"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN — native Flint/ScreenShare Range/media/device acceptance",
      "environment": "No physical/native Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Backend compatibility tested through HTTP/OpenAPI; no native desktop available"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN — physical Linux desktop/Android media acceptance",
      "environment": "Headless cloud executor",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No client code changed; no physical devices"
    }
  ],
  "limitations": [
    "GitHub Actions/CI explicitly NOT RUN",
    "Production deployment NOT RUN",
    "Running ClamAV attestation/EICAR/oversize NOT RUN",
    "Prepared local MinIO image used; official registry digest unavailable",
    "Local process output does not establish CI-produced provenance",
    "Physical Windows/Linux/Android client acceptance NOT RUN"
  ]
}
```

## Repozytorium

Branch: `fix/backend-reliability-2026-10-13`. Bazowy SHA podano na początku.
Source commits (przetestowana treść candidate, najnowszy pierwszy):

```text
26499b9c19100b3f367d98017dfbf2c5573f3f2d fix(deploy): align spool scanner and storage identity examples [skip ci]
cf2a2bfb0ced9bd4e346e2721cb1a8f88edb1413 perf(relationships): batch friend conversation and call lists [skip ci]
ee14bd60e42db0735ea47d6a60e34cba69a6b9c5 fix(auth): layer abuse limits and revoke active device streams [skip ci]
682016b74c6c34c803c3a1059efc8442ab40ac20 fix(storage): bound spool resources and stream authorized ranges [skip ci]
068285467c8e874d5a1e0e25c5772e15587b10dd perf(chat): batch permissions and transactional event fanout [skip ci]
```

PR i wynik merge są podawane w końcowym raporcie/PR.
Merge jest dopuszczalny wyłącznie po PASS krytycznych testów i braku blockerów.
Brak deploymentu/release niezależnie od merge.

## Pozostałe prace

Operator: filesystem quota/disk alerting, dobór bucket quota, harmonogram i
persisted cursor cleanup, provisioning existing MinIO service user, i walidacja
rzeczywistego ClamAV przed jego włączeniem. Nie dokonano automatycznej zmiany tych
zasobów. Monitoring jest process-local; scraper/aggregacja między procesami należy
do infrastruktury. Duże listy wciąż zachowują istniejący kontrakt listy; paginacja
wymaga oddzielnej skoordynowanej zmiany klienta. Cross-process low-latency outbox
notifications mogą zastąpić polling dopiero po walidacji nowego mechanizmu wake-up.
Staging z inną domeną wymaga osobnej świadomej polityki konfiguracji, nie osłabienia
walidacji produkcyjnej. Windows/Linux desktop i Android acceptance pozostają
oddzielne od testów backendu w Linux Docker.
