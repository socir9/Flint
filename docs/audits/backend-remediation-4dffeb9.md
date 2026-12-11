# Remediacja backendu OrbitChat / Flint

Baza `origin/integration` i audytu `4dffeb9afb1155222f80433ee3dff7d59f22b981`. Przypięty kod remediacji i końcowy build `87ad7023b6ad2c2de208df3be08c87626f125d41`. Gałąź lokalna `work/backend-remediation-4dffeb9`. Raport i tabele to osobny commit dokumentacyjny. W chwili odczytu GitHub wskazywał ten sam SHA integration, a #249 pozostawał zamknięty bez scalenia. Tag obrazu odczytanego podczas audytu to historyczny identyfikator wdrożenia. Podczas remediacji nie łączono się z produkcją. [GitHub PR #249](https://github.com/socir9/OrbitChat/pull/249).

## Wynik

W odizolowanym środowisku odtworzono start stosu, aktualizacje bezpieczeństwa i regresje backendu. Obraz kandydata zbudowano z pełnego frozen lockfile. Rozdzielona realizacja pełnej bramki wykonała **510 testów i 2 subtesty**, zero pominięć, błędów i porażek. Łączna metryka coverage dla linii i gałęzi wyniosła **94,77%** dla progu 90%. Pokrycie linii 96,13%, pokrycie gałęzi 89,08%. Ruff lint i format, Pyright, 42 testy sieci oraz trzy regresje narzędzi zakończyły się kodem zero. Kolekcja służyła wyłącznie do podziału wykonania i nie była liczona jako test.

Dostarczone pozycje, zmiany, pełne SHA, polecenia i surowe dowody są w [macierzy](backend-remediation-4dffeb9.csv). [Inwentarz](backend-remediation-4dffeb9-versions.csv) obejmuje wszystkie 38 pozycji audytu i zmienione przechodnie. Skan Python runtime i runtime + dev nie wykazał znanych podatności w wyeksportowanym zbiorze. Oddzielny skan obrazów nadal wykazał alerty poza końcowym obrazem API, w tym w obrazie testowym i zależnościach infrastruktury. Hosted CI pozostaje NOT RUN. Nie utworzono zdalnych commitów, PR ani wdrożeń.

## Zmiany i niezależny przegląd

- MinIO i mc są budowane z dostępnych, przypiętych digestów. Zachowano politykę bucketa i zbudowano aktualne cele w oddzielnym builderze bez odziedziczonego cache. Syntetyczny backup/restore zwrócił te same bajty. W końcowej próbie konto z polityką bucketa wykonało zapis i odczyt, a odczyt z bucketa kopii zapasowej pozostał niedostępny dla tego konta. Oryginalny brak obrazu i pierwsze problemy bootstrapu pozostają w dowodach. Utrzymywany obraz downstream jest kandydatem, a przykładowa konfiguracja nie zatwierdza migracji produkcji. [Dystrybucja MinIO](https://images.chainguard.dev/directory/image/minio/overview), [archiwum projektu Community](https://github.com/minio/minio).
- Pillow 13.0.0, Redis 8.8.6 i LiveKit 1.14.0 mają oddzielne zmiany. Redis zachował wpis po restarcie AOF, a dwie instancje SDK otrzymały autoryzowane tokeny i dostarczyły sztuczne audio. Odbiorca dostał ramkę przed ponownym dołączeniem i po nim. Ścieżki TLS klienta S3 i Twirp sprawdzono na lokalnej CA. Nie ma poświadczenia kompilacji własnego LiveKit użytego na produkcji. TURN w użytej konfiguracji nie był przedmiotem pozytywnej próby. [Pillow](https://pillow.readthedocs.io/en/stable/releasenotes/13.0.0.html), [Redis 8.8.6](https://github.com/redis/redis/releases/tag/8.8.6), [LiveKit 1.14.0](https://github.com/livekit/livekit/releases/tag/v1.14.0).
- Multipart oddaje połączenie przed odczytem statusu i podpisem, a po I/O ponownie sprawdza właściciela, dostęp i aktualny stan. Cleanup uzyskuje osobny claim i trwały wynik każdego transferu. Potwierdzono hipotezę o rollbacku zdrowego obiektu przed zmianą. Zablokowane I/O, timeout, utrata członkostwa, finalize i cancel mają regresje. Anulowanie zachowuje aktywną dzierżawę, chroniąc przed zbyt wczesnym sprzątaniem klucza. Tworzenie nieidempotentnej sesji w S3 nadal jest serializowane w SQL, wraz z adopcją sesji po utraconej odpowiedzi. I/O dłuższe niż dzierżawa stanowi granicę mechanizmu.
- Readiness normalizuje klasy sterowników i nie maskuje ogólnego `RuntimeError`. Odtworzono 500 na bazie, utrzymano mapę komponentów, sprawdzono realne zatrzymanie i przywrócenie testowego Redisa. Podczas tego zatrzymania również LiveKit mógł przekroczyć termin zdrowia. Udoskonalono także kontrakt Range, If-Range, 206, nagłówki integralności i 416.
- Realtime zachowuje format v1, sekwencje i bieżące sprawdzanie autoryzacji. Indeks jest dodatkiem do istniejącej tabeli i nie przepisuje payloadu. W retry-safe downgrade 0017 → 0016 usunięto tylko indeks. Próbę przeprowadzono także po symulowanym przerwaniu po `DROP INDEX`, zachowując dane fixture. Starszy obraz zgłosił 503 na 0017 i ponownie 200 po przywróceniu oczekiwanej rewizji.
- Dla mutacji wiadomości dodano licznik Redis wspólny dla konta na wielu urządzeniach. Zachowano powtórzenie istniejącego klucza bez opłaty. Błąd Redis w trybie obserwacyjnym jest raportowany, a w egzekwującym daje 503. Opcjonalne 429 zawiera Retry-After. Limit nie jest domyślnie egzekwowany. Histogramy tras wystawiają dane dla p95, a metryka kolejki obejmuje wiek najstarszego oczekującego zdarzenia. W Rust i Kotlin sprawdzono kontrakt i ścieżki błędów w źródłach. Natywne uruchomienia pozostają poza bramką.
- Duża lista członków dotychczas dawała pełną odpowiedź niezależnie od potrzeb klienta. Nowy endpoint dobrowolnie ogranicza rozmiar strony i zachowuje projekcję wpisu. Dotychczasowy endpoint pozostaje pełną listą. Kursor nowej ścieżki jest podpisany i związany z ID serwera.
- Kontrprzegląd prowadzono na dwóch osiach, standardy repo i zgodność ze specyfikacją. Uwagi o etapie S3, nieprzewidzianym wyjątku adaptera, powtórzeniu migracji, nagłówkach odtwarzania, budżecie i metodyce WS sprawdzono w kodzie i właściwych regresjach. Surowy przegląd znajduje się w `evidence/independent-review.md`.

## Pomiary

Test Linux w Docker Desktop na Windows, 6 vCPU i około 7,76 GiB VM. REST obejmował 30 tys. początkowych wiadomości, dwóch użytkowników, odpowiedź 50 elementów, trzy serie po 120 operacji na metodę i poziom współbieżności, osobno C1 i C8. Stan przed i po wykorzystywał te same wersje PostgreSQL, Redis i LiveKit. Zmienione obrazy aplikacji i bootstrap widać w metadanych. W głębokim HTTP wykonano 10 pomiarów po trzech rozgrzewkach na każdą głębokość. SQL EXPLAIN mierzył bazę oddzielnie. P95 to najbliższa ranga na połączonych surowych próbkach danej kategorii, bez gwarancji SLO.

| Przypadek | Baza | Kandydat |
| --- | ---: | ---: |
| Mediana HTTP, strona głębokości 25 tys. | 17,30 ms | 13,15 ms |
| Predykat SQL głębokiej strony, bloki cache z warunku rozłącznego do krotki | 2159 | 7 |
| REST GET C8, p95 | 129,56 ms | 135,85 ms |
| REST POST C8, p95 | 296,48 ms | 270,27 ms |
| Outbox REST, p95 od zdarzenia domenowego do zapisu opublikowania | 305,83 ms | 256,72 ms |
| WS obserwacja po POST przy 4 odbiorcach, 360 próbek na stronę, p95 | 261,52 ms | 173,98 ms |
| Discovery SQL przy 1000 pending i 500 tys. opublikowanych, mediana | 0,395 ms | 0,054 ms |
| Discovery SQL przy 51 tys. pending, mediana | 5,57 ms | 0,53 ms |
| 500 odbiorców, mediana czasu alokacji i zapisu | 125,25 ms | 152,77 ms |
| 500 odbiorców, mediana maksymalnego lag w każdej z 3 prób | 5,03 s | 5,31 s |
| Członkowie 2000, pełna lista kontra nowa strona do 100 | 174,83 ms / 793819 B | 31,73 ms / 39990 B |

Odpowiedzi głębokiego HTTP zachowały kolejność i te same ID względem kanonicznego zapytania. Paginacja członków ogranicza payload i hydratację. Pomiar roboczej pamięci w tej ścieżce używa `tracemalloc` w jednym procesie ASGI z klientem testowym. W opcji do 100 zwrócił 0,93 MB szczytu śledzonych alokacji przy społeczności 2000, wobec 13,77 MB dla pełnego snapshotu. To przybliżony koszt procesu testu i nie jest miarą całego kontenera.

Wynik discovery uzasadnia wąski indeks. Przy 500 odbiorcach oba warianty nadal zapisywały 2,15 MB logicznego JSON na zdarzenie. W pojedynczej próbie SQL dodatkowy indeks podniósł czas zapisu 500 wierszy z 3,49 do 6,10 ms. Zmierzone opóźnienie i koszt zapisu dużego fanoutu pozostają zmienne. Z tego powodu nie wprowadzono współdzielenia payloadu ani nowego formatu zdarzeń. Zapis wspólnej sekwencji przy wymuszonym przetrzymaniu 50 ms dał odpowiednio 59,29 i 62,17 ms.

W rozszerzeniu uruchomiono dwa procesy API. Próba WS z ośmioma subskrybentami zebrała 720 obserwacji, p95 186,08 ms, maksimum 337,21 ms oraz replay 10 zdarzeń w 96,22 ms od rozpoczęcia connect. Odbiór jest mierzony po zakończeniu POST. [Dodatkowe dane w katalogu evidence](#test-evidence). Próba mieszana trwała 90,1 s i objęła 10 748 GET oraz 1420 POST. Odebrano 1420/1420 zdarzeń. Pierwsza wersja sondy pominęła heartbeat i przekroczyła limit bezczynności. Zachowano oba przebiegi wraz ze statusem i surowymi wartościami.

Wyniki odnoszą się do jednego hosta, rozgrzanej bazy i syntetycznych danych. Nie sprawdzano reprezentatywnego ruchu produkcyjnego, SLO, sieci wielohostowej ani fizycznej kamery i mikrofonu. Test TURN nie uzyskał dowodu działania w tej konfiguracji.

## Aktualizacje i ryzyka obrazów

Python 3.12.16 oraz Alpine 3.25.0, FFmpeg 9.1-r0, PostgreSQL 17.12, Redis 8.8.6, LiveKit 1.14.0 i opcjonalny ClamAV 1.4.7 mają konkretne piny. Po skanie zaktualizowano też Mako 1.4.3, uv 0.13.14, pip 26.3.1 i testowy Node 24.19.0. W runtime aplikacji pip został usunięty. Warstwy aplikacji, MinIO i mc w końcowych skanach nie miały dopasowań. Obraz testowy nadal ma m.in. porady dla npm/tar w zestawie Node. Log wskazuje także BusyBox w Redis, którego httpd nie jest uruchamiany przez udostępniony wariant, oraz pakiety Go w pomocniku startowym Gosu wewnątrz PostgreSQL. `CVE-2025-68121` dotyczy wznowienia sesji TLS w Go. Pozycja skanera jest przypisana do pomocnika, nie do procesu PostgreSQL. Pełnej analizy osiągalności wszystkich pozycji obrazu nie udawano. Warianty Redis i PostgreSQL na Debianie wykazały dodatkowe dopasowania i nie zostały przyjęte. [Porada Go](https://pkg.go.dev/vuln/GO-2026-4337), [porada BusyBox](https://security.alpinelinux.org/vuln/CVE-2026-140044), [uv](https://github.com/astral-sh/uv/releases/tag/0.13.14).

## Materiały i przekazanie

Pakiet audytu zachowano w `E:/Temp/orbitchat-backend-remediation-4dffeb9/audit`. Dowody, polecenia i skrypty są w `E:/Temp/orbitchat-backend-remediation-4dffeb9/evidence`. Zacznij od `POLECENIA.md`, `handoff.md`, macierzy i inwentarza. Gałąź i worktree zachowano dla dalszego review. Nie kasowano zastanych checkoutów, bundle, cache ani stash. Stash `ac98415d31f7ea4e16e901b46343188b4877bbae` pozostał na miejscu.

## Test Evidence

Wszystkie wpisy są self-reported. Pliki JUnit, coverage, rzeczywiste kody wyjścia i SHA zapisano poza repozytorium.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -p oc-remediation-baseline-4dffeb9 -f compose.test.yaml pull minio-test minio-init-test",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/baseline-minio-pull.txt",
      "reason": "Original pinned minio/mc could not be pulled."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -p oc-remediation-delivered-4dffeb9 -f compose.test.yaml --profile test build backend-test api-test migrate-test minio-test minio-init-test",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/delivery-build-final.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker buildx build --builder oc-remediation-screened-cold-4dffeb9 --no-cache --pull --load --target storage infra/minio (also target bootstrap)",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-cold-storage.txt; evidence/latest-cold-bootstrap.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pwsh -NoProfile -File ../evidence/run-latest-test-shards.ps1",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-shard-1-test.txt through latest-shard-5-test.txt; JUnit files; evidence/latest-shard-coverage.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none oc-remediation-delivered-4dffeb9-backend-test ruff check --no-cache .; ruff format --check --no-cache .; pyright; python -m unittest discover -s scripts/backend_audit (separate containers)",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-lint.txt; latest-format.txt; latest-types.txt; latest-tools.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none -v <worktree>:/workspace:ro -w /workspace/infra/network oc-remediation-delivered-4dffeb9-backend-test python -m pytest -q -W error -p no:cacheprovider",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-network.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "alembic downgrade base; alembic upgrade head; alembic check (separate disposable final database)",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/final-migration-roundtrip.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Cold API probe, alembic upgrade head, interrupted drop simulation, alembic downgrade 20261013_0016, old API readiness, stop/start test Redis",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/migration-rollback-readiness-verified.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv export --quiet --frozen --no-hashes --no-emit-project -o /tmp/locked.txt (with --no-dev for runtime); pip-audit --strict --disable-pip --no-deps -r /tmp/locked.txt -f json",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-python-audit-runtime.exit.txt; latest-python-audit-dev-runtime.exit.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker save and aquasec/trivy:0.71.1 image --input /image.tar --scanners vuln --skip-db-update --skip-java-db-update --offline-scan --format json --no-progress",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/latest-trivy-*.json; final-verification-summary.txt",
      "reason": "Scanner completed with residual findings in development and service images. Its exit is separate from the advisory count."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker run --rm --network oc-remediation-cold-4dffeb9_test -e RUST_LOG=error -v <evidence>/sfu-audio.py:/audit/audio.py:ro oc-remediation-sfu-client-4dffeb9 python -u /audit/audio.py",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/sfu-two-clients-final.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python server/scripts/backend_audit/run_benchmark.py --kind ws --subscribers 8 --project-name oc-remediation-delivered-4dffeb9 --compose-file compose.test.yaml --compose-file ../l01-overlay.yaml --output-dir ../evidence/l01-ws-multiprocess",
      "environment": "Docker Desktop Linux x86_64, disposable Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/l01-ws-multiprocess/metadata.json; summary.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Native Windows Flint acceptance",
      "environment": "Native Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical and native client acceptance outside the Docker backend run."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Native Linux Flint acceptance",
      "environment": "Native Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "HTTP/WS contract checked locally; no native desktop UI launched."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Android physical UI / audio and video",
      "environment": "Physical Android",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only synthetic RTC and contract-level behavior exercised."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Hosted GitHub Actions for candidate SHA",
      "environment": "Hosted GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No push or hosted run authorization. Local checks recorded independently."
    }
  ],
  "limitations": [
    "Synthetic local clients and isolated Docker; no production traffic, native desktop, physical Android or TURN acceptance.",
    "Value 94.77% is combined lines and branches from five executed shards at exact code SHA, not a sum of pytest collections.",
    "Runtime and development Python scans pass; image scans retain advisory-level findings in non-API images and require deployment decisions.",
    "Historical production metadata is not evidence that these exact local images are deployed."
  ]
}
```
