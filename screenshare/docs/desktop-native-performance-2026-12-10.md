# Flint Desktop — natywna walidacja wydajności

Gałąź `work/desktop-audit-20261210`, worktree `I:/OrbitChat-worktrees/desktop-audit-20261210`. Kod końcowy `c8e4a0de7728e959cd34a35ff2348d86bbe24b95`. Punkt odniesienia zadania `cdad8c27168587f75b34c94f122eaebdbdecaee7`. Porównanie przed/po wykorzystuje bazę `b2a6280bb72932b2ac2061731561c8e0e7e27da4` (kod `c08d815b1bf5f3773566297f7abc6cdc151da30b`) i wirtualizację `6baea6bd0b1c43cbd6dc21695bdee94887fecfcd`. Poprzedni raport zawiera pomiary software/offscreen oraz szczegóły wirtualizacji. [Raport wirtualizacji](desktop-chat-virtualization-2026-12-10.md)

## 1. Natywny renderer i porównywalność prób

- Oba rozpakowane binaria Windows release uruchomiono w zarejestrowanych oknach Flint z izolowanymi profilami i endpointem HTTP 503 na loopback. Załadowały FemtoVG/OpenGL oraz moduły AMD. Sumy EXE z ZIP, katalogu pakowania i kopii uruchomionej są zgodne.
- Benchmark zbudowano w trybie `--release` ze wspólnego źródła `native_history.rs` (SHA-256 `d6be56269a0a13a202859a000b79c2aec7020b6fc8a27dbb5b3142ef6495a598`). Uruchamia wygenerowane produkcyjne `AppWindow` w zwykłym oknie Winit/FemtoVG o rozmiarze 1 100 × 740 px logicznych i używa produkcyjnej projekcji wierszy w wersji po zmianie. Notyfikator renderera odczytał `NativeOpenGL`, OpenGL ES 3.2, `AMD Radeon RX 9060 XT` oraz `ATI Technologies Inc.`. Windows 11 build 26300, 16 logicznych CPU, monitor 144 Hz, sterownik AMD 32.0.32029.2010.
- Dane i koło przewijania są syntetyczne. Próba mierzy natywny UI z wiadomościami tekstowymi o różnych wysokościach, ponad limitem 500 wiadomości normalnie zatrzymywanych przez desktopowy adapter. Pomiar otwarcia zaczyna się przy wstawianiu przygotowanego modelu do UI, a pomiar dopisania kończy się przy pierwszym późniejszym renderowaniu bieżącego widoku historii. Ścieżki pobierania danych, dekodowanie multimediów, realne wejście systemowe i widoczność nowej wiadomości u czytelnika pozostają poza tym pomiarem.
- Po trzy krótkie próby na każdy rozmiar i wariant w naprzemiennej kolejności, z nowym procesem na próbę. Runner czeka na średnie obciążenie CPU hosta poniżej 30% i maksimum poniżej 50% w trzech sekundowych próbkach przed startem. Jednocześnie działało tylko jedno nasze okno i jeden ślad PresentMon na jego PID. Chwilowe obciążenie hosta rosło również w przyjętych próbach. Progi i próbki są zachowane w surowych danych.

## 2. Natywne wyniki Windows

Wartości w tabelach to mediany z trzech prób dla każdej pary. Dla P95 podano medianę wartości P95 z pojedynczych prób. Ramka CPU oznacza czas pomiędzy notyfikacjami renderera przed i po rysowaniu. Czas wejścia zaczyna się przy ostatnim syntetycznym zdarzeniu koła przed renderem. Present to odstęp między zdarzeniami prezentacji wskazanymi przez PresentMon dla PID. Te trzy miary mają różne granice.

| Wiadomości | Przygotowane wiersze¹ | Otwarcie ms | Dopisanie ms | Ramka CPU P95 ms | Wejście do końca renderu P95 ms | Present P95 ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 101 → 17–18 | 49,73 → 34,87 | 8,59 → 7,47 | 0,85 → 1,05 | 2,85 → 5,99 | 8,32 → 8,29 |
| 1 000 | 1 001 → 17 | 223,01 → 38,03 | 17,97 → 6,69 | 2,01 → 1,07 | 12,92 → 6,20 | 12,06 → 8,35 |
| 10 000 | 10 001 → 17–18 | 2 223,27 → 31,10 | 135,07 → 7,49 | 20,14 → 1,04 | 175,46 → 6,62 | 180,06 → 8,96 |

¹ Maksimum w odczytach na granicach faz, z uwzględnieniem dopisanej wiadomości. W bazie model odpowiada wszystkim delegatom, a po zmianie odczytywana jest liczba wierszy projekcji.

| Wiadomości | CPU procesu przez próbę ms | CPU podczas scrollu ms/s² | Szczyt próbek working set MiB | Szczyt próbek pamięci prywatnej MiB | GPU Active P95 ms³ |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 1 125 → 2 266 | 248 → 602 | 139,83 → 128,95 | 248,08 → 216,60 | 4,93 → 5,04 |
| 1 000 | 3 141 → 2 297 | 904 → 686 | 172,68 → 129,68 | 301,58 → 217,55 | 2,21 → 2,22 |
| 10 000 | 5 938 → 2 703 | 987 → 838 | 643,45 → 134,94 | 760,92 → 224,59 | 5,05 → 5,41 |

² Zmiana skumulowanego czasu CPU procesu na sekundę pomiędzy próbkami wewnątrz fazy przewijania. 1 000 ms/s to w przybliżeniu jeden logiczny rdzeń. W 100 wiadomościach przedziały z trzech prób wyniosły 233–287 i 599–722 ms/s. W jednej z prób po zmianie pamięć wzrosła już podczas rozgrzewki do 223,0 MiB working set i 409,6 MiB prywatnej, a w przewijaniu do 250,40 i 424,72 MiB. Wszystkie próby uwzględniono. Faza przewijania miała stały czas. Przy 10 000 wiadomości wolna baza wykonała 16 zdarzeń koła w krótkiej próbie wobec 132–143 po zmianie i odpowiednio 402 wobec 3 471 w długiej. Koszty CPU są więc podane dla fazy lub całego procesu, bez normalizacji względem liczby zdarzeń.

³ PresentMon zwrócił aktywność GPU przypisaną do PID dla prezentacji GDI z kompozycją GPU. Próbki licznika Windows GPU Engine dla procesu wynosiły 0%, mimo potwierdzonego kontekstu AMD i zdarzeń ETW. Wykorzystanie GPU w procentach oraz fizyczna częstotliwość wyświetlania pozostają poza zweryfikowanym zakresem. [Zastrzeżenia PresentMon dla OpenGL i planowania GPU](https://github.com/GameTechDev/PresentMon#analyzing-opengl-and-vulkan-applications)

### Dłuższa sesja

Jedna próba na wariant dla 10 000 wiadomości, 64 s przewijania z okresowym dopisywaniem. Obie zakończyły się kodem 0. P95 wejście do końca renderu 204,37 → 6,53 ms, P95 ramki CPU 22,53 → 0,96 ms. CPU procesu 69,11 → 49,61 s. W bazie pamięć prywatna w początkowym i końcowym oknie próbkowania wyniosła 761,93 i 625,27 MiB, po wirtualizacji 204,43 i 197,97 MiB. Krótki czas obserwacji, dopisywane dane i bufor metryk w procesie ograniczają wniosek do stabilności tego scenariusza.

### Koszt projekcji przy krótkich historiach

W historii 100 wiadomości pierwotna wirtualizacja utrzymała P95 Present na poziomie 8,3 ms, a podczas przewijania zużyła ponad dwukrotnie więcej CPU. `refresh_window` co obrót aktualizacji rekonstruował wiersze projekcji i porównywał ich tożsamość. Porównanie A/B zweryfikowało łączny efekt zachowania zakresu i pomijania publikacji niezmienionych danych. Po zmianie margines wewnętrzny nadal pokrywa strefy zainteresowania załączników i miniatur. Zmiany treści, liczby wierszy i źródłowego modelu nadal odświeżają projekcję.

| Wiadomości | Próby na wariant | CPU scroll ms/s | Ramka CPU P95 ms | Wejście do końca renderu P95 ms | Present P95 ms | Otwarcie ms | Dopisanie ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3 | 790 → 218 | 1,14 → 1,02 | 6,60 → 4,56 | 8,04 → 7,61 | 30,50 → 35,55 | 7,60 → 7,60 |
| 1 000 | 1 | 755 → 170 | 1,12 → 1,20 | 8,10 → 4,36 | 8,38 → 7,95 | 32,91 → 36,09 | 6,87 → 7,83 |
| 10 000 | 1 | 807 → 271 | 1,21 → 1,12 | 7,25 → 4,95 | 7,64 → 7,34 | 41,58 → 43,28 | 7,57 → 8,66 |

Kolejne pary CPU dla 100 wiadomości to 790 → 93, 752 → 363 i 841 → 218 ms/s. Mediana peak pamięci prywatnej 216,46 → 216,68 MiB, GPU Active P95 1,82 → 2,32 ms. Aktywna projekcja w odczytach miała 17–18 wierszy. Otwarcie 100 wiadomości w tym A/B było o ok. 5 ms wolniejsze w medianie, przy pokrywających się rozrzutach prób.

Długa próba z buforem dla 10 000 wiadomości zakończyła się po 64,02 s aktywnego scenariusza z kodami 0 aplikacji i PresentMon. CPU procesu 20,70 s, P95 wejście do końca renderu 4,20 ms, P95 ramki CPU 0,90 ms, pamięć prywatna 208,32 → 197,77 MiB w próbkach początku i końca. A/B mierzy wariant doświadczalny. W kodzie końcowym uwzględniono także odświeżenie po zmianie liczby wierszy i minimum 100 px dla marginesu zainteresowania załącznikami.

## 3. Regresje, artefakty i integracja

| Ustalenie | Priorytet | Kryterium | Status |
| --- | --- | --- | --- |
| DT-06. Natywne okno z pełną historią było wolne podczas otwarcia, dopisywania i przewijania. | P1 | Natywny renderer sprzętowy i ograniczona projekcja z powtarzalną poprawą dla 10 000 wiadomości. | VERIFIED w A/B Windows na `b2a6280` i `6baea6b`. |
| DT-10. Krótka historia odtwarzała projekcję podczas drobnych przesunięć i zużywała więcej CPU. | P1 | Niższy koszt przewijania przy zachowaniu modelu, aktualizacji treści, kotwicy oraz celu akcji. | IMPLEMENTED na `c8e4a0d`. VERIFIED w porównaniu A/B prototypu oraz w regresjach Windows na kodzie końcowym. |

Test dodany w `chat-history-scale` odtworzył usterkę na `cdad8c2` z kodem 101. W krótkim przesunięciu zakres zmienił się z ID 89–100 na 88–100. Na `c8e4a0d` zakończyły się kodem 0 testy zachowania delegatów i ich aktualizacji po zmianie treści, edycji i dopisaniu poza projekcją. Łącznie 140 PASS w zestawie Windows. Obejmuje daleki skok, kotwicę po dociągnięciu historii, paginację, tail append, zmianę rozmowy i modelu, przytrzymany załącznik oraz wygaszenie miniatur. Test pomiarowy uruchamiany osobno pozostał oznaczony jako ignored.

Niezależne przeglądy sprawdziły zgodność pomiarów z surowymi odczytami oraz kod bufora. Uwagi o zachowaniu marginesu zainteresowania załącznikami w kompaktowym oknie i osobnym warunku zmiany liczby wierszy uwzględniono. Po poprawce istniejący test dalekiego skoku i kotwicy przeszedł bez zmian asercji.

Pomiary i kody wyjścia leżą poza Git w `I:/OrbitChat-worktrees/desktop-native-validation-artifacts`. `runs` i `buffered-runs` zawierają liczniki procesu, zdarzenia okna i CSV PresentMon dla każdej próby. Pliki `*-results.json` zawierają pomiary poszczególnych prób i rozrzut, a `summarize-native.py` odtwarza agregację. `untouched-release-gpu` zawiera logi uruchomionych binariów i odczyty modułów.

`instrument-preflight` zachowuje próbę kalibracji, w której PresentMon wymagał zamknięcia przez runner. `windows-native-buffered-duplicate-launch.json` zachowuje kod 1 dodatkowego wywołania, które napotkało istniejący katalog trwającej serii. Zbiory A/B pochodzą z 20 i 11 prób zakończonych kodami 0 aplikacji oraz PresentMon.


### Potwierdzenie na kodzie końcowym

Po zakończeniu obu buildów powtórzono trzy krótkie próby dla 100 wiadomości, po jednej dla 1 000 i 10 000 oraz jedną sesję 64 s. Wszystkie sześć uruchomień benchmarku i PresentMon zakończyło się kodem 0. Tabela podaje mediany dla 100 wiadomości i odczyty z pojedynczych prób dla większych rozmiarów.

| Wiadomości | Wiersze¹ | Otwarcie ms | Dopisanie ms | CPU scroll ms/s | Ramka CPU P95 ms | Wejście do końca renderu P95 ms | Present P95 ms | GPU Active P95 ms | Prywatna / WS MiB |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 18 | 39,94 | 7,95 | 350,52 | 1,13 | 4,32 | 7,74 | 1,98 | 219,66 / 129,00 |
| 1 000 | 16 | 31,85 | 7,55 | 394,12 | 1,05 | 5,20 | 7,50 | 2,52 | 217,20 / 129,57 |
| 10 000 | 17 | 39,14 | 8,51 | 349,01 | 1,09 | 4,80 | 8,18 | 1,84 | 227,79 / 135,07 |

W końcowych trzech próbach dla 100 wiadomości CPU przewijania wyniósł 385, 263, 351 ms/s. Szczyty próbek pamięci prywatnej wyniosły 436,47, 216,25, 219,66 MiB. W pierwszej próbie podwyższona pamięć była widoczna już podczas rozgrzewki. Mediana 351 ms/s na końcowym kodzie pozostaje powyżej 248 ms/s z osobnej serii bazowej. Testy potwierdzają usunięcie większości narzutu pierwotnej wirtualizacji.

W końcowej długiej sesji P95 wejścia do końca renderu wyniósł 4,22 ms, czas CPU procesu 20,00 s, a próbki pamięci prywatnej początku i końca 204,16 i 197,27 MiB. Komplet zachowano w `final-runs`.

### Artefakty i integracja

- Windows release `I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-windows-r1`. SHA-256 ZIP `8c7818d30f1855c65da05ba7f1395c5616a9226c12eb847c3c79823a30e369de`, SHA-256 `Flint.exe` `6c43d92b07772b8040ac1a28d689fee7189b6aee36e496c73e34f5ee7dfb0a3f`. Suma EXE w ZIP, katalogu runtime i kopii uruchomionej jest zgodna. Natywne okno pakietu zakończyło się kodem 0 z FemtoVG/OpenGL i modułami AMD. Authenticode `NotSigned`.
- Osobne trzy próby zmiany rozmiaru, minimalizacji i przywrócenia okna Windows używały `winit-software` i zakończyły się kodami 0. Sprzętowy smoke i pomiary czatu używały FemtoVG/OpenGL.
- Linux release `I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1`. Artefakty x86_64 Arch i dwa pakiety zgodne z manifestem SHA-256. ELF `screenshare` ma SHA-256 `04fd49fa0d6c5df0b578a00490a59a822308b4c8f9ed046ed777ade834bfbf66`. Przeszły UI offscreen, dekodowanie próbki i rzeczywiste Qt/X11 w Xvfb. Próba X11 wyświetliła własne okno i zakończyła się kodem 0. Sprzętowy benchmark Linux na docelowym pulpicie pozostaje NOT RUN.
- Sprawdzenie obu manifestów i uruchomionych binariów zapisano w `release-integrity.log`. Kod release jest przypięty do `c8e4a0de7728e959cd34a35ff2348d86bbe24b95`. Artefakty są lokalne i niepodpisane.
- Odczyt Androida `b7d968aa967b0a5ec4cdd2b6dcc2910be25e8ba6`. Wspólna baza `140eb934a05a80898311593ffa0c921e14f23261`, przecięcie zmienionych ścieżek od bazy `0`. Bufor historii i przekazanie rewizji miniaturek są w desktopowej ścieżce kompilacji. Przy integracji odczytaj aktualny HEAD Androida przed połączeniem gałęzi.

Powtórzenie scenariusza 10 000 wiadomości wymaga osobnego katalogu rezultatów. Z katalogu artefaktów uruchom `python -B run-native.py final-native.exe 10000 long <nowy-katalog>`. Na docelowym Linuksie sprawdzenie sprzętowe wymaga rzeczywistej sesji graficznej z potwierdzonym GPU i odrębnym profilem.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\native-smoke-gl.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\untouched-release-gpu\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-untouched-release-native-gpu.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\run-paired-native.py\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-native-history-batch.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\run-buffered-native.py\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-native-buffered-batch.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\run-final-native.py\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-final-native-history.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\run-final-native.py\",\"--repeat-short\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-final-native-short-repeat.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\final-native-smoke.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\release-c8e4a0de7728-windows-r1\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\release-c8e4a0de7728-windows-r1\\\\native-gpu\"]",
      "environment": "Windows 11 build 26300, własne natywne okno, Winit/FemtoVG OpenGL na AMD RX 9060 XT",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-final-package-gpu.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"chat-history-scale\", \"--features\", \"synthetic-media-tests\", \"nearby_scroll_keeps_rows_and_in_place_changes_reach_the_projection\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Bazowy kod cdad8c2, Slint software/offscreen, kontrolowany test regresji",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-buffered-regression-red.json",
      "reason": "Oczekiwane odtworzenie usterki. Krótkie przewinięcie zmieniło zakres ID."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows debug, Slint software/offscreen, syntetyczne dane i media, 140 PASS",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/windows-buffered-focused.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Windows x86_64 MSVC, offline, zoptymalizowany kod c8e4a0d",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-windows-r1/evidence/windows-release-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\release-tools\\\\windows-native-loopback.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-native-probe.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\release-c8e4a0de7728-windows-r1\\\\isolated-smoke\\\\Flint.exe\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\release-c8e4a0de7728-windows-r1\\\\native-runs\"]",
      "environment": "Windows, natywne okno winit-software, zmiana rozmiaru, minimalizacja i przywrócenie",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-windows-r1/evidence/windows-release-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-native-validation-artifacts\\\\check-final-release.py\",\"c8e4a0de7728e959cd34a35ff2348d86bbe24b95\"]",
      "environment": "SHA-256 Windows ZIP i EXE, Linux ELF i pakiety; przypięte źródło i readback uruchomienia",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/evidence/release-integrity.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Izolowany Arch x86_64, Docker Desktop/WSL2, Qt/Xvfb dla próby X11, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1/evidence/linux-release-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/out/linux-release/screenshare\", \"--verify-ui\"]",
      "environment": "Izolowany Arch x86_64, Docker Desktop/WSL2, Qt/Xvfb dla próby X11, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1/evidence/linux-release-headless-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/out/linux-release/screenshare\", \"--verify-media\"]",
      "environment": "Izolowany Arch x86_64, Docker Desktop/WSL2, Qt/Xvfb dla próby X11, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1/evidence/linux-release-headless-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"-B\", \"/audit/linux-x11-probe.py\", \"/out/linux-release/screenshare\", \"/out/native-x11\"]",
      "environment": "Izolowany Arch x86_64, Docker Desktop/WSL2, Qt/Xvfb dla próby X11, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1/evidence/linux-release-native-x11.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"runuser\", \"-u\", \"flintaudit\", \"--\", \"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/tmp/flint-followup-runtime\", \"--output\", \"/tmp/flint-followup-packages\", \"--with-updater-bridge\"]",
      "environment": "Izolowany Arch x86_64, Docker Desktop/WSL2, Qt/Xvfb dla próby X11, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/desktop-native-validation-artifacts/release-c8e4a0de7728-linux-r1/evidence/linux-local-arch-packages.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Natywny benchmark wydajności z rzeczywistym GPU na pulpicie Linux",
      "environment": "Dostępny kontener Arch z Xvfb",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Sprawdzono okno X11 w Xvfb; brak zweryfikowanego fizycznego pulpitu Linux."
    }
  ],
  "limitations": [
    "Pomiar w prawdziwym natywnym oknie na syntetycznej historii załadowanej do produkcyjnego AppWindow.",
    "Pakiet Windows uruchomiono natywnie z izolowanym endpointem. Historia 10 000 wierszy przekracza limit adaptera.",
    "GPU Active i odstępy Present to odczyty ETW. Brak miarodajnej wartości procentowej GPU i pomiaru wejście–ekran.",
    "Pomiary i buildy lokalne. CI, produkcja i podpisywanie poza zakresem."
  ]
}
```
