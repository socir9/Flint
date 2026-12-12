## Flint 0.2.33 — potwierdzenia w rozmowach bezpośrednich

Część #252. Android i desktop rozróżniają przyjęcie przez serwer, dostarczenie i odczyt. Push pozostaje poza tym PR.

- Po przetworzeniu przychodzącej wiadomości klient wywołuje PUT /api/v1/direct-conversations/{id}/delivery z polem message_id. Wygrywa największa para (created_at, id) potwierdzona przez dowolną sesję odbiorcy. Duplikaty i starsze ACK nie tworzą kolejnych zdarzeń. ACK strumienia WebSocket jest niezależny.
- GET /api/v1/direct-conversations/{id}/receipts zwraca user_id rozmówcy oraz pozycje delivered i read. Zdarzenie conversation.updated z last_delivered_message_id i created_at trafia przez outbox do obu uczestników. Klienci pobierają stan przy synchronizacji i zachowują zgodność ze starszym serwerem bez endpointów potwierdzeń.
- Migracja 20261212_0020 dodaje dwie opcjonalne kolumny. Po zapisaniu znaczników downgrade jest blokowany. Zachować schemat i dane, stosować zgodny proces oraz odzyskiwanie w przód. Przed aktywacją funkcji wymagane osobne wdrożenie backendu z migracją.
- Numer klienta 0.2.33, Android dev.flint 20233. Bez publikacji plików i zmian produkcji.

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
      "command": "cargo test --manifest-path screenshare/Cargo.toml --locked -p screenshare --bin screenshare gui_zip_reply_typing_receipts",
      "environment": "Windows headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop2.log (local, 1 passed)"
    },
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "gradle --offline --max-workers=3 :app:testDebugUnitTest",
      "environment": "screenshare/android/kotlin, JDK 17, Gradle 8.11.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android.log and JUnit (local, 39 passed)"
    }
  ],
  "limitations": [
    "Brak próby E2E dwóch urządzeń i fizycznego upgrade.",
    "Pierwsza próba Cargo wykryła rozbieżność lockfile, a Ruff wskazał format testu. Obie poprawiono przed ponownym uruchomieniem.",
    "Potwierdzenia wymagają zgodnego serwera."
  ]
}
```
