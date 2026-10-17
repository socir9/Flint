# Stage E — stabilizacja regresji Rust

**GREEN dla sprawdzonego kandydata C+D+E + #225 + osobna stabilizacja.**
Testowany commit kodu kandydata: `de74f6d61598544b8946ed322078827acdd805d0`.
Pełna bramka: **364 PASS / 0 FAIL / 17 ignored; exit 0**. Ignored nie są PASS.
Po poprawce: **70/70 dokładnych powtórzeń wideo**, **20/20 pełnych harnessów GUI** i **300/300 przypadków ACK**; dodatkowo izolowany rzeczywisty UI z zapisanymi renderami, exit 0.

Oryginalny PR [#223](https://github.com/socir9/OrbitChat/pull/223) pozostaje OPEN/DRAFT na `45046378d9da5e51437687849e9b53fc6f786b8d`. Nie dopisano do niego tych historycznych poprawek ani #225.
Osobna gałąź `fix/rust-media-ui-stabilization` bazuje na C+D/#222. Commit poprawki: `3e7b8b6a6a8ed0a76709372b8b24b82d1f937a17`. [#225](https://github.com/socir9/OrbitChat/pull/225) pozostaje osobną zależnością. Nie scalono PR, nie rozpoczęto F, wydania ani deploymentu.

## Konfiguracje i pełne przebiegi

| Konfiguracja | SHA kodu | Wynik workspace |
|---|---|---|
| C+D | `b6f9173071344f98f5fb322e3668e5e1f877f8fe` | 358 PASS / 1 FAIL / 17 ignored; exit 101 |
| C+D+E | `45046378d9da5e51437687849e9b53fc6f786b8d` | 360 PASS / 2 FAIL / 17 ignored; exit 101 |
| E+#225, przed stabilizacją | `075e8caa2a306fe72c722b70b5616f5bb64567bd` — lokalny cherry-pick `38df381e17f217371e45e32d84ab5afa29591ef9` na E | 364 PASS / 0 FAIL / 17 ignored; exit 0 |
| E+#225+stabilizacja | `de74f6d61598544b8946ed322078827acdd805d0` | 364 PASS / 0 FAIL / 17 ignored; exit 0 |

Dokładne polecenie pełnej bramki, identyczne z wcześniej raportowanym zakresem lib/bins/tests:

```sh
cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests --no-fail-fast -- --test-threads=1
```

Wykonano 33 harnessy; nie wyłączano innych testów. Pierwszy FAIL C+D to brak rzeczywistego konta UID 1000 w bazie NSS kontenera. Pełny rerun E zawiera ten błąd konfiguracji katalogu domowego oraz ACK. Konto i owned home skonfigurowano tylko w disposable guest, bez zmian w asercjach uprawnień. Dokładny test uprawnień potem PASS/exit 0, a oba pełne przebiegi E+#225 mają już prawidłowe środowisko. Receipts zachowują wszystkie wcześniejsze FAIL.

Warunki: ten sam Rust 1.98/Clang 21/Slint 1.18.1, wspólny trwały target, profile test/dev bez LTO, FFmpeg 5.1.9 i 7.1.5. Executor ma limit 2 CPU; low nie dodaje workerów, high dodaje dwa, heavy4 cztery. Serie są serializowane z buildami. Czas polecenia-wrappera obejmuje także oczekiwanie na flock lub native Cargo lock; nie jest czasem dekodowania. Przy zewnętrznym flock oczekiwanie znajduje się w child_wall_seconds, nawet gdy cache_wait_seconds=0. Latencje klatek pochodzą z Instant wewnątrz rzeczywistego testu.

Etykiety tabel: cd=C+D, e=C+D+E, e-ack=E+#225, ff5=FFmpeg 5.1.9, ff7=FFmpeg 7.1.5. Każdy nieudany przypadek wideo/GUI ma child exit 101 i exit 1 serii; udane przypadki i serie mają exit 0. Indywidualne kody wszystkich powtórzeń są zachowane w ZIP/runs.

## 1. Snapshot ACK — przyczyna potwierdzona

Fixture uznawało serwerowy licznik connections i chwilowe pending=false za koniec bootstrapu. Nie gwarantowało to obsłużenia connected ani opróżnienia refresh work. Dodatkowy snapshot zajmował bramki przygotowane dla dwóch GET; klient poprawnie nie ACK-ował niegotowego stanu. Potwierdzenie i pierwotny ślad reads=4: [raport #225](https://github.com/socir9/OrbitChat/blob/38df381e17f217371e45e32d84ab5afa29591ef9/screenshare/docs/SNAPSHOT_ACK_STABILIZATION.md).

| Konfiguracja | Standardowy przypadek w izolacji | Exit |
|---|---:|---|
| C+D | 4/10 | failed run 101; seria 1 |
| E | 1/10 | failed run 101; seria 1 |
| E+#225 | 10/10 | 0 |
| Końcowy kandydat — standard | 100/100 | 0 |
| Końcowy kandydat — 24 zadania Tokio ×4096 yield | 100/100 | 0 |
| Końcowy kandydat — overlapping refresh | 100/100 | 0 |

Marker presence sequence 0 przechodzi przez rzeczywisty WS i uporządkowaną pętlę; dopiero marker oraz brak pending i work dopuszczają fixture. Przejrzano pełny diff #225: zakaz ACK przed zwolnieniem aktualnego GET i końcowy unread=4 pozostają. Dochodzą wiadomość, dokładna liczba GET (2 lub 4) i rewizja refresh. Każdy z 300 run wykonał dokładnie jeden właściwy test; zero cases nie byłoby PASS. Plik fixture kandydata jest byte-identical z #225. Nie zmieniono produkcyjnego ACK ani jego deadline.

## 2. Wideo — synchronizacja fixture, bez regresji produkcyjnego playback

Test: `chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running`.
Oryginalne okno 100 ms + 6×60 ms zaczynało się od utworzenia procesów. Przy kontencji nie obejmowało jeszcze pierwszej kompletnej klatki. W E/FFmpeg 5 pierwsza klatka pojawiła się w śladzie po 559 ms, a pomiar skończył się po 510 ms z count=0. W innej próbie pierwsza klatka po 460 ms spowodowała burst i count=3. Zegar, generacja, PID i audio przeszły swoje wcześniejsze asercje. Wszystkie trzy owned procesy zabito i zebrano.

**Oryginalne, niezmienione binaria; PASS/liczba uruchomień:**

| Konfiguracja | FFmpeg | Bez dodatkowego load | Dwa workery CPU |
|---|---|---:|---:|
| cd | ff5 | 5/5 | 4/5 |
| cd | ff7 | 5/5 | 5/5 |
| e | ff5 | 5/5 | 5/5 |
| e | ff7 | 5/5 | 5/5 |
| e-ack | ff5 | 5/5 | 5/5 |
| e-ack | ff7 | 5/5 | 5/5 |

Wiersze E/FFmpeg 7 używają dodatkowej czystej, serializowanej serii. Pierwsza seria E/FFmpeg 7 zachowana w artefaktach nakładała się na focused build testu NSS i nie jest używana do porównania warunków.

**Pomiar diagnostyczny z zachowanymi oryginalnymi asercjami:**

| Przypadek | Klatki fixture | Spawn ms | Pierwszy pełny odczyt pipe ms | Okno gracza ms | Pipe / queue / odebrane / zaakceptowane | Zegar s | Reap |
|---|---:|---:|---:|---:|---|---|---:|
| cd-diagnostic-video-ff7-high-extra | 90 | 14 | brak przed reap | 509 | 0 / 0 / 0 / 0 | 0.100 → 0.496 | 3 |
| e-diagnostic-video-ff5-high-extra | 90 | 7 | 460 | 488 | 16 / 3 / 3 / 3 | 0.105 → 0.481 | 3 |
| e-diagnostic-video-ff5-heavy4 | 90 | 4 | 559 | 510 | 0 / 0 / 0 / 0 | 0.100 → 0.505 | 3 |
| e-diagnostic-video-ff7-heavy4 | 90 | 49 | brak przed reap | 570 | 0 / 0 / 0 / 0 | 0.101 → 0.520 | 3 |

Pipe oznacza kompletne RGBA rzeczywiście odczytane z FFmpeg; queue oznacza udane try_send. Zaakceptowane wymagają aktualnej generacji i pełnego RGBA. Liczniki są z kolejności logów do końcowego checkpointu; nie zgadujemy wewnętrznych buforów FFmpeg. Zegar workera i gracza mają osobne początki, zachowane w [analizie](evidence/stage-e-rust-stabilization/trace-analysis.json). Source fixture ma 90 rzeczywiście zdekodowanych przez ffprobe klatek. Nie zastosowano atrapy narzędzi.

Naprawa czeka na pierwszą kompletną klatkę, a po każdej z sześciu zmian gain wymaga następnej klatki i >60 ms postępu zegara. Granice 3 s startupu i 2 s ćwiczenia gain są wyłącznie deadline braku postępu; normalne zakończenie zależy od ramek i zegara. Zachowano `count > 3`, `position > start + 0.25`, identyczny PID i generację oraz działający proces audio. Dodano liveness dekodera i walidację RGBA/generacji. Produkcyjna część media.rs poza tym testem jest byte-identical z E.

**Po poprawce; cztery workery CPU przy limicie 2 CPU:**

| Konfiguracja | FFmpeg | Bez load | Cztery workery |
|---|---|---:|---:|
| fix | ff5 | 5/5 | 10/10 |
| fix | ff7 | 5/5 | 10/10 |
| final | ff5 | 5/5 | 10/10 |
| final | ff7 | 5/5 | 10/10 |

`fix` oznacza C+D+stabilizacja, `final` oznacza E+#225+stabilizacja. Dodatkowe serie fix z dwoma workerami także PASS; szczegóły i indywidualne exit codes są w wynikach.

## 3. Sidebar — pierwszy checkpoint ładowania, przyczyna potwierdzona

Test: `sidebar_input_settings_and_message_shapes_use_the_actual_ui`.
Dokładny timeout: `load-sidebar-and-incoming-size`, has_picture=false, incoming_size=125. Timer i odbiór wyniku appearance działają; renderer nie został jeszcze wywołany. Fixture raster 20×40 jest przez stary decode powiększany do 1024×2048 (z 800 do 2 097 152 pikseli, 8 MiB RGBA). Sam resize 20×40 zmierzono na 1627/2191/2478 ms podczas kontencji; w pełnym GUI ta sama ścieżka dla 30×60 zajęła 5899 ms przy czterech workerach.

Odtworzono timeout zarówno w pełnym harnessie ze wszystkimi pięcioma testami, jak i w izolacji pod load. Wcześniejsze testy ani cleanup nie są konieczne do wywołania awarii. Pierwszy render następuje dopiero po wczytaniu i zapisie preferencji; logi zawierają czasy pokazania UI, obu checkpointów i poszczególnych renderów. Kolejka wyników jest odbierana przez rzeczywiste timery Slint 50 ms, nie przez atrapę callbacków.

| Konfiguracja — pełny harness | Bez dodatkowego load | Dwa workery |
|---|---:|---:|
| cd | 5/5 | 0/5 |
| e | 5/5 | 0/5 |
| e-ack | 5/5 | 5/5 |
| fix | 5/5 | 5/5 |

Przy czterech workerach: stary E+#225 **0/3**, fix **5/5**, final **5/5**. Diagnostyczne C+D i E mają po 0/3 przy czterech workerach. Izolowane pomiarowe przypadki potwierdzają ten sam pierwszy checkpoint. Oryginalne GUI na C+D, E i E+#225 mają identyczny SHA-256 `f43e8887114ddd2cc14897b357655df373590e290ef0972f05d0769e8445916c`; niezależność od E wynika także z powtórzeń i śladu, nie wyłącznie z niezmienionego źródła.

Zmiana produkcyjna usuwa wyłącznie zbędne powiększanie małych rastrów. Większe nadal używają istniejącego limitu 2048 i filtra. Test native 30×60 zamiast samej proporcji zabezpiecza tę regresję kosztu. Timeout UI pozostaje 2 s; obie funkcje gotowości nadal wymagają rzeczywistych stanów i zapisów. Pozostają wszystkie asercje nawigacji, ustawień, wiadomości, oryginału obrazu i incoming preview. Dodano faktyczne kliknięcie i klawiaturę pola wiadomości na obu rozmiarach. Renderowane są dark/light settings, sidebar controls, trzy wyrównania i borderless messages, reply/attachment i incoming preview. Obrazy syntetyczne są w ZIP/snapshots.

## Jakość, historia i ograniczenia

- Clippy workspace lib/bins/tests: exit 0, domyślne ostrzeżenia; nie dodano allow ani zmiany polityki. Scoped rustfmt trzech plików: exit 0. Nie przedstawiamy tego jako globalnego rustfmt; historyczny dług nie został przeniesiony do nowego diffu.
- [Review źródeł i historii](evidence/stage-e-rust-stabilization/review.json) oraz [zgodność źródeł i binariów](evidence/stage-e-rust-stabilization/source-identity.json): exit 0. Tylko trzy pliki stabilizacji i fixture #225 różnią kod kandydata od E. C, D i oryginalny E pozostają przodkami. Bazowe worktree C+D i E są czyste. Nie dotknięto CallSession, FGS, mikrofonu, capture, thumbnail cache, AttachmentIntent, backendu produkcyjnego, kontraktów, CI ani F.
- Windows: NOT RUN, brak runnera. Android preview/JVM: NOT RUN, zmieniony produkcyjny moduł jest desktop-only, Android źródła/build/ABI nie zmieniły się. Rust workspace nadal wykonuje istniejące regresje Android-state; nie jest to dowód fizycznego Androida ani RTP/OEM. Nie uruchamiano host GUI ani urządzeń.
- 17 default ignored pozostaje niewykonane, z nazwami i powodami w [wynikach](evidence/stage-e-rust-stabilization/results-summary.json). Nie wliczono ich do PASS. Hosted CI nie jest potwierdzone tymi lokalnymi receipts; przed publikacją NOT RUN, aktualny stan należy czytać w Checks PR.
- Zachowano setup FAIL Clang 19→wymagany 21 oraz NSS, a także błąd powłoki pomocniczego runnera po zakończonej serii (zmieniono aktywny plik; składnię sprawdzono, dane prób i receipts zachowane). Pierwszy E run ma ucięty stdout, exit 101 i przyczynę **UNKNOWN**; nie przypisujemy jej produktowi ani nie deklarujemy jej rozwiązania. Pełny rerun E i końcowy kandydat mają kompletne logi.

## GitHub Actions po publikacji — BLOCKED

Na opublikowanym HEAD dokumentacji `bc798cff2aef9a4d54896539b6c327004e7b1a53` Actions oznaczyło joby jako FAIL **przed przydzieleniem runnera**; lista steps jest pusta. Adnotacja wszystkich zablokowanych jobów brzmi:

> The job was not started because an Actions budget is preventing further use.

Dotyczy to [Linux i Windows headless](https://github.com/socir9/OrbitChat/actions/runs/39070573643), [compose](https://github.com/socir9/OrbitChat/actions/runs/39070573640) oraz [evidence-format](https://github.com/socir9/OrbitChat/actions/runs/39070628468). To stan **CI FAIL / wykonanie testów NOT RUN**, nie nieudany proces testowy Rust. Pełny odczyt API i adnotacje: [github-ci.json](evidence/stage-e-rust-stabilization/github-ci.json). Lokalny walidator struktury opisu PR wykonał się z exit 0.

Lokalna bramka kandydata pozostaje GREEN; **hosted CI nie jest GREEN**. Nie zmieniono workflowów ani budżetu Actions. Archiwum raw-evidence.zip jest zamkniętym snapshotem lokalnej walidacji sprzed publikacji; ten późniejszy stan CI zapisano osobno. Kolejny commit zmienia tylko dokumentację, bez zmiany testowanego kodu. Aktualny stan jest na [Checks #226](https://github.com/socir9/OrbitChat/pull/226/checks).

## Decyzje

1. **Czy Rust C+D+E+#225 jest GREEN?** Tak dla sprawdzonego kandydata z osobną stabilizacją `de74f6d`: pełny workspace exit 0 i zero niewyjaśnionych FAIL w końcowej bramce. Czysty E+#225 też miał pojedynczy exit 0, lecz jego stary Sidebar nadal ma odtwarzalny FAIL pod silniejszym load.
2. **Czy wideo i Sidebar są stabilne?** Wszystkie wykonane powtórzenia poprawionego kodu są PASS na opisanym Linux/FFmpeg 5.1.9/7.1.5, także przy czterech workerach CPU. To ograniczona, zmierzona seria, nie gwarancja wszystkich platform i obciążeń.
3. **Czy istnieje potwierdzona regresja produkcyjna E?** Nie wykazano takiej regresji. Potwierdzono starszą nieefektywność produkcyjnego dekodera Sidebar (kod obecny od `71bd0a701d245f932cf81935090a8b9c603dcf3d`) oraz dwa problemy synchronizacji fixture.
4. **Czy rozpocząć promocję #224?** Nie dla obecnych zdalnych HEAD-ów. Najpierw należy uwzględnić niezależne #225 i tę stabilizację w docelowej integracji oraz uzyskać wykonanie wymaganych checks po odblokowaniu budżetu Actions. #223 pozostaje OPEN/DRAFT; F nie rozpoczęto.

## Test Evidence

Poniżej końcowe checks; pełne wcześniejsze FAIL, wszystkie polecenia i indywidualne child exit codes zachowano w [TEST_EVIDENCE.json](evidence/stage-e-rust-stabilization/TEST_EVIDENCE.json), [receipts.json](evidence/stage-e-rust-stabilization/receipts.json) i [raw-evidence.zip](evidence/stage-e-rust-stabilization/raw-evidence.zip). [Timings](evidence/stage-e-rust-stabilization/timings.json) generuje repozytoryjny task-report.py. Wpisy SELF-REPORTED opisują rzeczywiste lokalne procesy, nie autorytet CI. SHA testowanych binariów i pełne snapshoty źródeł są w ZIP/binaries/*/identity.json.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-workspace",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-clippy",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"--check\", \"screenshare/src/media.rs\", \"screenshare/src/sidebar_image.rs\", \"screenshare/tests/gui_zip_ui.rs\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#scoped-rustfmt",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e/review.py\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#source-history-review",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"python3\", \"/workspace/work/stage-e/verify-identities.py\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-source-identity",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff7/main-tests\", \"100\", \"low\", \"/workspace/work/stage-e/runs/final-ack-300\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"backend::stage_b_tests::stage_b_snapshot_ack_with_runtime_load\", \"backend::stage_b_tests::stage_b_snapshot_ack_with_overlapping_refresh\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-ack-300",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"env\", \"FLINT_REGRESSION_LOAD_WORKERS=4\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff7/gui-tests\", \"5\", \"high\", \"/workspace/work/stage-e/runs/final-ui-heavy4\", \"FULL_HARNESS\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-ui-heavy4",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"/workspace/work/stage-e/binaries/final/ff7/gui-tests\", \"sidebar_input_settings_and_message_shapes_use_the_actual_ui\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-ui-isolated",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"emoji-rendering\", \"--test\", \"gui_zip_ui\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#fix-focused-targets",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff5/emoji-tests\", \"5\", \"low\", \"/workspace/work/stage-e/runs/final-video-ff5-low\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-video-ff5-low",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"env\", \"FLINT_REGRESSION_LOAD_WORKERS=4\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff5/emoji-tests\", \"10\", \"high\", \"/workspace/work/stage-e/runs/final-video-ff5-heavy4\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-video-ff5-heavy4",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff7/emoji-tests\", \"5\", \"low\", \"/workspace/work/stage-e/runs/final-video-ff7-low\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-video-ff7-low",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"env\", \"FLINT_REGRESSION_LOAD_WORKERS=4\", \"python3\", \"/workspace/work/stage-e/repeat-cases.py\", \"/workspace/work/stage-e/binaries/final/ff7/emoji-tests\", \"10\", \"high\", \"/workspace/work/stage-e/runs/final-video-ff7-heavy4\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\"]",
      "environment": "Linux x86_64; Rust 1.98.0, Clang 21, Slint 1.18.1, FFmpeg 5.1.9/7.1.5; owned headless fixtures; SDL dummy.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/receipts.json#final-video-ff7-heavy4",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "view_image /workspace/work/stage-e/snapshots/chat-1100-2.png",
      "environment": "Owned synthetic PNG produced by the isolated real Slint UI harness",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/raw-evidence.zip#snapshots/chat-1100-2.png"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — native Windows Rust workspace and FFmpeg/UI repetitions",
      "environment": "No Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only the Linux managed executor is available."
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication.",
    "Linux x86_64 only; no native Windows runner or physical Android acceptance.",
    "17 default ignored workspace tests were not executed and are not PASS; exact names/reasons are in results-summary.json.",
    "Android preview/JVM not rerun: only desktop sidebar production code and desktop test fixtures changed; Android source/build/ABI is unchanged.",
    "The first E workspace attempt has truncated stdout and exit 101; its cause is UNKNOWN and it is excluded from cause attribution. A complete E rerun is retained.",
    "The initial E/FFmpeg 7 low/high batch overlapped the focused NSS build; clean serialized repetitions are used in the comparison table.",
    "Hosted CI is not established by these local receipts. No merge, release, deployment, CI configuration change, or F integration was performed."
  ]
}
```
