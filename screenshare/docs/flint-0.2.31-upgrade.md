# Flint 0.2.31 — zgodność aktualizacji

Lokalny kandydat w `work/flint-cross-platform-integration-20261210`, na podstawie kodu z PR #249 `c53b2439a10617dc73b37832838be0b00e38727e`. Pełna historia audytów pozostaje w lokalnym worktree. Publiczna gałąź PR odpowiada wyjściowemu kandydatowi 0.2.30.

## Changelog

- Windows i Arch Linux mają wersję 0.2.31. Most aktualizacji Arch przechodzi z `orbitchat-rust 0.2.30-22` na `0.2.31-21`. Odrębny pakiet `flint-chat` do instalacji bezpośredniej ma wersję `0.2.31-1`.
- Linux dzieli regułę wyznaczania katalogu aktualizatora między aplikacją i helperem. Ścieżka uwzględnia nazwę profilu oraz adres API przy przygotowaniu transakcji i potwierdzaniu gotowości po starcie.
- Wydanie Android Kotlin/Compose zachowuje identyfikator Slinta `dev.flint` i zwiększa kod do 20231. Wydanie debug zachowuje osobną tożsamość `dev.flint.kotlin`.
- Kotlin odczytuje istniejący sejf sesji i zapisuje po odświeżeniu format zgodny ze Slintem. Błędy przejściowe dostępu pozostawiają sejf. Znany uszkodzony format i definitywne wygaśnięcie wymagają nowego logowania.
- Pierwszy start importuje motyw, obsługiwane preferencje przechwytywania i audio oraz zapamiętaną nazwę i wybór zapamiętywania. Każdy jawny wybór Kotlin ma pierwszeństwo, a znacznik i ustawienia są zapisywane jedną transakcją. Oryginalne pliki aplikacji pozostają dostępne przy odzyskaniu Slinta.
- Ekran aktualizacji Compose używa kanału Android ARM64 wraz z walidacją pakietu, wersji, SHA-256 i podpisu oraz systemowym potwierdzeniem instalacji.

## Preflight

Publiczne podpisane manifesty natywne stable i 0.2.30 odpowiadały tej samej wersji i sumie. Publiczna wersja Android to 0.2.29, kod 20229. Wersjonowane adresy 0.2.31 zwróciły HTTP 404. Na origin i lokalnie brakowało tagu 0.2.31. Android 0.2.30 użyty jako wejście w próbach pochodzi z zachowanego archiwum lokalnego, a nie z aktualnego kanału publicznego. [Manifest natywny](https://ghostdrive.zapto.org/native/native-update-manifest.json) · [Manifest Android](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json)

Podczas zmiany APK Android zachowuje UID i katalog aplikacji, jeśli zgadza się identyfikator i podpis. Próba migracji ma sprawdzić również odczyt przez ten sam alias Android Keystore po wymianie pakietu. [Reguły aktualizacji Androida](https://developer.android.com/google/play/app-updates) · [Android Keystore](https://developer.android.com/privacy-and-security/keystore)

## Zakres danych i odzyskiwania

Sejf `no_backup/session.enc` pozostaje w swoim miejscu. Ustawienia i pliki Slinta pozostają źródłem do cofnięcia. Kotlin mapuje także pięć kolorów własnego motywu oraz FPS 24 i 120. Wybór urządzeń, niestandardowe dźwięki, ustawienia geometrii połączenia i styl układu wiadomości Slinta pozostają w przechowywanych plikach. Kotlin stosuje własne kontrolki, ustawienia domyślne i odtwarza dane konta z serwera.

Android PackageManager chroni dane po odrzuconej aktualizacji. Dla zatwierdzonej wersji produkcyjnej plan odzyskania to podpisane wydanie naprawcze z tym samym identyfikatorem i wyższym kodem lub odtworzenie całej odtwarzalnej instalacji testowej.
