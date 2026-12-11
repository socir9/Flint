# OrbitChat — status napraw backendu

> Uzupełnienie 2026-12-11. Poniższe wyniki zachowują stan historycznego audytu. Aktualny odczyt stanu PR, baza i nowe dowody są w [raporcie remediacji](backend-remediation-4dffeb9.md).

Stan: 2026-10-15. Źródło: [pełny audyt i CSV, PR #195](https://github.com/socir9/OrbitChat/pull/195).
Początkowa baza: `fa1e5d8c113d6d2308b0c910d17156345aeb5dd1`; przed commitami
zaktualizowano do aktualnego `integration` — `8519943ccc4be10b15fbba2317c19f1937feb5ea`.
Pomiędzy nimi zmieniły się instrukcje agentów i dokumentacja budowania; kod backendu
pozostał identyczny. Nie wykonywano nowego audytu. Krótka weryfikacja wskazanych
ścieżek potwierdziła, że 12 ustaleń Confirmed wymagało poprawek.

**FIXED oznacza implementację zweryfikowaną lokalnie i przedstawioną w otwartym PR.
Żaden PR nie został scalony ani wdrożony.** Wszystkie wyniki poniżej dotyczą
izolowanego środowiska testowego, bez danych użytkowników. Pełne szczegóły techniczne
pierwotnych ustaleń pozostają w raporcie PR #195.

| ID | Status | Naprawa / pozostały zakres | Test | Commit / PR |
|---|---|---|---|---|
| OC-01 | FIXED | Aktualni odbiorcy po blokadzie; ponowna autoryzacja replay i doręczenia po send_lock; neutralny heartbeat z zachowaniem sequence | PASS: odmowa po override/privacy, stary scope, kolejka/reconnect, blokada wysyłania | `8160f4a`, [#198](https://github.com/socir9/OrbitChat/pull/198) |
| OC-02 | FIXED | Trwałe eviction dla sesji/auth/direct calls; aktualny stan konta/sesji i rzeczywiste źródła publikacji SFU; ponowna kontrola dołączenia | PASS: logout/all/device/password, retry awarii, SPEAK/STREAM/settings, direct block/end/generation; LiveKit validate | `84d02b9`, [#200](https://github.com/socir9/OrbitChat/pull/200) |
| OC-03 | FIXED | Jeden snapshot SQL dla high-water i zdarzeń; pełna ciągłość; retencja wyłącznie opublikowanego prefiksu | PASS: luka wewnętrzna/ogon, duży high-water, świeżo opublikowane i SKIP LOCKED | `8160f4a`, [#198](https://github.com/socir9/OrbitChat/pull/198) |
| OC-04 | FIXED | Wspólna kolejność server→role i autoryzacja po blokadzie we wszystkich mutacjach ról | PASS: równoczesny reorder na PostgreSQL, unikalne pozycje | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-05 | FIXED | Atomowa inicjalizacja ReadState przez ON CONFLICT; blokada i monotoniczna aktualizacja | PASS: równoczesne pierwsze zapisy i późniejszy starszy marker | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-06 | FIXED | JSON-safe błędy Pydantic, bez surowego input/context; ograniczony request_id | PASS: niepoprawny ACK i dalsza obsługa heartbeat | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-07 | FIXED | Oznaczanie załączników DELETED przed kaskadą, blokady przed fanout, ochrona innych referencji, osobny read-only raport historyczny | PASS: channel/server, legacy/multipart, retry, profile/inne referencje, kolejność blokad | `054f0af`, `b8b4ea0`, [#201](https://github.com/socir9/OrbitChat/pull/201) |
| OC-08 | FIXED | Dawni widzowie otrzymują channel.deleted zawierające wyłącznie identyfikatory; wspólna kolejność alokacji sequence | PASS: odebranie widoczności, brak prywatnych danych, zachowanie sequence | `8160f4a`, [#198](https://github.com/socir9/OrbitChat/pull/198) |
| OC-09 | FIXED | Osobne klucze presence dla każdego WebSocketa tej samej sesji | PASS: realny Redis, zamknięcie jednego połączenia zachowuje drugie | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-10 | FIXED | Anulowanie i await poprzednika; cleanup wyłącznie przez właściciela timera | PASS: stary task nie usuwa zastępcy; istniejące timeouty | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-11 | FIXED | Saturacja publish_attempts przy 32767, dalsze publikowanie zaległości | PASS: PostgreSQL SMALLINT i realny Redis | `3cac4bd`, [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-12 | FIXED | Zbiorczy join użytkowników/profili i osobne zbiorcze role; zachowany snapshot | PASS: N=2 9→6 SQL, N=10 25→6 SQL; identyczne odpowiedzi | `054f0af`, [#201](https://github.com/socir9/OrbitChat/pull/201) |
| OC-13 | FIXED | Rejestr połączeń per-user w Redis; atomowy zapis/TTL/usunięcie, bez globalnego SCAN przy agregacji | PASS: 10 000 obcych kluczy, SCAN 300→0 dla 3 odczytów, wygaśnięcie i odłączenie połączeń | `36888c2`, [#202](https://github.com/socir9/OrbitChat/pull/202), zależny od [#199](https://github.com/socir9/OrbitChat/pull/199) |
| OC-14 | DEFERRED | Zmierzono duplikację payloadu, WAL, serializację i blokadę sequence; większa migracja osobno | PASS: mały pomiar rzeczywistego allocatora; migracja NOT RUN | [Plan migracji](outbox-migration-plan.md), [PR #202](https://github.com/socir9/OrbitChat/pull/202) |
| OC-15 | FIXED | Ograniczona lokalna pula czytników korzysta z istniejących globalnych lease/fencing; osobny cleanup | PASS: duży zablokowany transfer nie zatrzymuje małego ani cleanup; kontrolowane zamknięcie | `36888c2`, [PR #202](https://github.com/socir9/OrbitChat/pull/202) |
| OC-16 | DEFERRED | Naprawiono SFU: krótki claim, I/O bez blokad, warunkowa finalizacja. Pozostają transakcje multipart status/cleanup | PASS: regresja pierwotnie FAIL na NOWAIT, po zmianie lock dostępny i stary claim nie finalizuje; reszta NOT RUN | [PR #202](https://github.com/socir9/OrbitChat/pull/202), zakres częściowy opisany poniżej |
| OC-17 | DEFERRED | Zmierzono małą serię uwierzytelnionych operacji; brak produkcyjnego progu nadużycia i budżetów | PASS: 20 nowych wiadomości → 40 wierszy outbox; limitowanie NOT RUN | [PR #202](https://github.com/socir9/OrbitChat/pull/202), uzasadnienie poniżej |

## Szczegóły, kompatybilność i weryfikacja produkcyjna

### OC-01, OC-03, OC-08

Zobacz [pełny opis realtime i dowody](https://github.com/socir9/OrbitChat/blob/fix/backend-realtime-authorization/docs/audits/backend-remediation-realtime.md) na gałęzi
[PR #198](https://github.com/socir9/OrbitChat/pull/198).
Autoryzacja sprawdza obecne członkostwo, role, override i bloki DM; odmowa nie
przenosi treści ani identyfikatorów zasobu. Samo sprawdzanie przed oczekiwaniem na
send_lock było niewystarczające i zostało poprawione po niezależnym przeglądzie.
Retencja chroni nieopublikowane i świeżo opublikowane zdarzenia oraz zablokowany
prefiks. Nie powstaje nowy typ zdarzenia: obecne dekodery Windows/Linux/Android
akceptują durable connection.heartbeat oraz channel.deleted. Brak migracji i zmian
pól API. Nie można cofnąć bajtów przekazanych już transportowi. Po wdrożeniu sprawdzić
revoke/reconnect na prywatnym kanale, owner delivery i wzrost kosztu zapytań autoryzacji.

### OC-02

Zobacz [opis mediów](https://github.com/socir9/OrbitChat/blob/fix/backend-media-revocation/docs/audits/backend-remediation-media.md).
Zmiany dotyczą aktualnej sesji, wszystkich sesji lub innych sesji zgodnie z operacją;
nie usuwają niezwiązanych autoryzowanych urządzeń. Kontrola SFU nie opiera się tylko
na zapamiętanych grantach: uwzględnia rzeczywiste can_publish_sources, stan konta,
ważność sesji, VIEW/CONNECT/SPEAK/STREAM, kamerę/ekran i aktualną generację rozmowy.
Dotychczasowy durable retry pozostaje; self-hosted LiveKit nie zapewnia
unieważnienia JWT przez RemoveParticipant. Webhook dołączenia oraz domyślnie
60-sekundowy reconcile ograniczają ponowne dołączanie; polling eviction to 5 s,
a niedostępność SFU/backoff wydłuża czas. Brak migracji/zmiany tokenów czy klientów.
W produkcji sprawdzić dwa urządzenia, redukcję źródeł, blok/end DM, niedostępne SFU
oraz ponowne użycie starego tokenu; obserwować wiek kolejki eviction. Nie otwierano
rzeczywistej sesji RTC ani urządzeń AV w tym środowisku.

### OC-04, OC-05, OC-06, OC-09, OC-10, OC-11

[Dokładne zmiany i dowody współbieżności](https://github.com/socir9/OrbitChat/blob/fix/backend-concurrency-correctness/docs/audits/backend-remediation-concurrency.md).
Role stosują blokadę rodzica przed rolą i ponowną autoryzację; ReadState korzysta
z istniejącego indeksu unikalnego i blokady wiersza, bez cofania markera. Walidacja
nie serializuje obiektów wyjątków. UUID połączenia odróżnia sockety tej samej sesji,
a timer usuwa tylko własny stan po anulowaniu. Licznik retry jest nasycany zamiast
przepełniany. Brak migracji i zmian kontraktów; koszt globalnego SCAN jest oddzielnie
naprawiany w OC-13. W produkcji obserwować deadlocki ról, odczyt na dwóch urządzeniach,
status po zamknięciu jednej karty, typing oraz odbudowę outbox po awarii Redis.

### OC-07, OC-12

[Opis storage/SQL i dowody](https://github.com/socir9/OrbitChat/blob/fix/backend-storage-lifecycle/docs/audits/backend-remediation-storage.md).
Blokady server→channel→message→storage poprzedzają event sequence, a oznaczenie
DELETED następuje w tej samej transakcji co kaskada. Fizyczną pracę wykonują
istniejące retry cleanup, także dla multipart. Chronione są referencje profilowe,
ikony i inne wiadomości. Oddzielny `python -m orbitchat.uploads.ready_orphans
--before <ISO ze strefą> --limit 100` wymusza SQL READ ONLY i tylko raportuje stare
READY bez referencji. Nie zastępuje istniejącego sweepera kluczy obiektów. Kandydat
może nadal czekać na utworzenie wiadomości; nie jest zgodą na usunięcie. Nie
uruchamiano historycznego czyszczenia. Batching członków zachowuje kolejność,
role i timeouty; domyślna paginacja nie została zmieniona. Brak migracji/API zmian.
Po wdrożeniu sprawdzić oba typy uploadów, retry, zachowanie profili i duży delete;
objętość odpowiedzi listy członków nadal rośnie z liczbą członków.

### OC-13, OC-15

Redis zachowuje dotychczasowe klucze połączeń i dodaje per-user sorted set z czasami
wygaśnięcia opartymi o Redis TIME. Lua atomowo odświeża wartość i rejestr, usuwa
wyłącznie dane danego połączenia oraz pomija wygasłe/brakujące wpisy. Agregacja
zachowuje priorytety statusów. Nie ma migracji trwałych danych ani zmiany API.
**Wdrożenie wymaga skoordynowanego restartu/reconnect wszystkich workerów WS**:
stare workery nie zapisują indeksu; mieszana wersja może przejściowo nie widzieć ich
presence. Rollback pozostawia stare klucze z TTL i oryginalny SCAN nadal je odczyta.
Nie zmieniono aplikacyjnych quota ani limitów rozmiarów plików.

Multipart uruchamia tyle lokalnych czytników, ile dopuszcza istniejące
multipart_verification_concurrency (domyślnie 4); globalny budżet PostgreSQL,
lease, renewal i fencing pozostają. TaskGroup posiada wszystkie taski, cleanup
pracuje osobno, a close anuluje i oczekuje na zakończenie posiadanej pracy. Brak
nowego ustawienia, migracji czy protokołu. Po wdrożeniu obserwować liczbę aktywnych
lease, RAM/połączenia storage, przepustowość małych plików przy dużym transferze
oraz graceful shutdown; dowód lokalny nie oznacza testu wielogigabajtowych plików.

### OC-14 — przyczyna odłożenia

Istniejący allocator ma już sortowane chunki po 500. Mały pomiar potwierdził
powielanie 5306-bajtowego syntetycznego snapshotu (4 KiB treści i 10 reakcji):
2/10 odbiorców → 10 612/53 060 bajtów JSON, 1872/9960 bajtów insercji WAL,
4,675/4,554 ms enqueue+flush. Serializacja tego snapshotu: 36,574/27,621 µs.
Kontrolowane przetrzymanie EventSequence przez 50 ms dało 51,975 ms oczekiwania.
To pojedyncze lokalne próbki, z kompresją i stanem stron PostgreSQL, a nie wynik
obciążenia produkcji. Nie dowodzą korzyści kolejnego małego refaktoru ponad
istniejący batching. Dedup wymaga modelu wspólnego payloadu i bezpiecznej retencji;
delty reakcji wymagają kompatybilności klientów. [Osobny plan](outbox-migration-plan.md)
opisuje additive Alembic, dual reader/writer, backfill, kompatybilność v1, testy
i rollback. Migracji ani zmian protokołu nie wykonano; problem pozostaje.

### OC-16 — częściowa naprawa i pozostały zakres

Regresja potwierdziła, że oryginalna operacja SFU utrzymuje blokadę wiersza
MediaEviction (NOWAIT zwracał LockNotAvailable). Nowa ścieżka zapisuje krótki claim
w istniejących attempts/next_attempt_at, commit przed I/O, timeout SDK 10 s, lease
30 s, a następnie UPDATE z dokładnym deadline i attempts. Warunkowy finalize
odrzuca stary claim nawet przy nasyconym liczniku. Awaria/anulowanie pozostawia
trwały retry; po crash należy poczekać na wygaśnięcie claim. Brak migracji/API zmian.
Test potwierdził dostępność blokady podczas zablokowanego SFU i odmowę finalizacji
po przejęciu claim.

Pozostają operacje multipart: `owned` blokuje storage/transfer i autoryzację targetu
przed `response`→list_parts; `_cleanup_once` utrzymuje wiersze podczas list/abort/delete.
Ich oddzielenie wymaga własnego claim/fencing cleanup oraz ponownej autoryzacji
statusu po I/O i testu cancel/finalize/revoke w trakcie wywołania storage. Nie należy
po prostu wykonać commit i zwrócić starego snapshotu ani usuwać obiektu po utracie
claim. Ten zakres pozostaje DEFERRED, aby nie połączyć niezweryfikowanej przebudowy
cyklu życia z już sprawdzonymi poprawkami. Następny etap powinien odtworzyć te trzy
races na izolowanym MinIO, wprowadzić krótkie claim i dopiero zmierzyć czas blokad.
Nie deklarujemy całego OC-16 jako naprawionego. W produkcji obserwować czas transakcji
status/cleanup oraz presję puli SQL; nie uruchamiano tam żadnego pomiaru.

### OC-17 — przyczyna odłożenia

Kontrolowana seria 20 nowych wiadomości przy dwóch odbiorcach została przyjęta
20×201 w 565,779 ms i utworzyła 40 wierszy outbox. Potwierdza koszt fanout oraz brak
ogólnego throttlingu tej ścieżki, ale nie próg DoS produkcji ani potrzebny budżet.
Limity auth/invite/media/typing pozostają. Brak danych o normalnych burstach,
wielu urządzeniach, reconnect i backlog/pool pressure nie uzasadnia ustawienia
arbitralnego niskiego limitu. Osobny etap powinien ustalić budżety z metryk,
policzyć koszt per-user ponad urządzeniami i zachować idempotentne retry bez
podwójnego naliczania; następnie krótko sprawdzić 429/503 i Retry-After. Nie
wprowadzono quota, limitów rozmiarów załączników ani AV. Problem Likely pozostaje,
bez twierdzenia o potwierdzonym pełnym DoS.

## Test Evidence i podsumowanie

- **14 FIXED, 0 ALREADY_FIXED, 3 DEFERRED, 0 BLOCKED.** Wszystkie 12 Confirmed ma
  implementacje napraw w PR-ach. W OC-16 zrealizowano dodatkowo część SFU, ale
  całość pozostaje w trzech otwartych zadaniach.
- Realtime: 25 PASS w końcowej próbie (wcześniej 40 PASS; po korekcie typowania
  retencji 5 PASS). Współbieżność: 63 PASS. Media: 27 PASS + 31 PASS, po zaostrzeniu
  kontroli generacji dodatkowo 4 PASS. Storage/SQL: 27 PASS, końcowy zestaw sześciu
  regresji i kolejności blokad 6 PASS. Wyników nie sumujemy jako unikalnej liczby
  testów, bo część prób ma wspólne przypadki.
- Optymalizacje: 11 PASS z pomiarami oraz 30 PASS regresji multipart/realtime/eviction; SCAN 300→0, mediana 15,063→0,205 ms dla
  trzech odczytów przy 10 000 obcych kluczy. Długi transfer: przed zmianą jeden
  rozpoczęty czytnik i zero cleanup podczas blokady; po zmianie test potwierdza
  drugi czytnik, mały transfer i cleanup przed odblokowaniem pierwszego.
- Celowo czerwony test SFU przed zmianą: 1 FAIL (LockNotAvailable, 0,68 s); po
  zmianie PASS. Pierwszy pomiar WAL wymagał poprawienia typu LSN asyncpg (int,
  nie str), następna próba 11 PASS. Wcześniejsze problemy kolekcji, zatrzymane
  usługi po przerwie, fixture i proxy są jawnie zapisane w raportach etapów.
- Ruff/check-format i Pyright dla zmienionych modułów przechodziły. Brak pełnego
  audytu, pełnego E2E, testów klienta Windows/Android, realnych urządzeń AV,
  produkcyjnej migracji, deployu i merge. Linux Docker: rzeczywiście uruchomione
  testy z prawdziwym PostgreSQL/Redis/MinIO oraz ograniczonymi atrapami SFU;
  realny LiveKit validate również PASS. Windows: NOT RUN — brak runnera.
- Pozostałe ryzyka: opóźnienie usuwania SFU i JWT self-hosted, mieszane workery
  presence podczas rollout, koszt dodatkowych odczytów autoryzacji, duże kaskady,
  rozmiar pełnej listy członków, payload/WAL fanout oraz multipart I/O pod SQL.
- PR-y: [A #198](https://github.com/socir9/OrbitChat/pull/198),
  [B #200](https://github.com/socir9/OrbitChat/pull/200),
  [C #199](https://github.com/socir9/OrbitChat/pull/199),
  [D #201](https://github.com/socir9/OrbitChat/pull/201).
  [E #202](https://github.com/socir9/OrbitChat/pull/202) opiera się na gałęzi C i wymaga jej wcześniejszego scalenia; A/B/D są
  niezależne od C. Nie scalać bez zwykłego review. Raport audytu: #195.

Szczegółowe polecenia i strukturalny Test Evidence dla PR E zapisano poniżej.
Evidence w dokumentacji jest self-reported; nie stanowi manifestu CI.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.optimizations.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q -s --maxfail=1 tests/integration/test_backend_optimization_remediation.py tests/unit/test_multipart_worker.py tests/unit/test_presence_typing_faults.py",
      "environment": "Docker Python 3.12.13; cached locked backend-test image; read-only source /audit; disposable Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "11 passed in 2.47s; optimizations-measurements2.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.optimizations.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_multipart_api.py tests/integration/test_realtime.py tests/integration/test_concurrency_remediation.py::test_two_connections_share_device_but_not_presence_ownership tests/integration/test_moderation_api.py::test_voice_evictions_are_durable_and_retried_until_confirmed tests/unit/test_moderation_unit.py",
      "environment": "Docker Python 3.12.13; cached locked backend-test image; read-only source /audit; disposable Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "30 passed in 24.90s; optimizations-regressions.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.optimizations.yaml run --rm --no-deps backend-test pyright src/orbitchat/adapters/redis.py src/orbitchat/presence/service.py src/orbitchat/uploads/worker.py src/orbitchat/moderation/evictions.py",
      "environment": "Docker Python 3.12.13; cached locked backend-test image; read-only source /audit; disposable Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-optimizations/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/adapters/redis.py src/orbitchat/presence/service.py src/orbitchat/uploads/worker.py src/orbitchat/moderation/evictions.py tests/unit/test_multipart_worker.py tests/unit/test_presence_typing_faults.py tests/integration/test_backend_optimization_remediation.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 7 files unchanged by formatter (format --check verified before publication)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-optimizations/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/adapters/redis.py src/orbitchat/presence/service.py src/orbitchat/uploads/worker.py src/orbitchat/moderation/evictions.py tests/unit/test_multipart_worker.py tests/unit/test_presence_typing_faults.py tests/integration/test_backend_optimization_remediation.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 7 files unchanged by formatter (format --check verified before publication)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN — native Windows/client runtime tests",
      "environment": "No Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Backend changes verified headlessly in Linux Docker; no client release/media-device access requested."
    }
  ],
  "limitations": [
    "Local self-reported evidence, not hosted CI manifests.",
    "No production data/migrations/deletion/load benchmark; no full suite/E2E or Windows/Android runtime.",
    "OC-14/16/17 remain DEFERRED as described; partial SFU lock correction is not full OC-16 remediation.",
    "Presence index rollout requires coordinated WS restart; existing ephemeral keys expire and support rollback."
  ]
}
```

## Wspólna weryfikacja przygotowanych poprawek

Po przeglądzie obu osi przygotowano odrębną, odłączoną kopię roboczą na `36888c2`
(zawiera C i E), na którą nałożono `git apply --3way` dokładne patche A `8160f4a`,
B `84d02b9` i D `b8b4ea0` względem `8519943`. Wszystkie patche zastosowały się bez
konfliktu. Nie tworzono merge commita ani nie scalano PR-ów. Kopia służy wyłącznie
weryfikacji interakcji zmian; nie jest wdrożeniem ani dodatkowym PR.

`docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.combined.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_realtime_remediation.py tests/unit/test_realtime_authorization_lock.py tests/integration/test_concurrency_remediation.py tests/unit/test_concurrency_remediation_unit.py tests/integration/test_media_revocation.py tests/integration/test_storage_remediation.py tests/integration/test_backend_optimization_remediation.py tests/unit/test_multipart_worker.py tests/unit/test_presence_typing_faults.py`

Linux Docker, **PASS**, exit 0, **35 passed in 20.49s**, lokalny
`combined-regressions.log`. Obejmuje nowe regresje wszystkich pięciu grup razem;
nie jest całym zestawem testowym repozytorium. Pyright wszystkich 22 zmienionych
modułów w tej samej kopii: **0 errors, 0 warnings, 0 informations**. Oddzielne
raporty etapów zachowują dokładne wcześniejsze polecenia i ograniczenia. Kod
żadnego PR nie został zmieniony po tej próbie; ostatnie uzupełnienie dotyczy raportu.

Wszystkie pięć PR-ów ma status OPEN, bez merge/deploy. Dla headów kodu A–E API
GitHub Actions po utworzeniu PR zwróciło zero uruchomień. Nie wywoływano
workflow_dispatch. Ostateczny head dokumentacji i stan PR są ponownie sprawdzane
przed przekazaniem wyników; lokalne testy nie są przedstawiane jako udane CI.
