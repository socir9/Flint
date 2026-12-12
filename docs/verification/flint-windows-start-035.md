## Summary

Flint desktop 0.2.35. Windows uruchamia aplikację w trybie graficznym bez automatycznego okna konsoli. Sondy CLI zachowują wyjście przekierowane do procesu nadrzędnego.

```text
Start → kontrola dziennika w aplikacji
  brak przerwanej operacji → okno
  wymagana naprawa → weryfikacja podpisów → helper → ponowna kontrola
```

## Evidence

Na podpisanym pakiecie 0.2.34 pliki Flint.exe, ScreenShare.exe i orbitchat.exe miały podsystem PE 3. W trzech lokalnych próbach bez przerwanej transakcji mediana weryfikacji podpisów i uruchomienia helpera wyniosła 1534,854 ms. Odczyt tego samego dziennika bez tworzenia procesu zajął 0,466 ms. Pomiar dotyczy tylko tej części startu. Dane w mikrosekundach wyniosły odpowiednio 1599986/495, 1363421/394 i 1534854/466.

## Merge Danger

Przy braku transakcji nie uruchamiamy ani nie sprawdzamy podpisu niewykorzystywanego helpera. Wywołania helpera nadal wymagają weryfikacji obu podpisów. Błędy odczytu zwrócone przez mechanizm odzyskiwania zatrzymują start. Potwierdzenie restartu po aktualizacji pozostaje związane z nonce. Obie platformy desktopowe mają wspólny numer wersji manifestu. Bez zmian Androida i serwera.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p orbitchat-update-core --test install",
      "environment": "Windows headless, Rust 1.98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "recovery.log, 20 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests",
      "environment": "Windows headless, Rust 1.98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "startup.log, 4 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Not run locally",
      "reason": "Focused Windows startup change. Linux release packaging is separate."
    }
  ],
  "limitations": [
    "Brak próby interaktywnego startu z profilem użytkownika. Nie mierzono czasu logowania ani całego startu."
  ]
}
```
