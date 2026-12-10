# Flint 0.2.30 — lokalna integracja i walidacja RC

Kod artefaktów `826da5a80e119e38dabff9a7556202f6cadbe847`. Gałąź `work/flint-cross-platform-integration-20261210` i worktree `I:/OrbitChat-worktrees/flint-cross-platform-integration-20261210`.

## Integracja

| Źródło | Przypięty HEAD |
| --- | --- |
| Odświeżone `origin/integration` | `2825ec7390930d71de2ab58b53393f592bd07992` |
| Android | `02e210962bcd273fbc5571ea6cfac5cd03e00c03` |
| Desktop | `abe498f11a5be6a7f768c6a5a23fe93ea41c7539` |
| Wspólna baza audytów | `140eb934a05a80898311593ffa0c921e14f23261` |

Merge `79c754e` rozwiązał pięć konfliktów Androida z aktualnym upstream. Zachowano edycję tekstu podczas wysyłania, blokady przypisane do rozmowy, kontrolki 48 dp, nowe motywy, pełny ekran, wygaśnięcie zaproszeń oraz zakresy wideo z ETag. Merge `6356758` dołączył desktop i zachował kompaktowe karty audio w wirtualizowanej historii. Obie gałęzie i aktualne `origin/integration` są przodkami kodu wydania. `49b2795` podniósł numer desktopu do 0.2.30. Review wykryło, że pełne pobranie awaryjne wideo omijało odłączanie pliku podglądu. `826da5a` przypisał plik do konkretnego podglądu, zabezpieczył zakończenie pobierania po zmianie podglądu oraz uwzględnił aktywne zapisy przy wylogowaniu.

## Kontrakty i macierz testów

| Obszar | Kryterium i wynik |
| --- | --- |
| Logowanie, REST i tekst | **PASS** na lokalnym Compose i bezokienkowym kliencie Rust Windows. Wiadomość Windows dotarła do aktywnego UI Androida, a odpowiedź Androida do odczytu Rust. |
| WebSocket i synchronizacja | Zdarzenia posługują się wspólnymi identyfikatorami wiadomości i sesji. Aktywny czat otrzymał tekst i załącznik lokalnego peera. Przegląd wskazał potencjalną utratę różnych ID starszych wiadomości w szybkim przebiegu `conflate()`; ten szczególny scenariusz pozostaje NOT RUN. |
| Multimedia | **PASS** w AVD i SM-S938B dla obrazu PNG 650 B. Rodzimy klient Rust przesłał plik przez MinIO, Android pobrał identyczne bajty SHA-256 i usunął plik podglądu po zamknięciu. Upstream Range/ETag i ścisłe originy zachowano. |
| Rozmowy, obraz i dźwięk | **PASS** dla sygnalizacji i wspólnego H.264 w kierunku Windows → AVD i SM-S938B. Próbki pikseli z własnego okna AVD odzyskały kolejność czerwony–zielony–niebieski–szary ze wzorca przesyłanego przez Windows. Powtórka udostępniania AVD nie potwierdziła kompletu wideo i dźwięku po stronie Rust. Odczyt błędu lub licznika w dowodzie `interop-avd-media.log`. Fizyczna próba Android → Windows pozostaje niezaliczona. MediaProjection w odczycie celu przypisał udostępnienie do UID starszego Flinta, mimo wyboru wariantu RC. Zatrzymano projekcję. W ostatniej próbie wstrzymano ton; nie zapisano obrazu z fizycznego telefonu. |
| Reconnect | **PASS** dla rozłączenia natywnego klienta Rust i ponownego wejścia do tej samej rozmowy z generacją 2. Android utrzymał kontrolki rozmowy i wrócił do Home po zakończeniu. Utrata sieci po stronie telefonu pozostaje poza bieżącym przebiegiem. |
| Długa historia | **PASS** w testach skali i nawigacji Windows oraz instrumentacji Android. Na Linuksie trzy testy modułu układu obejmują kotwicę prepend, zmienną wysokość i ograniczony zakres dużej historii. Przebieg między urządzeniami z odzyskiwaniem wielu stron pozostaje NOT RUN. |
| Odsłuch fizyczny | **PASS** dla Windows → SM-S938B. Użytkownik potwierdził wyraźną słyszalność syntetycznych tonów. |
| Testy kodu | Windows 141 PASS w regresjach czatu, historii, miniaturek, mediów i klienta, oraz 103 PASS w zestawach aktualizacji/wydania. Linux 3 PASS układu historii, headless UI, dekodowanie próbki i okno Qt/X11 w Xvfb. Android shared 130/130, Kotlin 30/30, instrumentacja 38/38 po ostatniej zmianie. |
| Aktualizacje | **PASS** dla podpisu i powiązania natywnego manifestu Ed25519 z ZIP Windows i pakietem przejściowym Arch. Istniejący kanał mobilny obsługuje `dev.flint`. Kotlin `dev.flint.kotlin` wymaga własnego kanału aktualizacji. Instalacja aktualizacji na stanowisku produkcyjnym pozostaje NOT RUN. |
| Konfiguracja wydania | **PASS** przypiętej konfiguracji produkcyjnej, ABI, SHA-256 i podpisów. Android release nie zawiera debugowego tonu ani endpointów LAN; cleartext i debuggable są wyłączone. Androidowe APK mają przypięty certyfikat, a Windows podpisy Authenticode zatwierdzone przez lokalny łańcuch zaufania. |

Próby działają na izolowanej usłudze testowej. Czytanie wersji endpointów produkcyjnych pochodzi z manifestów i DEX, a ruch klientów używa kontrolowanego loopback. Warunki odbioru AAC, wszystkich kodeków, sprzętowego pulpitu Linux oraz interaktywnej instalacji Windows pozostają poza wykonanym zakresem. Natywny test Windows używa kodu produkcyjnego Rust ze sterownikiem syntetycznym i osobnym większym stosem głównym. Pierwsze uruchomienia debugowego sterownika przekroczyły domyślny stos; zachowano awarie oraz poprawione wywołanie linkera.

## Artefakty

Wszystkie podmanifesty wskazują `826da5a80e119e38dabff9a7556202f6cadbe847`. Manifest zbiorczy i podpisany manifest aktualizacji znajdują się w `I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/release-826da5a80e11-manifests-r1`.

- **Windows x86_64**. Podpisany ZIP runtime, podpisane Setup i Uninstall oraz zweryfikowane identyczne aliasy Flint. Próby UI i mediów wykonano bez instalatora.
- **Linux x86_64**. ELF i pakiety `flint-chat` i `orbitchat-rust` Arch. Podpis Ed25519 manifestu obejmuje skróty pakietu przejściowego updatera. Osobny podpis pakietu PGP nie stanowi części tego lokalnego kanału.
- **Android**. Podpisane wersje arm64-v8a, armeabi-v7a i x86_64 z istniejącym kluczem wydania. Podpis v3 jest zweryfikowany od minSdk 28. Próby urządzeniowe wykonano na jednoznacznie oznaczonych wariantach testowych.

## Changelog

- Desktop 0.2.30. Bufor renderuje ograniczony wycinek historii, zachowuje pozycję czytania, przewijanie, skoki i miniatury. Kompaktowe karty audio korzystają z mierzonej geometrii listy.
- Android 0.2.30-kotlin. Utrzymanie połączenia i właściciela klatek, rzeczywiste przełączanie kamery, odtwarzanie wideo z zakresów oraz porządkowanie pełnych pobrań podglądu. Szybszy czat, odtwarzacz nagrań i kontrolki dostępności zachowują poprawki audytu.
- RC. Podpisane artefakty desktop i trzy ABI Kotlin, z lokalnym testem zgodności ruchu między klientami i przypiętym manifestem aktualizacji desktopu.

Zamknięto nowy projekt Compose i odłączono jego porty, zatrzymano własny AVD, usunięto tymczasową aplikację RC i mapowania ADB. Poprzedni lokalny backend ma readiness 200. Gałęzie i worktree źródłowe zachowano, łącznie z nieśledzonym katalogiem Androida i wcześniejszymi zmianami w trzech historycznych worktree wydania Android. Zachowano stash `ac98415d31f7ea4e16e901b46343188b4877bbae` oraz bundle o SHA-256 `56ece303f51529cfa2abae8d951fe7c7d542b1951fc775345c5260da6f384162`. Wszystkie operacje wydania pozostały lokalne.


## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Zintegrowane źródła desktop, debug, render offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/windows-focused.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"-p\", \"orbitchat-update\", \"-p\", \"orbitchat-release\"]",
      "environment": "Native updater i release-tool, testy lokalne 0.2.30",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/windows-update-release-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"flint-cross-platform-rc-linux-826da5a80e11-r1\",\"/bin/bash\",\"-ec\",\"test \\\"$(cat /out/source-commit.txt)\\\" = 826da5a80e119e38dabff9a7556202f6cadbe847 && rustc --edition 2021 --test /tmp/flint-rc-history-wrapper.rs -o /tmp/flint-rc-history-layout && /tmp/flint-rc-history-layout\"]",
      "environment": "Arch Linux x86_64 w Docker, przypięty moduł układu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/linux-history-layout-recheck.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"-B\", \"/audit/linux-x11-probe.py\", \"/out/linux-release/screenshare\", \"/out/native-x11\"]",
      "environment": "Arch Linux, Qt/X11 w izolowanym Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/release-826da5a80e11-linux-r1/evidence/linux-release-native-x11.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"runuser\", \"-u\", \"flintaudit\", \"--\", \"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/tmp/flint-cross-platform-rc-runtime\", \"--output\", \"/tmp/flint-cross-platform-rc-packages\", \"--with-updater-bridge\"]",
      "environment": "Arch Linux x86_64, dwa pakiety z bieżącego release",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/release-826da5a80e11-linux-r1/evidence/linux-local-arch-packages.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\"]",
      "environment": "JVM Windows, Android shared, 130 testów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/android-shared-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/kotlin\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testDebugUnitTest\",\":app:assembleDebug\",\":app:assembleDebugAndroidTest\"]",
      "environment": "Kotlin/Compose, 30 unit testów, finalny kod",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/android-kotlin-media-final.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\android-instrumentation.ps1\",\"-Exact\"]",
      "environment": "Izolowany AVD API 36 x86_64, 38 testów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/android-instrumentation-final.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\interop.py\"]",
      "environment": "Windows Rust + Android AVD + lokalny Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/interop-avd-recheck.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\interop.py\",\"--physical\"]",
      "environment": "Windows Rust + fizyczny Samsung",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/interop-physical-recheck.json",
      "reason": "Test miał poprawny join i odbiór H.264, jednak przerwano błędny cel projekcji."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\release-tools\\\\release-manifests.ps1\",\"-SourceSha\",\"826da5a80e119e38dabff9a7556202f6cadbe847\"]",
      "environment": "SHA-256 wszystkich platform i podpis Ed25519",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/manifest-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\cleanup.ps1\"]",
      "environment": "Izolowany Compose, ADB i kontrola readiness",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/fixture-restore.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\flint-cross-platform-rc-artifacts\\\\interop.py\",\"--avd-media\"]",
      "environment": "Windows Rust i udostępnianie z AVD",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-cross-platform-rc-artifacts/evidence/interop-avd-media.json"
    }
  ],
  "limitations": [
    "Próby transportu korzystały z klientów testowych i lokalnych danych. Windows Rust działał headless.",
    "Podpisane artefakty wskazują wspólny commit kodu. Raport jest osobnym commitem dokumentacji.",
    "Fizyczne udostępnianie pozostaje niezaliczone. Odsłuch Windows → Samsung potwierdził użytkownik.",
    "Instalacja na stanowiskach produkcyjnych i kanał aktualizacji Kotlin poza wykonaną walidacją."
  ]
}
```
