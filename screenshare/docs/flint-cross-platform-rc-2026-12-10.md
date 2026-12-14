# Flint 0.2.30 — lokalna integracja i walidacja RC

Kod wyjściowego RC `776c4495bb262227bba23712955e265c28d20715`. Bazowy RC `826da5a80e119e38dabff9a7556202f6cadbe847`. Gałąź `work/flint-cross-platform-integration-20261210` i worktree `I:/OrbitChat-worktrees/flint-cross-platform-integration-20261210`.

## Preflight PR #249

Bazą PR jest `origin/integration` na `2825ec7390930d71de2ab58b53393f592bd07992`. Wysłany snapshot `4dd15d9591cb3fac1162d288db84544554220cf9` ma poza dokumentacją tę samą treść co lokalny kod `3ea36b575e17abf3316178ea9e9355e41f32f684`. Archiwalne dokumenty z identyfikatorami prób pozostały w lokalnej historii. Wysłano tylko zdalną gałąź RC. [PR](https://github.com/socir9/OrbitChat/pull/249)

Końcowy przegląd wskazał regresję importu A → B → A. Test instrumentacyjny bazowej wersji zwrócił kod 1, ponieważ import B zwalniał blokadę A. Poprawka przypisuje blokadę każdej rozmowie. Test celowany przeszedł, a pełna instrumentacja na odłączonym AVD zakończyła się **39/39 PASS**. Kotlin unit przeszedł 30/30. RED i GREEN są w `I:/OrbitChat-worktrees/flint-rc-closure-artifacts/pr-import-fix`.

Ponownie zbudowane i podpisane APK trzech ABI odpowiadają kodowi `c34410f101291b52f8688b3a969b9bc898830163`. Ich manifest jest w `I:/OrbitChat-worktrees/flint-rc-closure-artifacts/release-c34410f10129-android-r1/artifact.json`. Nagłówki produkcyjne Windows i Linux pozostały w źródłach takie same, więc zachowano ich podpisaną referencję `776c4495bb262227bba23712955e265c28d20715`.

Pierwsze CI na Ubuntu zwróciło 101 ze względu na wymaganie Clang 21 w przypiętym WebRTC, a Windows zwrócił 101, ponieważ konfiguracja testowa przykładu `backend-preview` nie importowała dwóch modułów zapisu Androida. Workflow Linux wybiera Clang 21 i ogranicza klucz APT do zaufanego repozytorium LLVM. Po dołączeniu tych samych modułów testowych co w aplikacji lokalna próba przykładu Windows dała 100/100 PASS. Obie zmiany są niezależnie sprawdzone i nie zmieniają aplikacji produkcyjnych. [Pierwszy przebieg ScreenShare](https://github.com/socir9/OrbitChat/actions/runs/48653258769) · [Przebieg po poprawkach kompilacji](https://github.com/socir9/OrbitChat/actions/runs/48656690735)

Publiczny kanał natywny już zawiera inne 0.2.30 pod tym samym URL Windows. Porównanie żywego pliku wykonywalnego i RC wykazało zgodny przypięty certyfikat Authenticode. Zweryfikowano rzeczywiste publiczne pakiety przejściowe Arch 0.2.29-21 i 0.2.30-22, każdy z podpisanym manifestem Ed25519 i pasującymi SHA-256/SHA-512. Lokalny 0.2.30-21 ma niższy `pkgrel`. Publikacja natywna wymaga nowego wolnego SemVer, ponownego zbudowania i oddzielnego testu instalacji oraz rollbacku. [Native stable](https://ghostdrive.zapto.org/native/native-update-manifest.json) · [Manifest 0.2.30](https://ghostdrive.zapto.org/native/releases/0.2.30/native-update-manifest.json)

Odczyt rzeczywistego APK `dev.flint` 0.2.29 potwierdził ten sam odcisk certyfikatu co w nowym Kotlin APK, ale `dev.flint.kotlin` jest inną aplikacją. Obecny użytkownik wymaga odrębnego wydania `dev.flint` lub zatwierdzonej i zweryfikowanej migracji. [Manifest mobilny](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json)

## Aktualny snapshot PR i przebudowa

Zdalny HEAD PR #249 to `c53b2439a10617dc73b37832838be0b00e38727e`, a lokalny kod i testy odpowiadają `294f8937a4c4a65fdfeef86158c569cb2eea01ed`. Porównanie całych drzew wykazało różnice tylko w dokumentacji. Wcześniejszy stan `4dd15d9` opisany powyżej zachowano jako checkpoint diagnozy.

- Ubuntu po włączeniu Clang 21 zgłosiło próbę użycia zewnętrznego wejścia przez lokalny demukser. `61ae224` ogranicza lokalne demuksery oraz protokoły. Windows 2/2, próbki dekodowania Windows 35/35, FFplay PCM przez stdin i Arch 4/4 przeszły. Arch użył izolowanego harnessu z tym samym modułem. [Dowód hosted](https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009264)
- Windows hosted zaliczył pełny workspace, a osobny headless test aktualizatora nie trafiał w przycisk podczas animacji zwężania. Lokalny test z kontrolowanym zegarem odtworzył asercję kodem 101. `571f6a6` doprowadza animację do końca przed kliknięciem. GREEN i trzy powtórki dały kod 0. Zmiana dotyczy wyłącznie przykładu testowego. [Dowód hosted](https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009837)
- Ubuntu po poprawce mediów zaliczyło 117 testów biblioteki i potwierdziło ograniczenia FFmpeg. Binarne testy przerwał brak ekranu przy inicjalizacji xcb. `7156885` stosuje istniejący plugin Qt offscreen w całym zadaniu Linux. Kontrolowana próba procesu Qt w kontenerze bez sieci przeszła w trybie offscreen, a z `xcb` zakończyła się kodem 134. [Dowód hosted](https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573569633)
- Windows hosted zaliczył workspace, poprawiony updater i pakowanie. Test dry-run Pythona dostał dwie nazwy tego samego katalogu TEMP. Lokalny alias odtworzył błąd. `61331ed` porównuje dokładną ścieżkę kanoniczną. Windows i Arch przeszły 9/9 testów Python, Arch także 6/6 pakowania. [Dowód hosted](https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573570062)
- Ubuntu po ustawieniu Qt offscreen zaliczyło 123/124 testy binarne. Pozostały test głośności ujawnił przedwczesne zakończenie FFplay. Ten sam FFplay 6.1.1 w izolowanym Ubuntu wykazał brak ALSA ze standardową konfiguracją i odebrał syntetyczny PCM z SDL dummy bez błędu. `294f893` przenosi ustawienia istniejącego runnera headless do zadania Linux. [Dowód hosted](https://github.com/socir9/OrbitChat/actions/runs/48672272232/job/149601495145)
- Niezależne review objęło nowy kod, test aktualizatora i zgodność podpisanych artefaktów z produkcyjnymi wejściami. [Bieżące natywne CI dla c53b243](https://github.com/socir9/OrbitChat/actions/runs/48676272297)

Końcowe CI dla `c53b243` dało PASS na Windows i Ubuntu. Zapisano i odczytano cztery pokwitowania Windows z pierwszego podejścia oraz pięć Ubuntu z drugiego po zamknięciu runnera sygnałem systemowym. Zaliczone są też Android ARM64, Compose, format raportu i GitGuardian. PR ma tryb Ready for review. Publikacja pozostaje zablokowana do przydzielenia nowego wydania natywnego i decyzji o ścieżce Androida. [Końcowy ScreenShare](https://github.com/socir9/OrbitChat/actions/runs/48676272297)

Pakiety Windows i Arch, weryfikowane pod przypiętą polityką, przebudowano z `61ae224954363361637c4ad82a714d8e122f6ac5`. Trzy produkcyjnie podpisane ABI APK odpowiadają `c34410f101291b52f8688b3a969b9bc898830163`. W `I:/OrbitChat-worktrees/flint-rc-closure-artifacts/pr-artifact-source-binding.json` znajdują się sumy, przypięty kod dla każdej platformy i ponowny readback podpisów. Manifest 0.2.30 jest lokalny. Instalacja aktualizacji na kopii dotychczasowego klienta stanowi osobną bramę zgodnie z `PLAN-wydania-po-PR-249.md`.

## Integracja

| Źródło | Przypięty HEAD |
| --- | --- |
| Odświeżone `origin/integration` | `2825ec7390930d71de2ab58b53393f592bd07992` |
| Android | `02e210962bcd273fbc5571ea6cfac5cd03e00c03` |
| Desktop | `abe498f11a5be6a7f768c6a5a23fe93ea41c7539` |
| Wspólna baza audytów | `140eb934a05a80898311593ffa0c921e14f23261` |

Merge `79c754e` rozwiązał pięć konfliktów Androida z aktualnym upstream. Zachowano edycję tekstu podczas wysyłania, blokady przypisane do rozmowy, kontrolki 48 dp, nowe motywy, pełny ekran, wygaśnięcie zaproszeń oraz zakresy wideo z ETag. Merge `6356758` dołączył desktop i zachował kompaktowe karty audio w wirtualizowanej historii. Obie gałęzie i aktualne `origin/integration` są przodkami kodu wydania. `49b2795` podniósł numer desktopu do 0.2.30. Review wykryło, że pełne pobranie awaryjne wideo omijało odłączanie pliku podglądu. `826da5a` przypisał plik do konkretnego podglądu, zabezpieczył zakończenie pobierania po zmianie podglądu oraz uwzględnił aktywne zapisy przy wylogowaniu.

## Domknięcie udostępniania Android → Windows

1. **Regresje jednostkowe.** Bazowy Android przekazywał do SDK 0 × 0 i początkowe 15 FPS przy żądaniu 60 FPS. Test RED wykazał te wartości. `776c449` przekazuje dodatnie wymiary wyświetlacza w kolejności wymaganej przez LiveKit i ustawia żądany FPS przed publikacją. Usunięto opóźniony reset powierzchni. Test po poprawce sprawdza pierwszą publikację i ponowny start. Przeszło 28/28 testów celowanych i 131/131 całego modułu shared. Starszy test DeviceChecks skompilowano po pobraniu brakującej zależności. [Kod publikacji LiveKit 2.29.0](https://raw.githubusercontent.com/livekit/client-sdk-android/v2.29.0/livekit-android-sdk/src/main/java/io/livekit/android/room/participant/LocalParticipant.kt) · [Kod przechwytywania LiveKit 2.29.0](https://github.com/livekit/client-sdk-android/blob/v2.29.0/livekit-android-sdk/src/main/java/io/livekit/android/room/track/LocalScreencastVideoTrack.kt)
2. **Przewód między klientami.** Poprzedni peer testowy nie ogłaszał listy obsługiwanych kodeków, więc próba AVD zatrzymywała się przed systemowym oknem zgody. Peer ogłasza teraz zdolności własnej fabryki WebRTC tak samo jak produkcyjny klient. Bazowy APK z poprawionym peerem odebrał 14 i 19 klatek, co oddziela problem konfiguracji testu od poprawki parametrów Androida. Finalny wariant przeszedł systemową zgodę, uruchomienie usługi pierwszoplanowej, publikację, subskrypcję, zmiany RGB, zwolnienie klatki po zatrzymaniu i powtórny start z nową zgodą.
3. **Niezależny przegląd.** Sprawdzono diff, dobór formatu i FPS, zachowanie zgody i generacji przy zatrzymaniu oraz indeksowanie bufora RGBA. Przegląd nie wykazał blokującej regresji. Próbę renderowania wykonano oddzielnie na Windows w AppWindow z rendererem Slint offscreen.

| Środowisko, finalny kod | Android → Windows w dwóch cyklach | Wynik |
| --- | --- | --- |
| Izolowany AVD | VP8, 1080 × 2400, 20 i 12 nowych klatek | Wszystkie cztery fazy kolorów w każdym cyklu |
| Fizyczny Samsung SM-S938B | H.264, 1440 × 3120, 13 i 12 nowych klatek | Wszystkie cztery fazy kolorów w każdym cyklu |
| AVD i renderer Windows Slint | VP8, 11 i 12 nowych klatek | Wszystkie cztery fazy kolorów w pikselach renderowanego AppWindow |

Licznik obejmuje próbkę do chwili spełnienia kryterium kolorów, więc nie jest pomiarem FPS. W kierunku Windows → Android również potwierdzono dekoder H.264. Testy ruchu izolowały wideo od przechwytywania dźwięku urządzenia. Render Windows wykonano bez fizycznego okna i GPU.

Na Samsungu starszy `dev.flint.kotlin` i testowy `dev.flint.kotlin.rc` były zainstalowane jednocześnie pod odrębnymi UID. Użytkownik dwukrotnie wskazał osobną aplikację Flint Pattern Lab. Odczyt systemu potwierdził dla obu prób typ RECORD_CONTENT_TASK i UID wzorca. Stosowano systemową zgodę przy każdym starcie. [Kod wyboru aplikacji w AOSP](https://github.com/aosp-mirror/platform_frameworks_base/blob/main/packages/SystemUI/src/com/android/systemui/mediaprojection/appselector/MediaProjectionAppSelectorActivity.kt)

Surowe wyniki, pokwitowania i narzędzia prób są w `I:/OrbitChat-worktrees/flint-rc-closure-artifacts`. Zatrzymano własny AVD i Compose, usunięto tylko tymczasowe pakiety z Samsunga, a stary UID i gotowość oryginalnego backendu zweryfikowano ponownie.

## Kontrakty i macierz testów

| Obszar | Kryterium i wynik |
| --- | --- |
| Logowanie, REST i tekst | **PASS** na lokalnym Compose i bezokienkowym kliencie Rust Windows. Wiadomość Windows dotarła do aktywnego UI Androida, a odpowiedź Androida do odczytu Rust. |
| WebSocket i synchronizacja | Zdarzenia posługują się wspólnymi identyfikatorami wiadomości i sesji. Aktywny czat otrzymał tekst i załącznik lokalnego peera. Przegląd wskazał potencjalną utratę różnych ID starszych wiadomości w szybkim przebiegu `conflate()`; ten szczególny scenariusz pozostaje NOT RUN. |
| Multimedia | **PASS** w AVD i SM-S938B dla obrazu PNG 650 B. Rodzimy klient Rust przesłał plik przez MinIO, Android pobrał identyczne bajty SHA-256 i usunął plik podglądu po zamknięciu. Upstream Range/ETag i ścisłe originy zachowano. |
| Rozmowy, obraz i dźwięk | **PASS** obrazu w obu kierunkach. Windows → AVD i SM-S938B H.264; Android → Windows VP8 na AVD i H.264 na Samsungu. Cztery fazy kolorów potwierdzono po obu startach na każdym urządzeniu. Odsłuch Windows → Samsung ma odrębne potwierdzenie użytkownika z bazowego RC. |
| Reconnect | **PASS** dla rozłączenia natywnego klienta Rust i ponownego wejścia do tej samej rozmowy z generacją 2. Android utrzymał kontrolki rozmowy i wrócił do Home po zakończeniu. Utrata sieci po stronie telefonu pozostaje poza bieżącym przebiegiem. |
| Długa historia | **PASS** w testach skali i nawigacji Windows oraz instrumentacji Android. Na Linuksie trzy testy modułu układu obejmują kotwicę prepend, zmienną wysokość i ograniczony zakres dużej historii. Przebieg między urządzeniami z odzyskiwaniem wielu stron pozostaje NOT RUN. |
| Odsłuch fizyczny | **PASS** dla Windows → SM-S938B. Użytkownik potwierdził wyraźną słyszalność syntetycznych tonów. |
| Testy kodu | Z bazowego RC zachowano dowód 141 regresji Windows, 103 testów aktualizacji/wydania i trzech testów układu historii Linux. W aktualnym RC powtórzono headless UI i media na Windows i Linuksie oraz Qt/X11 w Xvfb. Android shared 131/131, Kotlin 30/30, instrumentacja 38/38 na aktualnym kodzie. |
| Aktualizacje | **PASS** dla podpisu i powiązania natywnego manifestu Ed25519 z ZIP Windows i pakietem przejściowym Arch. Istniejący kanał mobilny obsługuje `dev.flint`. Kotlin `dev.flint.kotlin` wymaga własnego kanału aktualizacji. Instalacja aktualizacji na stanowisku produkcyjnym pozostaje NOT RUN. |
| Konfiguracja wydania | **PASS** przypiętej konfiguracji produkcyjnej, ABI, SHA-256 i podpisów. Android release nie zawiera debugowego tonu ani endpointów LAN; cleartext i debuggable są wyłączone. Androidowe APK mają przypięty certyfikat, a Windows podpisy Authenticode zatwierdzone przez lokalny łańcuch zaufania. |

Próby działają na izolowanej usłudze testowej. Czytanie wersji endpointów produkcyjnych pochodzi z manifestów i DEX, a ruch klientów używa kontrolowanego loopback. Warunki odbioru AAC, wszystkich kodeków, sprzętowego pulpitu Linux oraz interaktywnej instalacji Windows pozostają poza wykonanym zakresem. Natywny test Windows używa kodu produkcyjnego Rust ze sterownikiem syntetycznym i osobnym większym stosem głównym. Pierwsze uruchomienia debugowego sterownika przekroczyły domyślny stos; zachowano awarie oraz poprawione wywołanie linkera.

## Artefakty

Wszystkie aktualne podmanifesty wskazują `776c4495bb262227bba23712955e265c28d20715`. Manifest zbiorczy i podpisany manifest aktualizacji są w `I:/OrbitChat-worktrees/flint-rc-closure-artifacts/release-776c4495bb26-manifests-r1`. Zestaw bazowy zachowano oddzielnie.

- **Windows x86_64**. Podpisany ZIP runtime, podpisane Setup i Uninstall oraz zweryfikowane identyczne aliasy Flint. Próby UI i mediów wykonano bez instalatora.
- **Linux x86_64**. ELF i pakiety `flint-chat` i `orbitchat-rust` Arch. Podpis Ed25519 manifestu obejmuje skróty pakietu przejściowego updatera. Osobny podpis pakietu PGP nie stanowi części tego lokalnego kanału.
- **Android**. Podpisane wersje arm64-v8a, armeabi-v7a i x86_64 z istniejącym kluczem wydania. Podpis v3 jest zweryfikowany od minSdk 28. Próby urządzeniowe wykonano na jednoznacznie oznaczonych wariantach testowych.

## Changelog

- Domknięcie RC. Android ustala dodatnie wymiary wyświetlacza i żądany FPS przed publikacją. Peer testowy deklaruje kodeki własnego dekodera. Ruchomy wzorzec przechodzi start, Stop i ponowny start na AVD i Samsungu.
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
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\",\"--tests\",\"dev.flint.MediaIsolationTest.sourceScreenPublishesNativeDimensionsAndRequestedFpsOnEachStart\"]",
      "environment": "Android JVM, tryb source przed poprawką",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-screen-sizing-red.json",
      "reason": "Oczekiwane RED. Stare źródło publikuje 0 × 0 i początkowe 15 FPS."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\",\"--tests\",\"dev.flint.MediaIsolationTest\"]",
      "environment": "Android JVM, 28 testów celowanych",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-screen-sizing-green-targeted.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\"]",
      "environment": "Android JVM, 131 testów wspólnych",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-screen-sizing-shared-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--no-daemon\",\"--console=plain\",\"--max-workers=2\",\":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Kompilacja starszego DeviceChecks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-screen-sizing-devicechecks-compile.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/kotlin\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testDebugUnitTest\",\":app:assembleDebug\",\":app:assembleDebugAndroidTest\"]",
      "environment": "Kotlin/Compose, 30 unit testów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-kotlin-final.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:\\\\OrbitChat-worktrees\\\\flint-rc-closure-artifacts\\\\android-instrumentation.ps1\",\"-Exact\"]",
      "environment": "Android AVD API 36, 38 testów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/android-instrumentation-final.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\flint-rc-closure-artifacts\\\\closure.py\"]",
      "environment": "Bazowy APK z poprawionym peerem Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/avd-corrected-peer-baseline-app.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:/OrbitChat-worktrees/flint-rc-closure-artifacts/closure.py\"]",
      "environment": "Finalny RC debug, AVD i natywny odbiorca Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/avd-final-motion.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\flint-rc-closure-artifacts\\\\closure.py\",\"--physical\"]",
      "environment": "Finalny RC debug na Samsungu, dwie zgody i kontrola UID",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/samsung-final-motion-retry.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:/OrbitChat-worktrees/flint-rc-closure-artifacts/closure.py\"]",
      "environment": "Rzeczywiste klatki AVD w komponencie AppWindow Slint offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/avd-final-render-motion.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:/OrbitChat-worktrees/flint-rc-closure-artifacts/release-tools/release-manifests.ps1\",\"-SourceSha\",\"776c4495bb262227bba23712955e265c28d20715\"]",
      "environment": "SHA-256 wszystkich platform i podpis Ed25519",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/manifest-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"I:\\\\OrbitChat-worktrees\\\\flint-rc-closure-artifacts\\\\cleanup.ps1\"]",
      "environment": "Zamknięcie własnego Compose i AVD, kontrola stanu Samsunga",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/evidence/fixture-restore.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"-B\", \"/audit/linux-x11-probe.py\", \"/out/linux-release/screenshare\", \"/out/native-x11\"]",
      "environment": "Finalny Arch Linux x86_64, Qt/X11 w izolowanym Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-rc-closure-artifacts/release-776c4495bb26-linux-r1/evidence/linux-release-native-x11.json"
    }
  ],
  "limitations": [
    "Próby transportu korzystały z klientów testowych i lokalnych danych. Windows Rust działał headless.",
    "Podpisane artefakty wskazują wspólny commit kodu. Raport jest osobnym commitem dokumentacji.",
    "Fizyczne udostępnianie pozostaje niezaliczone. Odsłuch Windows → Samsung potwierdził użytkownik.",
    "Instalacja na stanowiskach produkcyjnych i kanał aktualizacji Kotlin poza wykonaną walidacją.",
    "Próba fizyczna przechwytuje osobną aplikację z czterema kolorami, po normalnej zgodzie Androida.",
    "Test renderowania dotyczy produkcyjnego komponentu Slint działającego offscreen na Windows."
  ]
}
```
