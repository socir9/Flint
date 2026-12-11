# Wirtualizacja historii desktopowego Flinta

Baza b2a6280bb72932b2ac2061731561c8e0e7e27da4. Kod obu nowych wydań 6baea6bd0b1c43cbd6dc21695bdee94887fecfcd. Zmiana abf62d1 dotyczy wyłącznie asercji testu. Worktree I:\OrbitChat-worktrees\desktop-audit-20261210, gałąź work/desktop-audit-20261210. [Audyt bazowy](desktop-audit-2026-12-10.md) i [dopisywanie](desktop-tail-append-2026-12-10.md).

## Macierz diagnozy i zmian

| Obszar | Dowód i przyczyna | Zmiana i kryterium |
| --- | --- | --- |
| DT-06 Layout | Poprzedni VerticalLayout tworzył pełny repeater. Mierzone 100, 1 000 i 10 000 wierszy dawały tyleż aktywnych delegatów. | Windows/Linux renderują okno plus overscan. Indeks sum prefiksowych używa zmierzonych wysokości i szacuje jeszcze niewidoczne. Testy obejmują daleki skok, kotwicę ID po prepend i zachowanie dopisywania. |
| DT-06 Akcje | Slint opcjonalnie zachowuje instancje przy przesunięciu zakresu. Asynchroniczne zastąpienie modelu mogło chwilowo pozostawić stary slot. | Akcja sprawdza rozmowę, model i bieżące ID pod tym indeksem. Test wysyła wciśnięcie, zastępuje źródło, zwalnia i klika nowy wiersz. |
| DT-06 Media | Przewijanie skanowało pełną historię pod kątem podglądów. Wirtualizacja usuwa delegat przed naturalnym powiadomieniem o jego pozycji. | Planowanie działa na oknie. Wygaszenie informowane jawnie, podgląd usuwany po ID także po prepend. Wymiary już zmierzone i proporcje obrazu zachowywane w obrębie załadowanej historii. |
| DT-06 Dane | DemoBackend odziedziczył wyszukanie załącznika przez klon całej rozmowy dla każdego wiersza, co dawało koszt kwadratowy przy budowie opisu. | Klient pobiera dodatkowe załączniki osobną operacją. DemoBackend ma wyłącznie załącznik główny i zwraca pustą listę dodatkowych. Produkcyjny ChatAdapter korzysta z istniejących indeksów. |

W audycie archiwum sprawdzono 1df3b24, 05eadb9, 27c5c81, 43bc279, 268647b i 793f39f. Stare Android ListView wykazało stałą liczbę delegatów, ale próba 140365d odtwarzała ucięte hit-testy w wysokim wierszu. Pinned Slint 1.18.1 szacuje daleki skok na podstawie średniej wysokości zakresu. Desktop utrzymuje ThemedScroll i własny indeks wysokości, a przejście Visible/Prefetch/Off wynika z zakresu, dzięki czemu wolny dekoder nie zależy od wygaśnięcia timera. [Repeater źródłowy Slint](https://github.com/slint-ui/slint/blob/v1.18.1/internal/core/model/repeater.rs#L324-L335)

## Pomiary

Trzy świeże procesy na rozmiar i wariant w kompletnej parze. Identyczny fixture 1000 × 740, z 1–7 liniami tekstu, różnymi grupowaniami i nagłówkami dat, renderuje przez Slint MinimalSoftwareWindow z programowym rendererem RGB565. Mierzone jest zdarzenie i sześć narysowanych klatek z tą samą symulacją zegara. Edycja zmienia wysokość wiersza. CPU i szczyt pamięci odnoszą się do całego procesu. W kolumnach ramki używam P95 czasu rysowania, w czasach operacji mediany. Wiele niezależnych zadań działało na hoście, więc porównanie ścienne ma rozrzut. Surowe ramki i pomiary procesu są pod katalogiem measurements. Te pomiary różnią się od poprzedniego testu DemoBackend 47 s, który obejmował także koszt budowy opisu modelu.


### Linux — debug

| Wiersze | Próby B/V | Otwarcie ms | Dopisanie ms | Przewinięcie ms | Skok ms | Edycja ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3/3 | 1 120.1 → 505.1 | 303.1 → 533.2 | 328.4 → 968.9 | 307.0 → 569.5 | 256.5 → 533.0 |
| 1000 | 3/3 | 8 453.3 → 420.7 | 683.5 → 456.8 | 796.2 → 905.7 | 668.7 → 656.9 | 446.6 → 551.6 |
| 10000 | 3/3 | 58 292.9 → 306.7 | 2 664.2 → 342.1 | 2 868.5 → 540.7 | 2 544.2 → 344.2 | 1 472.5 → 332.6 |

| Wiersze | Maks. aktywne | P95 rysowania ms | CPU ms | Szczyt RSS/WS MiB |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 101 → 17 | 61.6 → 185.8 | 2 430.2 → 3 139.1 | 68.6 → 64.1 |
| 1000 | 1001 → 17 | 148.9 → 197.6 | 11 135.3 → 3 093.1 | 114.9 → 65.0 |
| 10000 | 10001 → 17 | 245.0 → 118.0 | 67 935.4 → 1 947.9 | 579.8 → 62.8 |

### Linux — optimized

| Wiersze | Próby B/V | Otwarcie ms | Dopisanie ms | Przewinięcie ms | Skok ms | Edycja ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3/3 | 29.3 → 13.0 | 8.1 → 11.4 | 9.0 → 18.1 | 8.9 → 12.1 | 7.4 → 11.6 |
| 1000 | 3/3 | 217.9 → 14.5 | 26.1 → 11.5 | 22.1 → 18.0 | 21.6 → 13.0 | 15.0 → 12.3 |
| 10000 | 3/3 | 2 465.5 → 15.3 | 296.9 → 13.3 | 278.9 → 20.0 | 295.0 → 13.6 | 168.5 → 12.1 |

| Wiersze | Maks. aktywne | P95 rysowania ms | CPU ms | Szczyt RSS/WS MiB |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 101 → 17 | 1.8 → 4.0 | 83.1 → 85.3 | 47.2 → 41.4 |
| 1000 | 1001 → 17 | 3.7 → 5.4 | 326.2 → 86.8 | 93.6 → 42.4 |
| 10000 | 10001 → 17 | 30.3 → 4.6 | 3 602.3 → 101.5 | 566.0 → 47.4 |

### Windows — debug

| Wiersze | Próby B/V | Otwarcie ms | Dopisanie ms | Przewinięcie ms | Skok ms | Edycja ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3/3 | 1 127.8 → 460.5 | 316.0 → 482.0 | 347.9 → 823.7 | 337.6 → 542.5 | 288.2 → 511.6 |
| 1000 | 3/3 | 8 922.3 → 471.2 | 799.3 → 497.2 | 886.7 → 918.9 | 873.2 → 545.7 | 495.6 → 528.8 |
| 10000 | 3/3 | 77 316.2 → 509.0 | 4 368.1 → 531.1 | 4 306.8 → 887.2 | 4 243.8 → 554.1 | 2 614.5 → 545.5 |

| Wiersze | Maks. aktywne | P95 rysowania ms | CPU ms | Szczyt RSS/WS MiB |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 101 → 17 | 70.4 → 160.1 | 1 765.6 → 2 171.9 | 34.7 → 30.0 |
| 1000 | 1001 → 17 | 129.6 → 187.9 | 8 328.1 → 2 296.9 | 83.0 → 30.5 |
| 10000 | 10001 → 17 | 432.8 → 182.3 | 68 718.8 → 2 546.9 | 562.2 → 36.9 |

### Windows — optimized

| Wiersze | Próby B/V | Otwarcie ms | Dopisanie ms | Przewinięcie ms | Skok ms | Edycja ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3/3 | 29.9 → 18.8 | 9.0 → 13.1 | 11.2 → 20.2 | 10.8 → 15.2 | 8.6 → 13.7 |
| 1000 | 3/3 | 278.1 → 15.2 | 49.4 → 18.1 | 28.2 → 31.6 | 29.6 → 15.8 | 21.8 → 15.6 |
| 10000 | 3/3 | 2 362.8 → 18.5 | 481.8 → 18.2 | 456.7 → 25.2 | 451.5 → 13.7 | 248.1 → 12.5 |

| Wiersze | Maks. aktywne | P95 rysowania ms | CPU ms | Szczyt RSS/WS MiB |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 101 → 17 | 2.4 → 4.9 | 109.4 → 125.0 | 26.3 → 21.5 |
| 1000 | 1001 → 17 | 6.0 → 6.0 | 468.8 → 125.0 | 74.6 → 22.0 |
| 10000 | 10001 → 17 | 37.5 → 5.8 | 4 078.1 → 140.6 | 554.1 → 28.6 |


## Walidacja

- Zestawy cargo po poprawieniu testu przeszły na Windows (139 testów) i Linuksie (142 testy), po jednym pomiarze opt-in pozostawionym poza zwykłym zestawem. Kontrolowany Windows AuthAdapter potwierdził czat i izolację kont. Przytrzymana akcja nie może skierować pobrania do podmienionej wiadomości. Współrzędne menu i zainteresowania używają rzeczywistej pozycji viewportu, także głęboko w historii.
- Pierwsze Windows i Linux FAIL testu zmiany rozmowy dotyczyły surowego pola jeszcze przed odroczonym przeliczeniem. Test zachowuje natychmiastową asercję odmowy akcji i sprawdza pustą projekcję po rozliczeniu nowej pustej rozmowy. Błędy i potwierdzenie zachowano osobno.
- Windows release jest niepodpisany. Trzy natywne próby okna przeszły resize, minimalizację, przywrócenie i poprawne zamknięcie. Mediana gotowości to 307 ms, zakres 223–900 ms. Natywny Linux Qt xcb w odrębnym Xvfb pokazał okno po 164 ms i dał dwie klatki z własnego okna 853 × 600. Wydania zweryfikowano osobno od sondy wydajności.
- SHA-256 Windows ZIP 6a85cc4476c350f1603641900f50d0ca81d1fcbccb0d1af42fbc8e4902ca0684.
- SHA-256 Linux ELF b648922dd9d849d1bbe27db4d57e87b3dc1105f923d405f9b9924ce72a879bf2.
- SHA-256 i długości obu pakietów Arch zapisano w linux-packages i artifact.json przy wydaniu Linux. Oba zawierają pipewire-audio.
- Odczyt Androida przy weryfikacji a0bf2ef8778d1e885b2ee8314d91c6cbb17bdd8a. Wspólny kod miniaturek korzysta z adaptera opcjonalnego, a uruchomienie wirtualizatora jest warunkowane desktopem. Nie kompilowano aplikacji Android na urządzenie.

Dwa odczyty niezależnego review zakwestionowały stary cel akcji, współrzędne menu, zwalnianie modelu po wylogowaniu i retencję proporcji. Poprawki są w przypiętym commicie produktu. Regresja stanu po zmianie rozmowy znajduje się w osobnym commicie testowym. Pomiar nie wnioskuje o klatkach sprzętowego pulpitu, a próby wielkości 1 000/10 000 są syntetyczne. Odnotowano także narzut przewijania i edycji dla krótkich list w debug oraz potwierdzono limit 17 wierszy w dodatkowej próbie Windows absolutnie końcowej wersji testu.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"chat-history-scale\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows, debug, Slint software, pierwszy przebieg",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-virtual-test.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows, debug, pierwsza dodatkowa asercja zmiany modelu",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-verified-debug.json",
      "reason": "Asercja odczytała model projekcji przed odroczonym przeliczeniem."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-hover\", \"--test\", \"chat-history-scroll\", \"--test\", \"thumbnail_viewport\"]",
      "environment": "Arch w Docker Desktop na WSL2, pierwsza dodatkowa asercja zmiany modelu",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-virtual-debug.json",
      "reason": "Asercja odczytała model projekcji przed odroczonym przeliczeniem."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\deps\\\\chat_hover-85dac4921de6a854.exe\",\"replacing_a_virtual_row_cannot_retarget_a_held_download\",\"--exact\",\"--nocapture\"]",
      "environment": "Windows, syntetyczny rzeczywisty press/release",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-held-attachment.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows, debug, Rust 1.98.0, Slint 1.18.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-verified-debug-recheck.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--test\", \"chat-hover\", \"--test\", \"chat-history-scroll\", \"--test\", \"thumbnail_viewport\"]",
      "environment": "Arch Linux x64 w Docker Desktop na WSL2, Slint offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-virtual-debug-recheck.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\examples\\\\backend-preview.exe\"]",
      "environment": "Windows, Slint offscreen, AuthAdapter i osobny backend loopback",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-virtual-backend-preview.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"chat-history-scale\", \"--\", \"--cfg\", \"flint_history_baseline\"]",
      "environment": "Windows, baseline b2a6280, debug",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-baseline-debug.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"chat-history-scale\", \"--\", \"--cfg\", \"flint_history_baseline\"]",
      "environment": "Windows, baseline b2a6280, optymalizowany fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-baseline-optimized-timing-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"chat-history-scale\"]",
      "environment": "Windows, wirtualizacja, optymalizowany fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\windows-virtual-optimized-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"chat-history-scale\", \"--\", \"--cfg\", \"flint_history_baseline\"]",
      "environment": "Arch w Docker Desktop na WSL2, baseline b2a6280, debug",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-baseline-debug-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--\", \"--cfg\", \"flint_history_baseline\"]",
      "environment": "Arch w Docker Desktop na WSL2, pierwszy optymalizowany fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-baseline-optimized-build.json",
      "reason": "Cannot allocate memory (os error 12) podczas równoległych kompilacji."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Windows MSVC, release z 6baea6b",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-windows-r1\\evidence\\windows-release-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-virtualization-artifacts\\\\release-tools\\\\windows-native-loopback.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-native-probe.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-virtualization-artifacts\\\\release-6baea6bd0b1c-windows-r1\\\\isolated-smoke\\\\Flint.exe\",\"I:\\\\OrbitChat-worktrees\\\\desktop-virtualization-artifacts\\\\release-6baea6bd0b1c-windows-r1\\\\native-runs\"]",
      "environment": "Windows Winit, własne testowe okno i loopback",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-windows-r1\\evidence\\windows-release-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\verify-windows-runtime.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-virtualization-artifacts\\\\release-6baea6bd0b1c-windows-r1\\\\Flint-Desktop-Audit-Windows-x86_64-UNSIGNED.zip\"]",
      "environment": "Windows, readback i sprawdzenie hashy ZIP",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-windows-r1\\evidence\\windows-check-runtime-zip.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Arch x64, Qt 6.12.1, release z 6baea6b",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-linux-r1\\evidence\\linux-release-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"-B\", \"/audit/linux-x11-probe.py\", \"/out/linux-release/screenshare\", \"/out/native-x11\"]",
      "environment": "Arch w Docker Desktop na WSL2, odrębny Xvfb i Qt xcb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-linux-r1\\evidence\\linux-release-native-x11.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"runuser\", \"-u\", \"flintaudit\", \"--\", \"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/tmp/flint-followup-runtime\", \"--output\", \"/tmp/flint-followup-packages\", \"--with-updater-bridge\"]",
      "environment": "Arch x64, makepkg i odczyt .PKGINFO",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\release-6baea6bd0b1c-linux-r1\\evidence\\linux-local-arch-packages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"chat-history-scale\", \"--\", \"--cfg\", \"flint_history_baseline\"]",
      "environment": "Arch pod WSL2, izolowane ponowienie bez celu binarnego",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-baseline-optimized-isolated.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"chat-history-scale\"]",
      "environment": "Arch pod WSL2, izolowane ponowienie bez celu binarnego",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-virtual-optimized-isolated.json",
      "reason": "Po zmianie źródła cache nadal zawierał interfejs Slint z bazy. Kolejna próba wymusza regenerację."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"chat-history-scale\"]",
      "environment": "Arch pod WSL2, izolowane ponowienie bez celu binarnego",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-virtualization-artifacts\\evidence\\linux-virtual-optimized-regenerated.json"
    }
  ],
  "limitations": [
    "Pomiary są z fixture Slint software offscreen. Czasy klatek nie są FPS z fizycznego wyświetlacza.",
    "CPU i RSS/working set dotyczą całego procesu fixture, w tym inicjalizacji fontów.",
    "Produkcja zachowuje limit stron historii backendu. Zestawy 1 000 i 10 000 testują zdolność renderera.",
    "Windows i Linux release powstały lokalnie. Podpisywanie, publikacja, merge, hosted CI i fizyczne urządzenie Android mają status NOT RUN."
  ]
}
```
