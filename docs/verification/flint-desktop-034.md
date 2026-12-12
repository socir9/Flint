## Summary

Flint desktop 0.2.34

- Windows zaczyna pierwsze automatyczne sprawdzanie po 2 s zamiast 25 s. Zachowano sześciogodzinny cykl, ręczne sprawdzanie, potwierdzenie restartu i zabezpieczenia aktualizatora.
- Windows i Linux otwierają strumieniowany film z czatu w istniejącym odtwarzaczu. Wiersz bez pliku lokalnego nie tworzy InlineVideo, więc wcześniej dekoder mógł odtwarzać dźwięk bez widocznego obrazu.
- Android i serwer pozostają bez zmian.

```text
Windows → podpis aplikacji i podpis helpera równolegle → wspólny wynik
ZIP → weryfikacja skrótów → skan i odczyt z tego samego uchwytu
Przygotowanie → zatwierdzony spis plików → dziennik → ponowna kontrola przed zamianą
Czat → źródło RAM → MediaViewer → kolejne klatki
```

## Evidence

Windows, pięć prób na podpisanej instalacji 0.2.33 o rozmiarze 569 283 708 B. Mediana czasu weryfikacji podpisów wyniosła 2099 → 1683 ms. Mediana sprawdzenia plików przed przygotowaniem transakcji wyniosła 1379 → 730 ms. Czasy etapów nie uwzględniają sieci i restartu.

Oprogramowanie renderujące Slint pokazało 0 pikseli klatki bez widoku, a po poprawce 57 600 czerwonych i 57 600 zielonych w kolejnych klatkach. Osobna próba FFmpeg odtworzyła 12 klatek po zmianie głośności.

## Merge Danger

Zmiana dotyczy klientów desktopowych. Otwarte uchwyty Windows wykluczają podmianę pakietu podczas weryfikacji. Błąd dowolnego podpisu zatrzymuje operację. Dla wdrożonych klientów powrót wymaga wyższej podpisanej wersji. Updater z 0.2.33 sam pobiera 0.2.34 na dotychczasowych zasadach.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --locked -p orbitchat-update-core -p orbitchat-update",
      "environment": "Windows local headless, Rust 1.98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "updater.log, 94 passed, 2 ignored"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --locked -p orbitchat-update-core --test authority real_private_self_signed_fixture_requires_exact_policy_and_digest -- --ignored",
      "environment": "Windows local headless, Rust 1.98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "signed.log, 1 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --manifest-path screenshare/Cargo.toml --locked -p screenshare --bin screenshare chat::media::tests -- --nocapture",
      "environment": "Windows local headless, Rust 1.98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "media-green2.log, 7 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Ubuntu GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Pending PR workflow",
      "reason": "Pre-publication local run on Windows only."
    }
  ],
  "limitations": [
    "Headless test uses synthetic frames. No physical GUI, private media or production deployment.",
    "One ignored Windows test requires removing a trusted certificate. It was not run.",
    "Initial render probe did not compile. After correction it reproduced the missing surface. Final test accounts for viewer entrance opacity."
  ]
}
```
