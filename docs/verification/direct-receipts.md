## Flint 0.2.33 — potwierdzenia w rozmowach bezpośrednich

Część #252. Android i desktop rozróżniają przyjęcie przez serwer, dostarczenie i odczyt. Push pozostaje poza tym PR.

- Po przetworzeniu przychodzącej wiadomości klient wywołuje PUT /api/v1/direct-conversations/{id}/delivery z polem message_id. Wygrywa największa para (created_at, id) potwierdzona przez dowolną sesję odbiorcy. Duplikaty i starsze ACK nie tworzą kolejnych zdarzeń. ACK strumienia WebSocket jest niezależny.
- GET /api/v1/direct-conversations/{id}/receipts zwraca user_id rozmówcy oraz pozycje delivered i read. Zdarzenie conversation.updated z last_delivered_message_id i created_at trafia przez outbox do obu uczestników. Klienci pobierają stan przy synchronizacji i zachowują zgodność ze starszym serwerem bez endpointów potwierdzeń.
- Migracja 20261212_0020 dodaje dwie opcjonalne kolumny. Po zapisaniu znaczników downgrade jest blokowany. Zachować schemat i dane, stosować zgodny proces oraz odzyskiwanie w przód. Przed aktywacją funkcji wymagane osobne wdrożenie backendu z migracją.
- Numer klienta 0.2.33, Android dev.flint 20233. Bez publikacji plików i zmian produkcji.

### Seria zdarzeń WebSocket

Oba klienty wysyłają potwierdzenia w tle i łączą oczekujące pozycje w obrębie sesji i rozmowy. Próba desktopowa blokuje odpowiedź na PUT do czasu przetworzenia 128 wiadomości i zdarzenia połączenia. Wymaga najwyższej pozycji i maksymalnie dwóch żądań. Po pierwszej poprawce lokalny test kontrolowanych opóźnień przekroczył czas oczekiwania. Blokada HTTP dotyczy teraz tylko próby serii, a test opóźnień czeka na zakończenie pracy przed opróżnieniem semafora.

### ScreenShare CI

Po zmianie wersji oba systemy nie trafiły w cache. [Windows](https://github.com/socir9/OrbitChat/actions/runs/48979091073/job/150647335633) kompilował 509 pakietów przez 20 min 28 s. [Linux](https://github.com/socir9/OrbitChat/actions/runs/48981779481/job/150656095344) po testach zgłosił 39 MB wolnego miejsca i błąd zapisu cache. PR korzysta z klucza zapasowego dla danego systemu i toolchainu. Tylko push na integration zapisuje cache po odjęciu produktów czterech lokalnych pakietów. Porównanie YAML przed i po potwierdziło niezmienione komendy testowe obu systemów. Nowszy przebieg tego samego PR zastępuje starszy.

[Próba odtworzenia pełnego cache na Ubuntu](https://github.com/socir9/OrbitChat/actions/runs/48985493862/job/150667921587) zakończyła się błędem braku miejsca. Linux akceptuje teraz wyłącznie nowy format po usunięciu produktów projektu, bez rozpakowanych źródeł rejestru. W razie braku rezerwy miejsca pomija zapis. Sprawdzono składnię Bash i zgodność kroków testowych z pierwotnym workflow.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "area": "integration",
      "kind": "automated",
      "command": "pytest -q -p no:cacheprovider --assert=plain --show-capture=no --tb=short tests/contract tests/integration/test_direct_receipts.py tests/integration/test_messages_api.py tests/integration/test_multipart_forward_recovery.py tests/integration/test_multipart_reconciliation_migration.py",
      "environment": "Docker Compose, PostgreSQL, Redis, LiveKit, S3 test services",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend2.log (local, 24 passed)"
    },
    {
      "platform": "Linux",
      "area": "backend",
      "kind": "automated",
      "command": "ruff format --check src tests migrations && ruff check src tests migrations && alembic check && NODE_OPTIONS=--max-old-space-size=2200 pyright",
      "environment": "Docker / Python 3.12",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend2.log (local)"
    },
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --locked -p screenshare --bin screenshare",
      "environment": "Windows headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "bin-final.log (local, 124 passed)"
    },
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "gradle --offline --max-workers=3 :app:testDebugUnitTest",
      "environment": "screenshare/android/kotlin, JDK 17, Gradle 8.11.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android2.log and JUnit (local, 39 passed)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "environment": "GitHub Actions, ec306582 (superseded)",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48979091073/job/150647335633",
      "reason": "Synchroniczne oczekiwanie na PUT spowolniło odbiór zdarzeń. Test odczytał 23 ze 128 wiadomości."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "environment": "Node.js, local worktree",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "32 passed, local console"
    }
  ],
  "limitations": [
    "Brak próby E2E dwóch urządzeń i fizycznego upgrade.",
    "Pierwsza próba Cargo wykryła rozbieżność lockfile, a Ruff wskazał format testu. Obie poprawiono przed ponownym uruchomieniem.",
    "Potwierdzenia wymagają zgodnego serwera."
  ]
}
```
