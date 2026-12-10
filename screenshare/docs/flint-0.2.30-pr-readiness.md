# Flint — weryfikacja kandydata z audytu 0.2.30

Aktualne wejścia native odpowiadają lokalnemu commitowi `61ae224954363361637c4ad82a714d8e122f6ac5`. Podpisane Kotlin APK z c34410f zachowują zgodność źródeł. Wyniki poniżej zachowują wskazanie wcześniejszych przebiegów, a bieżące wyniki hostowane są widoczne w zakładce Checks. Zagregowane wyniki i plan wydania pozostają poniżej.

## Zakres zmian

- Desktop ogranicza liczbę renderowanych wierszy czatu do widoku z buforem. Zachowuje pozycję przewijania i kotwicę, edycje, reakcje, dociąganie kart oraz tożsamość gestów podczas zmian modelu.
- Android porządkuje synchronizację WebSocket, połączenia i cykl życia mediów. Importy załączników mają osobne blokady dla każdej rozmowy i zachowują je podczas przełączania. Przełącza aktywny track kamery i ustala poprawne wymiary wyświetlacza oraz docelowy FPS przed publikacją ekranu.
- Windows i Android przeszły próby rzeczywistego odbioru zmieniających się klatek. Po każdym zatrzymaniu projekcji znikał stary obraz, a ponowne udostępnienie wymagało nowej zgody.

## Wyniki

W porównywalnym natywnym oknie Windows z FemtoVG/OpenGL dla syntetycznej historii 10 000 wiadomości mediana otwarcia spadła z 2,22 s do 31 ms, dopisania ze 135 do 7,5 ms, a P95 od wejścia do renderu ze 175 do 6,6 ms. W końcowej powtórce krótka historia miała 351 ms CPU na sekundę przewijania wobec 790 ms przed poprawką w osobnej serii A/B. Pierwotna baza wynosiła 248 ms/s. Są to pomiary modelu i renderowania UI z kontrolowanymi danymi.

- Windows — 141 regresji klienta i 103 testy aktualizacji. Podpisany runtime oraz instalator zweryfikowano z istniejącym prywatnym publisherem.
- Linux — testy układu historii, headless UI i próba Qt/X11 w Xvfb. Podpis Ed25519 manifestu obejmuje pakiet przejściowy `orbitchat-rust`. Pakiet `flint-chat` pozostaje ścieżką bezpośredniej instalacji.
- Android — 131 testów wspólnych, 30 Kotlin i 39 instrumentacyjnych. Próba A → B → A odtworzyła utratę blokady przed poprawką i przeszła po niej. Trzy ABI APK sprawdzono względem przypiętego certyfikatu wydania i konfiguracji produkcyjnej.
- Interop — aplikacja na emulatorze i fizycznym Samsungu wysłała zmieniające się klatki do Windows w obu cyklach start–stop. Windows odtworzył fazy z emulatora w produkcyjnym komponencie Slint offscreen. H.264 w kierunku Windows → Android również został zdekodowany.

## Bramy publikacji

- Stabilny kanał natywny już publikuje 0.2.30, a jego podpisany ZIP ma inną sumę niż lokalny RC. Adres wydania jest zajęty. Updater porównuje rosnący SemVer, więc zainstalowana wersja 0.2.30 nie przyjmie drugiego zestawu pod tym numerem. Lokalny pakiet przejściowy Arch ma również niższy `pkgrel` od publicznego. Należy wybrać następny wolny numer, podnieść produkty i przebudować oraz podpisać końcowe pliki.
- Kotlin nosi ID `dev.flint.kotlin`. Istniejący kanał mobilny ma `dev.flint` i dotychczasowy kanał aktualizacji. Zgodny certyfikat nie zmienia ID aplikacji. Wydanie aktualizacji mobilnej dla obecnej floty wymaga pakietu `dev.flint` z wyższym `versionCode` albo osobno zatwierdzonej i przetestowanej migracji do Kotlin.
- Fizyczny pulpit Linux, interaktywny upgrade Windows i pełny scenariusz rollbacku na zainstalowanej poprzedniej wersji stanowią osobne próby przed publikacją.

## Odczyt kanałów i ciągłość podpisów

Zaufany weryfikator Ed25519 zaakceptował manifest RC, publiczny manifest stable i wersjonowane manifesty 0.2.29 oraz 0.2.30. Porównano rozmiary i SHA-256 artefaktów RC, a dla pakietów objętych zaufaniem natywnym także SHA-512. Wersja 0.2.31 nie miała tagu ani manifestu pod wersjonowanym URL w sprawdzonym momencie i jest propozycją kolejnego numeru. [Native stable](https://ghostdrive.zapto.org/native/native-update-manifest.json) · [Native 0.2.30](https://ghostdrive.zapto.org/native/releases/0.2.30/native-update-manifest.json)

Podpis Authenticode pliku wykonywalnego z publicznego ZIP i podpis lokalnego RC są ważne dla tego samego przypiętego wydawcy Windows. Faktycznie pobrane pakiety przejściowe Arch 0.2.29-21 oraz 0.2.30-22 odpowiadają swoim podpisanym manifestom i sumom SHA-256/SHA-512. To dowód dostępności bajtów i podpisu manifestu. Instalacja oraz rollback pacman wymagają osobnych prób. [Native 0.2.29](https://ghostdrive.zapto.org/native/releases/0.2.29/native-update-manifest.json)

Pobrany publiczny APK `dev.flint` 0.2.29 i lokalne APK Kotlin przechodzą `apksigner` z tym samym przypiętym odciskiem wydania od API 28. Różne ID pozostają blokadą aktualizacji między tymi liniami. Drzewo źródłowe zawiera także klienta `dev.flint` z konfiguracją `versionCode 20230`. Zbudowanie, podpisanie i próba upgrade jego APK są bramą mobilnej aktualizacji zachowującej obecną linię. [Manifest mobilny](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json)

## Plan wydania i rollback

1. Po przejściu CI i review zatwierdzić dokładny commit wydania, przydzielić wolny numer natywny i wybrać ścieżkę Androida. Odczytać bieżące manifesty ponownie. Zarchiwizować podpisane stable i wersjonowane manifesty, dokładne bajty pakietów poprzedniej wersji, publiczne odciski certyfikatów i sumy.
2. Przebudować natywne artefakty pod nowym numerem. Zweryfikować jeden commit, wersję, aliasy, podpisy, Arch bridge oraz SHA-256 i SHA-512. Użyć istniejącego zaufania i ważnych metadanych. Zweryfikować dostępność podpisanego rollbacku dla każdej wspieranej wersji wejściowej Linuksa.
3. Na osobnych kopiach aktualnych instalacji przeprowadzić aktualizację i wymuszoną awarię startu. Na Windows potwierdzić AppId, zachowany profil, weryfikację starego helpera, nonce potwierdzenia startu i przywrócenie po awarii. Na Linuksie potwierdzić przejście pakietem `orbitchat-rust`, ten sam profil oraz transakcję pacman z podpisanym rollbackiem dokładnej wersji wejściowej. Na Androidzie zweryfikować PackageManager, zgodność ID/podpisu, wyższy code i zachowanie danych na odtwarzalnej kopii.
4. Po osobnej zgodzie operatora umieścić zweryfikowane artefakty pod nowymi niezmiennymi URL, odczytać publiczne sumy i podpisy, a na końcu atomowo przełączyć odpowiedni stabilny manifest. Mobilny manifest pozostaje osobnym krokiem. Sprawdzić klienta przed i po aktualizacji przez jego rzeczywistą ścieżkę.
5. Jeśli pojawi się regresja, wstrzymać kolejne instalacje przez przywrócenie poprzedniego, wciąż ważnego manifestu stable. Dla stanowisk już po aktualizacji użyć potwierdzonego odzyskania lokalnego lub podpisać znany dobry kod pod kolejnym rosnącym numerem. Na Androidzie plan odzyskania musi zachować ID i podpis oraz zgodne `versionCode`. Zachować wadliwe artefakty pod dotychczasowym URL do analizy.

Pierwszy przebieg Linux CI zatrzymał się na Clang 18, ponieważ przypięty WebRTC wymaga Clang 21+. Workflow Ubuntu wybiera teraz Clang 21 z podpisanego repozytorium LLVM. Zmiana dotyczy środowiska CI, a bajty aplikacji pozostają bez zmian. [Log infrastruktury](https://github.com/socir9/OrbitChat/actions/runs/48653258769/job/149534077871)

Pierwszy przebieg Windows CI wykazał brak dwóch modułów zapisu Androida przy kompilacji przykładu backend-preview w trybie --all-targets. Przykład importuje teraz te same moduły międzyplatformowe co aplikacja główna w konfiguracji testowej. Lokalny test przykładu dał 100/100 PASS. [Log Windows CI](https://github.com/socir9/OrbitChat/actions/runs/48653258769/job/149534078493)

Na GitHub Actions Ubuntu 24.04 istniejący test FFmpeg wykrył próbę otwarcia zewnętrznego wejścia mimo ograniczenia protokołów. Lokalny podgląd i odtwarzanie ograniczają także demuksery wejściowe. Zachowano kontenery obsługiwanych załączników oraz wejście PCM dla odtwarzacza. [Log Linux CI](https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009264)

Hosted Windows zaliczył pełny zestaw workspace. Następny krok ujawnił, że headless updates-preview klikał przed końcem animacji zmiany układu po resize. Przykład przewija teraz zegar testowy do końca animacji, zachowuje kliknięcie i wszystkie asercje aktualizatora. [Log hosted Windows](https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009837)

Podpisane ZIP i instalator Windows oraz pakiety Arch przebudowano z wejść tego PR. Ponownie potwierdzono przypięty Authenticode, podpis Ed25519 i sumy lokalnych artefaktów. Kod Kotlin odpowiada podpisanym APK z c34410f. Lokalny manifest pozostaje kandydacki.

Kontrolowany przebieg Windows odtworzył błąd przed przesunięciem zegara i przeszedł po poprawce.

Końcowy Ubuntu host potwierdził test FFmpeg i wszystkie 117 aktywnych testów biblioteki. Testy binarne trafiły następnie na brak ekranu podczas inicjalizacji Qt xcb. Workflow używa teraz dostępnego pluginu offscreen przez całe zadanie Linux. Nie zmieniono poleceń, asercji ani binariów. Syntetyczny proces Qt potwierdził tryb offscreen w kontenerze Arch bez sieci. [Log Ubuntu CI](https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573569633)

Windows hosted zaliczył workspace, poprawiony test aktualizatora i politykę pakowania. Ostatni test Pythona dostał katalog tymczasowy zapisany krótkim aliasem Windows. Test porównuje teraz z tą samą kanoniczną ścieżką, której oczekuje od runnera. Lokalny alias katalogu odtworzył błąd przed zmianą, a pełny zestaw po zmianie przeszedł 9/9. Pozostałe asercje i kod produkcyjny zachowano. [Log Windows CI](https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573570062)

Ubuntu zaliczył inicjalizację Qt i 123 z 124 testów binarnych. Pozostały test odtwarzania uruchamia FFplay, który bez urządzenia ALSA kończy się przedwcześnie. Odtworzono błąd ALSA w izolowanym Ubuntu 24.04 z tą samą wersją FFplay 6.1.1 oraz syntetycznym PCM. Z testowym kanałem SDL dummy przechodzi ten sam potok bez błędu. Workflow używa ustawień istniejącego runnera headless dla Linux. [Log Ubuntu CI](https://github.com/socir9/OrbitChat/actions/runs/48672272232/job/149601495145)

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --workspace --bin screenshare --test chat-history-scale --test chat-history-scroll --test chat-hover --test thumbnail_viewport --features synthetic-media-tests",
      "environment": "Windows x86_64, Slint headless, desktopowa część RC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-update -p orbitchat-release",
      "environment": "Windows, testy native updater i release-tool",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo build --offline --locked --release --workspace --manifest-path screenshare/Cargo.toml; screenshare --verify-ui; screenshare --verify-media; uruchomienie okna z Qt/X11 w izolowanym Xvfb",
      "environment": "Arch Linux x86_64 w Dockerze",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "gradle -p screenshare/android/platform --offline --no-daemon :app:testReleaseUnitTest; gradle -p screenshare/android/kotlin --offline --no-daemon :app:testDebugUnitTest :app:assembleDebugAndroidTest; adb shell am instrument -w dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "JDK 17 i Android API 36 AVD, 131 testów wspólnych, 30 Kotlin, 38 instrumentacyjnych w przebiegu bazowym",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "Rozpocząć lokalną rozmowę z natywnym peerem Windows. Wybrać kontrolowaną aplikację wzorca. Potwierdzić cztery fazy RGB po stronie odbiornika, nacisnąć Stop, potwierdzić zwolnienie klatki i powtórzyć cykl.",
      "environment": "Własny AVD i fizyczny Samsung, lokalny LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "orbitchat-release verify-manifest --config screenshare/update-core/update-trust.json --manifest native-update-manifest.json; weryfikacja Authenticode i SHA-256/512 artefaktów; apksigner verify --verbose --print-certs dla trzech ABI",
      "environment": "Podpisane lokalne artefakty RC, istniejące przypięte klucze",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.FlintUiTest#returningToAConversationKeepsItsOwnImportLocked dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Odłączony AVD, test regresji przed poprawką",
      "result": "FAIL",
      "reason": "Oczekiwany RED. Rozmowa B zwolniła własną blokadę importu rozmowy A.",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "gradle -p screenshare/android/kotlin --offline :app:assembleRelease; apksigner verify --verbose --print-certs dla trzech ponownie podpisanych ABI; orbitchat-release verify-manifest dla RC i publicznych metadanych; porównanie SHA-256/SHA-512",
      "environment": "Przypięte istniejące klucze i odczyt publicznych plików Windows, Android oraz Arch",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions Ubuntu 24.04, Clang 18 przed poprawką workflow",
      "result": "FAIL",
      "source": "self-reported",
      "reason": "Pinned webrtc-sys requires Clang 21 or later for the bundled libc++ headers.",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48653258769/job/149534077871"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions Windows 2022 przed poprawką celu testowego",
      "result": "FAIL",
      "source": "self-reported",
      "reason": "The backend-preview test crate was not importing the two Android save-fixture modules.",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48653258769/job/149534078493"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Windows, 100 testów przykładu po poprawce obu modułów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions Ubuntu 24.04, Clang 21 i dystrybucyjny FFmpeg przed poprawką",
      "result": "FAIL",
      "reason": "Istniejąca regresja wykryła otwarcie zewnętrznego wejścia mimo ograniczenia lokalnych protokołów.",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009264"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --bin screenshare process::tests -- --nocapture --test-threads=1",
      "environment": "Windows x86_64, FFmpeg 8.1.0, dwa testy modułu procesu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --manifest-path /tmp/flint-policy/Cargo.toml -- --nocapture --test-threads=1",
      "environment": "Cztery istniejące testy process.rs w izolowanym kontenerze Arch bez sieci, FFmpeg n9.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "orbitchat-release verify-windows-file i verify-manifest, ponowny SHA-256 lokalnych artefaktów",
      "environment": "Pakiety Windows i Arch po zmianie demukserów, weryfikowane pod przypiętą polityką wydania",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 run --locked --manifest-path screenshare/Cargo.toml --example updates-preview",
      "environment": "GitHub Actions Windows 2022 przed synchronizacją animacji układu headless",
      "result": "FAIL",
      "reason": "Kliknięcie w wąskie okno następowało przed ukończeniem animacji układu.",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48656690735/job/149547009837"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml --example updates-preview",
      "environment": "Lokalny Windows x86_64, rzeczywisty komponent Slint, syntetyczny checker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions Ubuntu 24.04, przed ustawieniem Qt offscreen w całym zadaniu",
      "result": "FAIL",
      "reason": "Wykonano 117 testów biblioteki. Binarny zestaw testów zatrzymał się przy uruchomieniu xcb bez dostępnego ekranu.",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573569633"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -B -m unittest discover -s screenshare/scripts -p test_task_workflow.py -v",
      "environment": "GitHub Actions Windows 2022, przed poprawką testu z krótką ścieżką",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48664255288/job/149573570062",
      "reason": "Przed zmianą test porównywał krótki alias TEMP z kanonicznym wynikiem runnera."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -B -m unittest discover -s screenshare/scripts -p test_task_workflow.py -v",
      "environment": "Lokalny Windows x86_64, proces z TEMP przez izolowany alias katalogu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions Ubuntu 24.04, Qt offscreen działa, przed dołączeniem sterowników SDL dummy",
      "result": "FAIL",
      "reason": "FFplay kończył proces przed zakończeniem testu zmiany głośności.",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/48672272232/job/149601495145"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Przesłanie syntetycznego PCM do FFplay z tymi samymi argumentami klienta i testowymi sterownikami SDL dummy",
      "environment": "Izolowany kontener Ubuntu 24.04, FFplay 6.1.1, bez urządzeń hosta",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/flint-0.2.30-pr-readiness.md"
    }
  ],
  "limitations": [
    "Próby transportu korzystały z kontrolowanych danych i lokalnego backendu. Render Windows z emulatora potwierdzono offscreen.",
    "Interaktywna aktualizacja istniejącej instalacji i odzyskanie całej floty stanowią bramy następnego wydania.",
    "Kanał natywny ma już inną wersję 0.2.30. Kotlin ma odrębne ID aplikacji od obecnego kanału mobilnego."
  ]
}
```
