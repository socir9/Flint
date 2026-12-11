# Audyt desktopowego Flinta 2026-12-10

Baza po `git fetch origin` to `140eb934a05a80898311593ffa0c921e14f23261`. Commit kodu użyty do obu buildów release to `dc9682e01703d1e6e66c02b2c699959071f4681c`. Późniejszy commit `93614e1` zmienia wyłącznie przykład testowy. Gałąź `work/desktop-audit-20261210` ma oddzielny worktree `I:\OrbitChat-worktrees\desktop-audit-20261210`.

## Ustalenia i naprawy

| ID | Priorytet | Objaw i przyczyna | Kryterium i wynik |
| --- | --- | --- | --- |
| DT-01 | P0 | Zestaw Rust zatrzymywał się na E0063. Istniejąca próbka w `media.rs` pomijała nowe opcjonalne pole `sent_at`. | VERIFIED. Próbka kompiluje się i dokładny test dekodowania, otwarcia oraz kliknięcia obrazu i wideo wykonał jedną próbę z wynikiem PASS. Commit `a345035`. |
| DT-02 | P1 | Karta widoczna na dole historii miała priorytet karty 0 i wiersza 2. Wiersz porównywał lokalne Y z przesunięciem całej listy. Oba priorytety warunkują dekodowanie i pobranie miniatury. | VERIFIED. Regresja zgłosiła 2 zamiast 0 na bazie. Po poprawce testy obejmują górę, dół, separator daty, zachowanie kotwicy i prośbę o kolejną stronę. Commit `ac8572b`. |
| DT-03 | P1 | Zdarzenie wypisania starej ścieżki A anulowało aktualny odbiór B. Odbiornik przechowywał token bez identyfikatora ścieżki. | VERIFIED na Windows i izolowanym LiveKit. RED po wypisaniu A zatrzymał B. GREEN zidentyfikował osiem nowych klatek B oraz pusty bufor i opuszczoną flagę po wypisaniu B. Commit `ee92f20`. |
| DT-04 | P1 | Dwa warianty PKGBUILD pomijały `pipewire-audio`, które dostarcza `pw-cat`, wymagany przez linuksowy tryb rozmowy. | VERIFIED. Test generowania pakietów wykonano przed i po zmianie. W kontenerze Arch po instalacji `pacman -Qo /usr/bin/pw-cat` wskazał `pipewire-audio 1:1.6.12-1`, a `pw-cat --version` zwrócił 0. Commit `4fac659`. [Lista plików Arch Linux](https://archlinux.org/packages/extra/x86_64/pipewire-audio/files/) |
| DT-05 | P0 środowisko | MSVC zgłaszał C1083 dla istniejącego nagłówka Abseil przy ścieżce 264 znaków. Przeniesienie targetu zachowało wskazanie starej ścieżki w metadanych Cargo. | VERIFIED lokalne obejście. `LK_CUSTOM_WEBRTC=I:\fdt-rtc1210` wskazuje krótką kopię przypiętego SDK `webrtc-89d790b`. SHA-256 `webrtc.lib` zgadza się z pobraną kopią. Zależności i ustawienie statycznego CRT pochodzą z bazy. |
| DT-06 | P1 wydajność | Offscreen Windows tworzy wszystkie wiersze historii. Ponowna publikacja zachowuje model, gdy kolejność ID się zgadza, a zmiana listy ID wymienia model. | OPEN. Kryterium dalszej weryfikacji to ograniczony zbiór delegatów i zachowanie kotwicy, jump-to, fokusowania oraz kliknięcia także przy wymianie modelu. Patrz pomiary. |
| DT-07 | Narzędzie | Pierwsza sonda Windows wybrała techniczne okno Winit w procesie Flinta. Timeout zamykania i pomiar gotowości z tej próby pochodzą z błędnego wyboru HWND. | VERIFIED po poprawieniu sondy. Filtr używa PID oraz dokładnego tytułu `Flint`. Trzy procesy bazowe i trzy końcowe debug zakończyły się kodem 0 po zmianie rozmiaru, minimalizacji i przywróceniu. Zachowano pierwotne próby w dowodach. |
| DT-08 | P1 | Backend odrzucał załącznik z błędną sumą lub rozmiarem i wysyłał `AttachmentFailed`. Czat ignorował zdarzenie, zostawiając oczekującą intencję. | VERIFIED. Poprzedni kod odtworzył timeout także przed zmianami viewportu i RTC. Po poprawce jawny błąd jest widoczny w aktywnej rozmowie, ciche preloady zostają ciche, a pełny test przechodzi integralność, retry, anulowanie, zmianę rozmowy i sesji. Commit `dc9682e`. |
| DT-09 | P0 harness | Headless backend-preview wywoływał akcję przed zakończeniem przywracania sesji, kiedy prawdziwy przycisk jest blokowany. | VERIFIED. Przed zmianą timeout bez żądania logowania z UI. Po oczekiwaniu na gotowość przeszły AuthAdapter, operacje czatu, ponowne logowanie i izolacja konta. Commit `93614e1`. |

## Architektura i historia

- Windows używa Winit z FemtoVG lub rendererem programowym. Główny klient Linux wybiera Qt i przekazuje natywny drop pliku z Qt do adaptera czatu. Testy `MinimalSoftwareWindow` rysują do pamięci. Mapa ścieżek obejmuje `screenshare/ui/app.slint`, `ui/chat.slint`, `src/chat.rs` i `src/backend.rs`.
- Slint przetwarza interakcje i modele na wątku UI. Hub przekazuje I/O do Tokio, ogranicza równoległość według typu żądania i odtwarza stan z WebSocket oraz kanonicznych odpowiedzi. Stan lokalny jest w profilu, a wpis Windows Credential Manager jest identyfikowany przez endpoint. Test w locie używa `MemoryVault` i własnych kont.
- Odbiór RTC używa LiveKit i kolejki dekodera na jedną klatkę. Worker konwertuje wideo i zapisuje najnowszy bufor. Slint pobiera go z timera. Zapis klatki i statystyk sprawdza anulowanie pod właściwym mutexem. Lokalne wideo używa asynchronicznego FFmpeg, a deskryptor klatki dzieli bufor pikseli z UI. Koszt konwersji przy ukrytym podglądzie, obrót i długotrwały wzrost zasobów pozostają do pomiaru.
- Baza zawiera `ed8c4e7` i `5fe4930`, w tym wcześniejsze usprawnienia i narzędzia desktopowego czatu. Poprawkę pojedynczego odczytu cache awatarów z archiwalnego `6afda5a` zastępuje obecny kod publikacji kontaktów. W archiwum `baefca3ffa8fca35ad7304f6c08fe30974b287a2` zmiany `1df3b24` i `27c5c81` wirtualizują UI Android Slint. Bieżący klient Kotlin używa innego UI. Wspólne eksperymenty `c87baa5` i `02ba60e` mają ograniczony zasięg na desktopie przez warunek porównania kolejności ID. Zachowany test kliknięcia `cd80a6b`, mechanizmy zainteresowania miniaturami `3a5d5af` i `43bc279` oraz `793f39f` pokazują, które przypadki wymagają ponowienia przy ewentualnej migracji desktopowej. `baefca3` zmienia tworzenie menu tylko po ścieżce przycisku i wymagałby też obsłużenia prawego kliknięcia. Sprawdzono selektywnie historię z obu stron.
- Bundle przeszedł `git bundle verify`, SHA-256 `56ece303f51529cfa2abae8d951fe7c7d542b1951fc775345c5260da6f384162`. Stash `ac98415d31f7ea4e16e901b46343188b4877bbae`, opis `On integration: pre-sync local deletions (docs/scripts) 2026-12-08`, zawiera 394 usunięcia. Poprzedni release odczytano poprzez zachowany commit. Nie używano gałęzi wydania do budowy wyników.

## Pomiary 100, 1000 i 10 000 wiadomości

Windows 11 x64, Ryzen 7 5800X3D, Rust 1.98.0. Wariant debug, Slint software offscreen 1000 × 740, trzy próby na zestaw i wariant. Ten sam kod sondy, dane, backend i przejście dół–góra. Ładowano rzędy zwykłe, dwuwierszowe i z etykietą daty. Próby wykonywano przy zmiennym obciążeniu hosta, w tym kompilacji i zadaniach Androida. Czasy rysowania obejmują narzut sondy.

| Wiadomości | Pierwszy render przed, mediana i zakres | Pierwszy render po, mediana i zakres | Widoczne wiersze dół / góra przed → po |
| --- | --- | --- | --- |
| 100 | 182 ms, 163–192 | 188 ms, 173–211 | 0 / 100 → 6 / 6 |
| 1000 | 1474 ms, 1468–1494 | 1427 ms, 1349–1519 | 0 / 1000 → 6 / 6 |
| 10 000 | 15451 ms, 15066–16421 | 13236 ms, 13004–13260 | 0 / 10 000 → 6 / 6 |

Po poprawce dochodzą po 3 wiersze w pasie wstępnego ładowania. Przy 10 000 wierszy mediana wszystkich callbacków sondy zmieniła się z 30 000 na 10 195. Liczba unikalnych delegatów pozostała 10 000. Po przewinięciu na górę mediana pierwszego renderu wzrosła z 436 do 737 ms, a po ustabilizowaniu obrazu na dole spadła z 235 do 161 ms. Wyniki opisują korektę geometrii oraz mieszane czasy lokalnej sondy. Render w aplikacji okienkowej i FPS nie zostały wyznaczone przez ten pomiar.

Natywny Windows debug, Winit software, 96 DPI, trzy uruchomienia skończonych procesów na wariant. Mediana czasu do widocznego okna odpowiadającego na komunikat Win32 wyniosła 442 ms na bazie (387–471 ms) i 687 ms po zmianach (557–1852 ms). Wariant końcowy wykonywano podczas końcowych buildów. Próbki CPU w spoczynku trwały 3 s. Próbki końcowe to 188–203 ms CPU procesu, ok. 62–64 MiB working set i 20 MiB private bytes. Te krótkie pomiary nie rozstrzygają długoterminowego wzrostu pamięci.

## Walidacja

- Windows kontrolowany backend. Pełny zestaw Cargo po poprawkach zakończył 413 testów PASS i 16 ignorowanych w przebiegu domyślnym. Kryterium aktualizacji UI sprawdzono również w osobnym offscreenowym przykładzie używającym rzeczywistego AuthAdaptera i trzech kont. Dwa konta, rejestracja i login, przywracanie sesji, deduplikacja nonce, wysłanie/edycja/usunięcie, realtime, prywatny i pusty plik z readback SHA-256 oraz cykl rozmowy. Test zatrzymał wyłącznie własne API i potwierdził odtworzenie historii i reconnect po jego ponownym starcie.
- Windows transport. Dwa peery odebrały po co najmniej 10 niezerowych klatek PCM przed i po ponownym dołączeniu. Osobny test wykazał odbiór H.264 1920 × 1080 z OpenH264 i 117 klatek w czwartym odczycie. Test RTC po poprawce użył dwóch odróżnialnych syntetycznych strumieni. Fizyczne urządzenia i odsłuch pozostają poza tym dowodem.
- Windows pakowanie. Kontroler aktualizacji w trybie headless przeszedł przypadki błędnego podpisu fixture, gotowości, pobrania oraz wstrzymania restartu na czas aktywnej rozmowy lub transferu. Dev uruchomił `--verify-ui` i `--verify-media`. 9 testów polityki pakowania i 13 testów polityki instalatora przeszło, w tym składnia prawdziwego Inno Setup bez tworzenia instalatora.
- Windows release 0.2.29. Zbudowany z `dc9682e`, odczytano 1316 elementów ZIP i porównano długości oraz skróty z inwentarzem. `Flint.exe` przeszedł dwa testy headless i trzy natywne uruchomienia z zamknięciem. Mediana czasu do gotowości 261 ms (179–768 ms), Winit software, 96 DPI. SHA-256 ZIP `9202526b8da67e75424e525a6c19b225bf2725b2712178511c77f847381d173b`. SHA-256 EXE `6f3767129061e990015f154680e92fa34f54233333e0e82e0269db02a9716618`. Authenticode `NotSigned`.
- Linux Arch pod Docker Desktop/WSL2, Rust 1.100.1, Qt 6.12.1. Wybrany zestaw Rust dał 122 PASS, osobno przeszły drop Qt offscreen, test dwóch ścieżek LiveKit oraz test rzeczywistego fallbacku HEVC → H.264, kodowania/dekodowania AV1 i zakończenia FFmpeg. Baza na montowaniu p9 zablokowała się na archiwum SDK, więc użyto natywnego wolumenu. Pierwsze testy na czystym obrazie miały `fontique NoMatch`. Po dodaniu fontu systemowego odzyskano baseline, w którym geometria 500 wierszy zgłosiła błąd i przeszła po zmianie. Release `dc9682e` przeszedł `--verify-ui`, `--verify-media` i uruchomienie/zamknięcie Qt w Xvfb z odczytem dwóch niejednolitych klatek z własnego okna 853 × 600. SHA-256 ELF `29731054dafd932a067271d9937340d27017cf14b1d1dd0f3c3fc3b0760c86bb`. W pakowaniu uzupełniono cache metadanych Cargo i przekazano właścicielowi makepkg katalog stagingu we własnym kontenerze. Pakiety lokalne flint-chat-0.2.29-21-x86_64.pkg.tar.zst (`917a4b85a65f806af23379ca99e8bb950bf142814ae48e737b3d31db96980bbb`), orbitchat-rust-0.2.29-21-x86_64.pkg.tar.zst (`6ead715fd794800672f72dfa94302f35cc24ffc77e6db3a34464e9b6e460beae`). Odczytano depend = pipewire-audio w obu .PKGINFO.

## Przeglądy

- Techniczny. Sprawdzono układy współrzędnych, tożsamość ścieżki, kolejność anulowania i blokady buforów. LiveKit zastępujący ścieżkę pod tym samym SID najpierw emituje wypisanie, więc zmiana dopasowuje tożsamość bez globalnego odrzucania kolejnych subskrypcji. Pakiet lokalny dziedziczy wersję; wydanie produkcyjne wymaga nowej rewizji lub wersji.
- Zgodność z wymaganiami. Cztery poprawki odpowiadają potwierdzonym objawom. `connect_synthetic` waliduje pętlę zwrotną i `SCREENSHARE_TEST_DISPOSABLE=1` przed połączeniem nadawcy. Poprawiona sonda Windows zastępuje błędne próby selekcji HWND. Pomiar wierszy dokumentuje zakres uzyskanego efektu.
- Android. Końcowy pin 3b027aaf15da8f3f977b2684760c7a9f23f82933. Baza wspólna to 140eb934a05a80898311593ffa0c921e14f23261. Porównanie ścieżek obu diffów zwróciło pustą część wspólną. Wspólny screenshare/src/chat.rs jest konsumowany przez starszy Rust/Slint Android. Test SAF na Windows ładuje wspólny kontroler z lokalnym testowym adapterem, a aktywny klient Kotlin/Compose ma osobny kod. Fizyczny Android ma status NOT RUN. Usunięto wyłącznie własne kontenery i wolumeny testowe oraz konfiguracje kluczy fixture. Pięć wcześniej działających usług orbitchat-dev pozostało zdrowych w ponownym odczycie.

## Ograniczenia i odtworzenie

- Windows i Linux używają lokalnego kodu. Hosted CI, podpisywanie i publikacja produkcyjna mają status NOT RUN. Weryfikacja rzeczywistej aktualizacji podpisanego zainstalowanego klienta i rollbacku wymaga oddzielnej kontrolowanej instalacji i zachowanej tożsamości wydania.
- Nie wykonano długiej sesji z mierzeniem GPU i pełnego A/V w dwóch oknach Flinta. Pokrycie obejmuje kontrolowane usługi i syntetyczne media na prawdziwym transporcie. Przechwycenie dwóch klatek własnego okna potwierdzono w Xvfb. Pełny udział tego okna w rozmowie Flinta, fizyczna kamera i mikrofon, inna skala DPI, WSLg i docelowy pulpit Wayland mają status NOT RUN. Do powtórzenia syntetycznych scenariuszy użyj `screenshare/tests/BACKEND_LIVE.md` oraz istniejącego `native-video` z własnym SFU. Długi test profilu wymaga utrzymania jednego kontrolowanego endpointu i przypięcia renderera.
- Pełną listę prób, wyniki i polecenia zawierają lokalne receipts w `I:\OrbitChat-worktrees\desktop-audit-20261210-artifacts\evidence`. Dodatkowe skrypty sond i opcjonalny patch pomiarowy są w katalogu nadrzędnym. Próby czerwone i zielone używają tych samych nazw plików EXE, zaś logi kompilacji rejestrują oddzielne przebiegi przed i po zastosowaniu zmian. Pierwszy selektor testu próbki mediów zwrócił 0 testów. Wynik opiera się na osobnym odczycie windows-media-fixture-exact-green z jedną wykonaną próbą.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows 11 x64, MSVC 14.44, Rust 1.98.0, izolowany CARGO_TARGET_DIR",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-workspace-verified.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\examples\\\\backend-preview.exe\"]",
      "environment": "Windows, Slint software offscreen, własne API/PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-backend-ui-headless-recheck.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\deps\\\\backend_live-6f15f4c9d880d197.exe\",\"two_account_backend_contract\",\"--ignored\",\"--exact\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Windows, własne konto i backend na loopback, MemoryVault",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-backend-baseline.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\fixture-restart.py\"]",
      "environment": "Windows, restart wyłącznie własnego kontenera API",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-backend-restart.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\deps\\\\backend_live-6f15f4c9d880d197.exe\",\"two_account_native_pcm\",\"--ignored\",\"--exact\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Windows, własny LiveKit, dwa syntetyczne peery PCM",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-pcm-baseline.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\deps\\\\native_video-026306ab69c4aeac.exe\",\"synthetic_video_is_encoded_and_decoded_with_requested_codec\",\"--ignored\",\"--exact\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Windows, własny LiveKit, syntetyczny H.264 1080p",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-h264-baseline.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\deps\\\\screenshare-e7d726409a0f293d.exe\",\"rtc::remote_video_ownership_tests::unsubscribing_previous_track_keeps_replacement_video\",\"--ignored\",\"--exact\",\"--nocapture\"]",
      "environment": "Windows, własny LiveKit, syntetyczne ścieżki A i B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-rtc-ownership-green.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\examples\\\\updates-preview.exe\"]",
      "environment": "Windows, Slint software offscreen, fixture podpisu i helpera",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-updates-ui-headless.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Windows 11 x64, optymalizowany Rust 1.98.0, kod dc9682e",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-release-after-attachment-fix.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\verify-windows-runtime.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-release\\\\Flint-Desktop-Audit-Windows-x86_64-UNSIGNED.zip\"]",
      "environment": "Windows, odczyt skrótów wszystkich elementów lokalnego ZIP",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-check-runtime-zip.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-native-probe.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-release\\\\isolated-smoke\\\\Flint.exe\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-release\\\\native-runs\"]",
      "environment": "Windows, własne HWND/PID, świeży profil, Winit software, 96 DPI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\windows-release-native.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--test\", \"chat-history-scroll\", \"--test\", \"thumbnail_viewport\", \"--test\", \"native_file_drop\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Desktop/WSL2, Arch x86_64, Rust 1.100.1, Qt 6.12.1, ttf-dejavu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-final-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"native_file_drop\", \"--features\", \"synthetic-media-tests\", \"--\", \"--ignored\"]",
      "environment": "Docker Desktop/WSL2, Arch x86_64, natywny Qt offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-qt-offscreen-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"/devtest/debug/build/screenshare/0ab57b14c399ca79/out/screenshare-0ab57b14c399ca79\", \"rtc::remote_video_ownership_tests::unsubscribing_previous_track_keeps_replacement_video\", \"--ignored\", \"--exact\", \"--nocapture\"]",
      "environment": "Docker Desktop/WSL2, Arch, własny LiveKit i syntetyczne wideo A/B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-rtc-track-ownership.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"/audit/linux-target/debug/build/screenshare/dc8db0a4025e0611/out/native_video-dc8db0a4025e0611\", \"capture_pipeline_fallback_and_restart_release_the_child\", \"--ignored\", \"--exact\", \"--nocapture\"]",
      "environment": "Docker Desktop/WSL2, Arch, syntetyczny FFmpeg, null sink PulseAudio i własny LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-capture-fallback.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Docker Desktop/WSL2, Arch x86_64, wydanie optymalizowane, kod dc9682e",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"/audit/linux-x11-probe.py\", \"/audit/linux-release/screenshare\", \"/audit/linux-release-native-x11\"]",
      "environment": "Docker Desktop/WSL2, Arch x86_64, izolowany Xvfb, Qt xcb, sieć wyłączona",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-release-native-x11.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"runuser\", \"-u\", \"flintaudit\", \"--\", \"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/tmp/flint-audit-stage\", \"--output\", \"/tmp/flint-audit-packages-green\", \"--with-updater-bridge\"]",
      "environment": "Docker Desktop/WSL2, Arch, makepkg bez uprawnień root",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\evidence\\linux-local-arch-packages-recheck.json"
    }
  ],
  "limitations": [
    "Wyniki są lokalne. Hosted CI i podpisanie artefaktów mają status NOT RUN.",
    "Linuksowy runtime to Arch w Docker Desktop/WSL2 i Xvfb. Docelowy pulpit Wayland i WSLg mają status NOT RUN.",
    "Transport sprawdzono własnymi kontrolowanymi sygnałami. Pełny scenariusz A/V dwóch natywnych okien i fizyczne urządzenia mają status NOT RUN.",
    "Instalacja podpisanej aktualizacji i rollback na wcześniej zainstalowanym produkcie mają status NOT RUN."
  ]
}
```
