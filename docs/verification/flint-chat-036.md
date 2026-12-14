## Summary

Flint 0.2.36 dla Windows, Arch Linux i Androida (dev.flint, kod 20236). Zmiany dotyczą rozmów bezpośrednich.

- Ostatnia odczytana wiadomość wychodząca pokazuje lokalną datę i godzinę odczytu. API dodaje read.read_at do GET receipts i created_at do zdarzenia read_state.updated. Wykorzystuje istniejące dane bez migracji.
- Android nadaje i odbiera informację o pisaniu przez WebSocket bez treści szkicu. Wskaźnik wygasa po bezczynności, zmianie rozmowy lub wylogowaniu.
- Android korzysta z czasu wiadomości w zdarzeniach bez blokowania pętli dodatkowymi żądaniami HTTP. Czyści również powiadomienia wiadomości zachowane przez system po restarcie.
- Desktop przypisuje rozmówcę przed pobraniem historii, żeby zachować potwierdzenia otrzymane podczas synchronizacji. Osobne kolejki obsługują wiadomości i połączenia.

## Evidence

Test synchronizacji odtworzył utratę potwierdzenia między pobraniem stanu a publikacją rozmowy. Po poprawce potwierdzenie pozostaje widoczne. Próba dwóch sesji WebSocket potwierdziła pisanie, zatrzymanie i odczyt. Weryfikacja obejmuje ponowne otwarcie API i zabezpieczenie przed starszymi znacznikami.

## Merge Danger

Wdrożyć API przed aktywacją kanałów aktualizacji. Poprzedni serwer nie dostarcza trwałej godziny odczytu. Poprzednie pakiety i obrazy zachować do odzyskiwania. Oznaczenie dotyczy ostatniego potwierdzenia rozmowy, nie historii odczytów poszczególnych urządzeń.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pytest -q -p no:cacheprovider --assert=plain --show-capture=no --tb=short tests/contract tests/integration/test_direct_receipts.py tests/integration/test_messages_api.py",
      "environment": "Compose, isolated PostgreSQL and Redis",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend.log, 21 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "pytest -q -p no:cacheprovider --assert=plain --show-capture=no --tb=short tests/integration/test_realtime.py -k direct_typing",
      "environment": "Compose, local WebSockets",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "realtime.log, 2 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- snapshot_restores_server_unread gui_zip_reply_typing notification_lanes typing receipt",
      "environment": "Rust, synthetic inputs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "chat-final.log, 4 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test gui_zip_ui",
      "environment": "Slint software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "chat-layout.log, 5 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradle --offline --max-workers=3 :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin",
      "environment": "Android Kotlin JVM, Gradle 8.11.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-final.log, 42 passed"
    }
  ],
  "limitations": [
    "Local results before version bump. Hosted CI unavailable in recent runs due to billing.",
    "Android instrumentation compiled only. Physical notification and two-device UI testing not run."
  ]
}
```
