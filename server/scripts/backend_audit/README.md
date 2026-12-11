# Audyt backendu

Sondy REST i WebSocket oparto na niezmienionym pakiecie audytu `OrbitChat-backend-audit-4dffeb9-handoff-r2.zip`. Wspólny runner zapisuje dane sondy i próbki Dockera z identyfikatorem przebiegu, czasem UTC oraz metadanymi. Wyniki porównuj tylko między próbami o tych samych parametrach danych i równoważnych konfiguracjach. Zmiany obrazu, konfiguracji lub SHA są widoczne w metadanych.

## Nowy przebieg

Uruchom wcześniej własny stos testowy Compose z gotowym `api-test` i obrazem `backend-test`. Zbuduj oba obrazy z czystego checkoutu i nadaj im etykietę `org.opencontainers.image.revision` z pełnym SHA. Runner używa istniejących obrazów. Uruchom go w katalogu badanego checkoutu lub podaj ten katalog jako `--workspace` i wybierz nową ścieżkę wyjściową dla każdej próby. Przebiegi A/B wykonuj kolejno, poza kompilacjami i innymi testami.

```powershell
python server/scripts/backend_audit/run_benchmark.py --kind rest --project-name orbitchat-local-audit --compose-file compose.test.yaml --output-dir ../evidence/run-a-rest
python server/scripts/backend_audit/run_benchmark.py --kind ws --subscribers 4 --project-name orbitchat-local-audit --compose-file compose.test.yaml --output-dir ../evidence/run-a-ws
python server/scripts/backend_audit/summarize_benchmark.py --run-dir ../evidence/run-a-ws
```

Powtórz `--compose-file` w kolejności plików użytych przy uruchomieniu stosu, jeżeli stos korzysta z nakładki. Domyślne REST to 30 000 przygotowanych rekordów, 120 żądań w każdej próbie i współbieżność 1 oraz 8. Domyślne WS to 30 zapisów na próbę i jeden subskrybent. Obie sondy wykonują trzy próby. Dodatkowe flagi są opisane w `--help`. Sondy tworzą syntetyczne konta i dane. Przed porównaniem stron A/B odtwórz bazy testowe z tych samych warunków początkowych.

`benchmark.jsonl` i `benchmark.stderr.txt` zawierają odpowiednio stdout i stderr sondy. `docker-stats.jsonl` i `docker-stats.stderr.txt` zawierają dane oraz diagnostykę próbkowania. `metadata.json` zapisuje m.in. kod zakończenia obu procesów, konfigurację, SHA i digesty obrazów. `summary.json` powstaje po udanym odczycie właściwych wejść. Statystyki zasobów biorą próbki w oknie między rozpoczęciem właściwego pomiaru a końcowym rekordem sondy. P95 jest liczony metodą najbliższej rangi z surowych obserwacji w danej grupie. Porównanie maksymalnego RAM używa części przed ukośnikiem i normalizuje jednostki do bajtów. Limit pamięci nie uczestniczy w porównaniu.

Przed pomiarem runner sprawdza żywą konfigurację Compose, prywatną sieć, wolumeny, obraz i rewizję API. Sonda przed pierwszym żądaniem potwierdza, że nazwa `api-test` rozwiązuje się do adresów sprawdzonych kontenerów. Własne DNS, wpisy hosts i linki są niedozwolone w usługach API i sondy. Po wykonaniu sondy runner odczytuje ID i kod wyjścia jej nazwanego kontenera, sprawdza obraz, środowisko i bindy, porównuje oba odczyty fixture oraz sprawdza zdarzenia Dockera między startem i wyjściem. Do zapisu trafiają identyfikatory, skróty konfiguracji i dwóch surowych plików, kody procesów i wymagane zdarzenia. Brak lub zmiana dowodu kończy przebieg błędem bez podsumowania. Docker zwraca najwyżej 256 historycznych zdarzeń. Jeśli ruch na tym demonie wyparł początek przebiegu, wykonaj krótszą próbę na spokojniejszym demonie. [Docker events](https://docs.docker.com/reference/cli/docker/system/events/).

Tryb `--run-dir` odrzuca brak dowodu, niezgodność podsumowywanych plików lub brak zakończonego PASS. Do odczytu dawnych katalogów z `metadata.json` użyj jawnie `--legacy-run-dir`. Takie podsumowanie zwraca oznaczenie `legacy-unverified` i zachowuje oryginalne dowody na dysku.

## Kwalifikacja równoległych shardów

Zbuduj obrazy `api-test`, `backend-test` i `migrate-test` z czystego checkoutu i oznacz je `--label "org.opencontainers.image.revision=$sha"`, gdzie `$sha` pochodzi z `git rev-parse --verify HEAD`. Migracja może używać obrazu `backend-test`. W nakładce Compose podaj lokalne nazwy gotowych obrazów w `services.<nazwa>.image` dla `api-test`, `migrate-test`, `backend-test`, `minio-test` i `minio-init-test`. Runner używa gotowych obrazów. Każdy plik `.args` zawiera rozłączną listę pełnych identyfikatorów pytest `tests/...py::test_...`. Identyfikatory można zebrać z obrazu testowego poleceniem `pytest --collect-only -q`.

```powershell
python server/scripts/backend_audit/run_shards.py --compose-file compose.test.yaml --compose-file ../qualification-images.yaml --output-root ../evidence/qualification --shard-file ../evidence/shard-1.args --shard-file ../evidence/shard-2.args --jobs 2
```

Runner tworzy nowy katalog `qualification-<UUID>` oraz odrębny projekt Compose dla każdego sharda. Zapisuje kody zakończenia, SHA, identyfikator obrazu, listę przypadków i skróty artefaktów w `receipt.json`. Zestawia JUnit z listą wybranych przypadków i sprawdza poprawność danych coverage przed scaleniem. Błąd startu dowolnego sharda, brak testu lub pliku dowodowego skutkuje niezerowym kodem zakończenia i statusem `FAIL` w `run.json`. Scalenie i próg 90% dotyczą wyłącznie dowodów tego przebiegu. Tymczasowe zasoby Compose są sprzątane per projekt. Pliki dowodowe pozostają w katalogu przebiegu.

Porównanie historycznych plików wymaga jawnego wskazania obu wejść. Dane bez identyfikatora są akceptowane tylko w tym trybie.

```powershell
python server/scripts/backend_audit/summarize_benchmark.py --historical-benchmark ../audit/raw/benchmark-resource-run.jsonl --historical-stats ../audit/raw/docker-stats-benchmark.jsonl
```

## Inwentarz zależności

Podaj wersję Pythona i opcjonalną wersję uv deklarowane dla sprawdzanego obrazu. Lista wdrożonych pakietów jest opcjonalnym wejściem historycznym w formacie `nazwa==wersja`. Skrypt wykonuje odczyty PyPI i tworzy datowaną zawartość w wymaganym nowym katalogu. Zastany katalog powoduje błąd przed zapytaniem do PyPI.

```powershell
python server/scripts/backend_audit/pypi_inventory.py --server-dir server --python-version 3.12.13 --uv-version 0.11.8 --deployed-versions ../audit/raw/production-versions.txt --output-dir ../evidence/inventory-20261211
```

## Test narzędzi

```powershell
python -m unittest discover -s server/scripts/backend_audit
```

Test korzysta z syntetycznych rekordów REST i WS, bez Dockera i zapytań do PyPI.
