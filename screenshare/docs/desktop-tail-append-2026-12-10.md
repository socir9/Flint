# Flint Desktop — dopisywanie historii

Baza origin/integration to 140eb934a05a80898311593ffa0c921e14f23261. Uzupełnienie kontynuuje [audyt bazowy](desktop-audit-2026-12-10.md) z commita 99f70f9773b47ad5a12f0eafd4ec681af1bdcd4b. Kod tej iteracji c08d815b1bf5f3773566297f7abc6cdc151da30b znajduje się na work/desktop-audit-20261210 w I:\OrbitChat-worktrees\desktop-audit-20261210.

| ID | Priorytet | Objaw | Kryterium i wynik |
| --- | --- | --- | --- |
| DT-06 | P1 | Dopisanie wiadomości do tej samej rozmowy wymieniało model historii. Istniejące wiersze traciły tożsamość modelu także wtedy, gdy ich ID zachowały kolejność. | VERIFIED w zakresie dopisywania. Model zachowuje tożsamość dla niezmienionego prefiksu starych ID. Prepend, usunięcie, zmiana kolejności i przełączenie rozmowy nadal zastępują model. Regresja sprawdza aktualizację dawnych danych i zachowanie akcji wciśniętego załącznika z dopisaniem przed zwolnieniem przycisku. |

Slint 1.18.1 tworzy PopupWindow podczas show. Nie przenoszono archiwalnej flagi baefca3. Początkowa instancjacja wszystkich delegatów i koszt obliczania opisu starych wierszy pozostają otwarte. Pełna wirtualizacja wymaga zachowania skoku do wiersza o zmiennej wysokości i kotwicy przewijania.

## Dopisanie pojedynczej wiadomości

Windows, Rust debug, Slint 1.18.1 software offscreen 1000 × 740, DemoBackend, trzy próby na zestaw. Jedno dopisanie przy zachowanej środkowej pozycji pionowej. Wartości w ms, mediana i zakres. Publikacja obejmuje obsługę zdarzenia i budowę modelu, a pomiar całości kończy się po renderze.

| Początkowe wiersze | Zdarzenie i render przed | Zdarzenie i render po | Publikacja przed → po |
| --- | --- | --- | --- |
| 100 | 159.1 (157.1–163.4) | 135.3 (131.5–145.9) | 3.5 (3.4–4.5) → 4.4 (4.2–6.3) |
| 1,000 | 1478.4 (1470.5–1493.6) | 1217.6 (1214.8–1225.7) | 252.0 (251.5–275.9) → 289.0 (286.8–307.3) |
| 10,000 | 53330.7 (45872.3–55971.6) | 46987.5 (46648.2–48256.9) | 39677.0 (33523.4–39880.6) → 36795.5 (36791.1–38523.4) |

Stara instancja modelu zachowała się w 0 z 9 prób bazowych i 9 z 9 po zmianie. Oba warianty zachowały w pomiarze pozycję przewijania. Host był współdzielony z zadaniami Androida i czasy nie są pomiarem izolowanego obciążenia. Sonda nadal odbierała zgłoszenia interesowania wierszami z całej listy. Koszt wyszukiwania załączników w DemoBackend obejmuje pełny odczyt rozmowy na wiersz. Produkcyjny ChatAdapter pobiera je przez mapy po ID. Te czasy opisują obciążony renderer testowy, a czas gotowości produkcyjnej historii pozostaje do profilowania.

## Windows natywny i Linux

Na wcześniejszym release dc9682e skrót EXE 6f3767129061e990015f154680e92fa34f54233333e0e82e0269db02a9716618 był weryfikowany przed drugim pomiarem. Po trzy uruchomienia przy skali Slint 100% i 150% dały obszary odpowiednio 1100×740 i 1650×1110 przy DPI OS 96. Po 60 s bezczynności CPU procesu zużyło około 344 ms. Private bytes zmieniły się z 21 098 496 na 20 905 984, a liczba uchwytów z 326 na 319. Osiem cykli zmiany rozmiaru, minimalizacji i przywrócenia oraz wyjście kodem 0 potwierdzono w tej samej instancji. To pomiar wylogowanego okna i krótkiej sesji bez aktywnych mediów.

Na końcowym kodzie zakres regresji Windows objął 129 testów. Headlessowe uruchomienie AuthAdaptera z rzeczywistym, odrębnym backendem przeszło. Pod Linuksem 128 testów przeszło w zakresie funkcjonalnym. Próba miniatur zgłosiła różnicę wysokości po eksmisji 11028→10884 przy własnej konfiguracji fontów. Identyczny test binarny przeszedł osobno po przywróceniu DejaVu z bazowego audytu. Pierwszy wynik pozostaje w dowodach. To rozróżnia weryfikację aktualnego kodu od różnic środowiska próby. Oba optymalizowane buildy zweryfikowano natywnie. Windows używał Winit software, a Linux Qt xcb w izolowanym Xvfb. Dowody z wcześniejszych prób RTC i backendu są w audycie bazowym.

- Windows ZIP bez podpisu I:\OrbitChat-worktrees\desktop-audit-20261210-artifacts\native-followup-20261210\release-c08d815b1bf5-windows-r1\Flint-Desktop-Audit-Windows-x86_64-UNSIGNED.zip. SHA-256 fb99440a7ad257d2bbefb84fa4ccad46ec25fab269e44f0903bcda3156be5760.
- Linux ELF I:\OrbitChat-worktrees\desktop-audit-20261210-artifacts\native-followup-20261210\release-c08d815b1bf5-linux-r1\linux-release\screenshare. SHA-256 787c6c6d8348c5398d16b46853379f44df6183bbbe2e235daad364425c106b80.
- Arch pakiety i plik skrótów I:\OrbitChat-worktrees\desktop-audit-20261210-artifacts\native-followup-20261210\release-c08d815b1bf5-linux-r1\linux-packages. Obie wersje deklarują pipewire-audio.

Android przy końcowym odczycie b74b825744929fee304cd8b77541636c8e6e7a3d. Zakres zmian ograniczono do funkcji dopisywania w ścieżce desktopowej. Porównanie całych diffów od wspólnej bazy nie wykazało nakładających się plików. Fizyczny klient Android ma status NOT RUN. Własny zestaw usług i wolumenów backendu testowego uprzątnięto.

Dłuższa zalogowana sesja, FPS i GPU, docelowy pulpit Linux/Wayland, sprzęt fizyczny, podpisywanie i uruchomienie podpisanej aktualizacji mają status NOT RUN. Dla realnego backendu i mediów patrz screenshare/tests/BACKEND_LIVE.md z osobnym kontrolowanym profilem oraz natywny test native-video z własnym SFU. Dalsza praca nad wirtualizacją wymaga regresji skoku do niewidocznego wiersza, przewijania po prepend, fokusu i interakcji z załącznikiem.

## Niezależny przegląd

Techniczny przegląd potwierdził warunek uporządkowanego prefiksu, zastąpienie modelu przy przesunięciu indeksów oraz desktopowy zakres. Przegląd wymagań odczytał RED, GREEN, test przytrzymania załącznika i trzy próby na rozmiar. Testy skoku i prepend używają ręcznie podstawionego modelu Slint, a osobna sonda przechodzi przez rzeczywisty kontroler przy dopisaniu. Oba przeglądy bez blokujących ustaleń.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"chat::tests::tail_append_keeps_published_rows_until_their_order_changes\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Windows, kod poprzedniego audytu i nowa regresja, Slint headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\tail-append-red.json",
      "reason": "ModelRc zmieniał instancję po dopisaniu wiersza."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"chat::tests::measure_tail_append\", \"--\", \"--ignored\", \"--exact\", \"--nocapture\"]",
      "environment": "Windows, Slint software offscreen, DemoBackend, 1000 × 740",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\tail-append-measure-baseline.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"chat::tests::measure_tail_append\", \"--\", \"--ignored\", \"--exact\", \"--nocapture\"]",
      "environment": "Windows, Slint software offscreen, DemoBackend, 1000 × 740",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\tail-append-measure-after.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"chat::tests::tail_append_keeps_published_rows_until_their_order_changes\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Windows, kontroler i Slint software offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\tail-append-green.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"chat::media::tests::cached_image_video_and_audio_decode_from_owned_fixtures\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Windows, testowa sonda Slint i syntetyczne media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\tail-append-attachment-press.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\native-followup-20261210\\\\windows-sustained.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\native-followup-20261210\\\\runtime\"]",
      "environment": "Windows Winit software, wcześniejsze wydanie dc9682e, procesowe skalowanie Slint",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\native-dpi-and-idle.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"ui_layout\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows, Rust/MSVC, Slint headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\windows-tail-append-regression.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\fdt-w1210\\\\debug\\\\examples\\\\backend-preview.exe\"]",
      "environment": "Windows, Slint offscreen i odrębny backend z własnymi kontami",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\windows-tail-backend-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"thumbnail_viewport\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Arch w Docker Desktop/WSL2, Slint offscreen, fixture z fontami Flinta",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\linux-tail-append-regression.json",
      "reason": "Po eksmisji miniatury asercja geometrii zgłosiła 11028→10884. Próba zachowana."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/devtest/debug/build/screenshare/c9dc3f1c0b524071/out/thumbnail_viewport-c9dc3f1c0b524071\", \"stage_c_real_viewport_500_rows_scroll_drafts_logout_and_ui_release\", \"--exact\", \"--nocapture\"]",
      "environment": "Arch w Docker Desktop/WSL2, ten sam binarny test i kontrolowany DejaVu z bazowego audytu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\linux-thumbnail-viewport-recheck.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Windows release, Rust/MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\release-c08d815b1bf5-windows-r1\\evidence\\windows-release-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\",\"-B\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\native-followup-20261210\\\\release-tools\\\\windows-native-loopback.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\windows-native-probe.py\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\native-followup-20261210\\\\release-c08d815b1bf5-windows-r1\\\\isolated-smoke\\\\Flint.exe\",\"I:\\\\OrbitChat-worktrees\\\\desktop-audit-20261210-artifacts\\\\native-followup-20261210\\\\release-c08d815b1bf5-windows-r1\\\\native-runs\"]",
      "environment": "Windows release, własne okno, profil i endpoint loopback",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\release-c08d815b1bf5-windows-r1\\evidence\\windows-release-native.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\"]",
      "environment": "Arch w Docker Desktop/WSL2, Rust 1.100.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\release-c08d815b1bf5-linux-r1\\evidence\\linux-release-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"python\", \"-B\", \"/audit/linux-x11-probe.py\", \"/out/linux-release/screenshare\", \"/out/native-x11\"]",
      "environment": "Arch w Docker Desktop/WSL2, izolowany Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\release-c08d815b1bf5-linux-r1\\evidence\\linux-release-native-x11.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"runuser\", \"-u\", \"flintaudit\", \"--\", \"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/tmp/flint-followup-runtime\", \"--output\", \"/tmp/flint-followup-packages\", \"--with-updater-bridge\"]",
      "environment": "Arch w Docker Desktop/WSL2, makepkg bez root",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-worktrees\\desktop-audit-20261210-artifacts\\native-followup-20261210\\release-c08d815b1bf5-linux-r1\\evidence\\linux-local-arch-packages.json"
    }
  ],
  "limitations": [
    "Przy dalszym powiększaniu listy wszystkie wiersze nadal są instancjonowane.",
    "Mierzono pojedynczą operację dopisania w testowym backendzie, przy środkowym położeniu przewijania. Czasy nie są pomiarem produkcyjnego backendu ani FPS.",
    "Natywny test 150% wymusza skalę Slint. Nie zmieniano DPI monitora ani ustawień Windows.",
    "Podpisywanie, hosted CI, publikacja, fizyczny Android i fizyczne urządzenia mają status NOT RUN."
  ]
}
```
