# Etap C — bounded thumbnails i bezpieczne procesy preview

Raport po polsku, 17 października 2026. Baza `integration`: `36c8fce1c4addab0303dd6a673e93c1a1a858dc7`. Gałąź `fix/stage-c-bounded-media`. Początkowo PR #219 (A) i #220 (B) były otwarte i niescalone; kod obu PR nie jest kopiowany do C. Końcowy status i SHA podano przy publikacji.

## Status i przyczyny

**OC-05:** implementacja cache z budżetem bajtów, viewportem i zarządzaniem referencjami UI. **OC-14:** ograniczone, anulowalne operacje FFmpeg/ffprobe z reapingiem. Wyniki wykonanych testów i ograniczenia platformowe podano niżej; implementacja nie stanowi akceptacji natywnego Windows/Androida.

Desktop przechowywał obrazy do 2048×2048 dla całej załadowanej historii, a timer 16 ms ponownie skanował wszystkie wiadomości. Android również traktował model historii jako viewport. Nieograniczone kanały przyjmowały kolejne zadania. Samo usunięcie obrazu z mapy nie usuwało `attachment_preview`, zagnieżdżonych `extra_attachments` ani draftów. Procesy preview używały blokujących `output()`, `read_to_end()` i `wait()` bez deadline.

## Architektura i pamięć

- Wspólny `thumbnail::Cache` stosuje ważone LRU i rozlicza rzeczywiste `width × height × 4` zweryfikowanego RGBA. Desktop: **32 MiB**, Android: **16 MiB**. To budżety pikseli miniatur, nie całkowitego RSS aplikacji. Android ma mniejszy budżet z uwagi na współdzielony heap natywny/JNI i ograniczenia telefonów.
- Miniatury mają maksymalną krawędź **640 px**, czyli 2× typowy rozmiar karty około 320 px. Mniejsze obrazy zachowują piksele; proporcje i EXIF są stosowane przed skalowaniem. Oryginał/zoom/fullscreen mają odrębnego właściciela i zachowują dotychczasowe limity i rozdzielczość.
- Admission rezerwuje najgorszy koszt jednej miniatury: maksymalnie **16 desktop / 8 Android** aktualnie żądanych ścieżek. Pozostaje miejsce na ciepłe wpisy. Dodatkowy limit 1024 wpisów chroni metadane przy bardzo małych obrazach; nie zastępuje budżetu bajtów.
- Jeden worker miniatur, maksymalnie **16** oczekujących ścieżek i **1** wynik w kanale. Pending work jest zastępowany, deduplikowany i sortowany według widoczności. Rustowy dekoder desktopowy rezerwuje źródło, konwersję RGBA i workspace w ramach **256 MiB**; jest tylko jedna taka operacja naraz. Przejściowe kopie RGBA i kanał wyników są ograniczone rozmiarem 640 px i liczbą slotów. Nie utożsamia się tego z limitem RSS FFmpeg ani renderera.
- Fallback FFmpeg zachowuje `file,pipe`, jeden thread, ograniczenie pojedynczej alokacji i liczby pikseli wejściowych. Zwraca skalowany PNG, którego wymiary i długość RGBA są ponownie weryfikowane. Nie dodano dekodera sieciowego.
- Android korzysta z natywnego `ImageDecoder` skalującego przed alokacją wyniku. Osobne JNI `thumbnailImage`/`thumbnailVideo` zwracają ograniczone RGBA; retriever wideo jest zwalniany w `finally` po każdym zadaniu i nie trafia do cache playbacku. Dotychczasowe limity wymiarów i kontrola dostępnego heap pozostają. Gdy natywny kodek nie obsługuje formatu, zachowano fallback Rust ze scratch budget 96 MiB; nie uruchamia się zewnętrznego dekodera na Androidzie. Limit 640 dotyczy wyniku miniatury; backend Rust może odczytać pełne piksele źródła w swoim budżecie, a nie każdy kodek pozwala pominąć je podczas decode.

## Viewport, prefetch i referencje

Slint zgłasza przecięcie rzeczywistej geometrii wierszy z obszarem historii oraz, na desktopie, osobno każdej karty załącznika. Prefetch obejmuje pół wysokości viewportu przed i za nim. Długa wiadomość z 40 załącznikami może załadować końcowe karty po przewinięciu, zamiast stale wybierać pierwsze wpisy. Priorytet: widoczne karty, bieżący draft, prefetch. Pobieranie prywatnych plików również sprawdza viewport i priorytet załącznika; zachowuje istniejącą weryfikację długości/SHA-256 oraz odrębne intencje preview/save.

Timer miniatur 80 ms sprawdza mały zestaw sygnałów i wyniki workera. Pełny model jest przetwarzany dopiero po rzeczywistej zmianie geometrii, danych, scope albo po zakończeniu dekodowania. Powtórne zgłoszenie tej samej geometrii nie ustawia dirty flag. Playback zachowuje swój timer klatek, bez dawnego pełnego skanowania miniatur co 16 ms. Preload czatu jest także zależny od rewizji.

Po wyjściu z zakresu zainteresowania lub eviction adapter ustawia pusty obraz w głównym załączniku, wszystkich dodatkowych załącznikach i draftach, zachowując tożsamość modyfikowalnych modeli. Obsłużono też modele wymagające zastąpienia. Cache może utrzymać wyłącznie wpisy mieszczące się w budżecie. Proporcje kart są zachowywane bez pikseli, aby eviction nie zmieniało wysokości historii. Zmiana rozmowy, strony i epoch czyści cache i anuluje stare zadania; przestarzałe wyniki nie wracają do UI. Drop runtime czyści referencje i kończy worker. Aktywny oryginał jest niezależny; po zamknięciu podglądu jego referencje również są czyszczone.

**Zależność od A:** baza nie zawiera renderowania dodatkowych kart Androida z PR #219. C nie kopiuje tego UI. Nieistniejące w bazie karty nie otrzymują widoczności i nie powodują dekodowania ukrytych danych. Wspólny cache rozumie wszystkie indeksy; po scaleniu A trzeba podłączyć analogiczne zgłaszanie geometrii jego nowych kart i powtórzyć regresje. Nie deklaruje się naprawy OC-07 przez ten PR.

## Deadline, cancellation i cleanup

`process::run_preview` używa pliku tymczasowego zamiast blokującego czytelnika pipe. Polling co 10 ms sprawdza cancellation, deadline, rozmiar outputu i zakończenie procesu. Strażnik RAII wykonuje kill i wait/reap także na błędzie. Nie powstają dodatkowe wątki czytające pipe, które mogłyby przetrwać anulowanie. Odczyt do pamięci ma limit; plik i deskryptory są zwalniane po operacji. Limit pliku na dysku jest sprawdzany okresowo i może być chwilowo przekroczony pomiędzy sprawdzeniami; nie jest to deklaracja limitu RSS dziecka.

Deadline: **5 s** dla ffprobe, **8 s** dla miniatury i **12 s** dla pierwszej klatki oryginału/seek. Walidacja własnego dźwięku ffprobe także ma 5 s i ograniczenie protokołów; jej runtime anuluje i czeka na reap aktywnego probe przy zamknięciu. Normalny playback nie otrzymuje krótkiego deadline preview.

Oryginały i metadane mają osobny worker: **1 aktywne + 1 zastępowane oczekujące** żądanie. Zmiana otwartego pliku, seek, zamknięcie, rozmowa i shutdown anulują poprzednią pracę. Osobne generacje odrzucają stare klatki. Jednocześnie mogą działać najwyżej dwa krótkie dekodery załączników (miniatura i jawny podgląd); długotrwałe procesy playbacku są odrębnie zarządzane przez Player.

Rustowego dekodowania obrazu i wywołania natywnego kodeka JNI nie można przerwać w dowolnej instrukcji. Cancellation działa przed/po takiej ograniczonej operacji; stare wyniki są odrzucane, a shutdown czeka na jej powrót. Nie deklaruje się twardego deadline ani przerywania zawieszonego kodeka platformowego Androida. Procesy FFmpeg/ffprobe mają aktywne kill/reap.

## RED/GREEN i pomiary

Pierwszy RED na bazie: 16 777 216 bajtów miniatury 2048×2048 oraz lokalny FFprobe/DASH/FIFO, który wrócił dopiero po ratunkowym odblokowaniu po około 403 ms mimo żądanego deadline 100 ms. GREEN zachowuje ten sam syntetyczny fixture i kolejną poprawną operację po timeout. Dodatkowy kontrolowany proces potwierdza cancellation i brak PID w `/proc` po reap; test sprawdza również limit outputu i precancel.

Dodatkowy test tej samej rzeczywistej implementacji media runtime wykonano na odłączonym worktree czystej bazy z dodanym wyłącznie plikiem testowym. Fixture to własny PNG 2048×2048 z 100/500 lokalnymi hardlinkami. RED zatrzymuje próbę zaraz po przekroczeniu budżetu; nie dekoduje całych 100/500 obrazów i nie próbuje alokować 1,56/7,81 GiB. Testy 100 i 500 odtwarzają pozostawione referencje w modelu UI. Wyniki nie są pomiarem produkcyjnego procesu z backendem.

### Ten sam realny runtime i fixture PNG 2048×2048 (headless)

| Historia | Maks. piksele UI przed [bajty] | Po [bajty] | Peak RSS harnessu przed [KiB] | Po [KiB] |
|---:|---:|---:|---:|---:|
| 0 | 0 | 0 | 57 964 | 59 312 |
| 100 | 50 331 648 | 3 276 800 | 148 260 | 96 576 |
| 500 | 117 440 512 | 3 276 800 | 249 552 | 125 188 |

RED jest próbkowany po aktualizacji UI i zatrzymuje się po stwierdzeniu przekroczenia 32 MiB; dlatego obserwuje 48/112 MiB, nie dokładnie budżet plus jeden obraz. RSS to systemowe `VmHWM` **procesu testowego z rzeczywistym media runtime**, obejmujące także utworzenie fixture i renderer. HWM jest kumulacyjne w danym procesie; próby 0/100/500 uruchomiono w tej samej kolejności przed/po, na Debianie 13, Rust 1.98.0, FFmpeg 7.1.5, w tym samym bazowym obrazie Docker. Nie jest to RSS natywnej aplikacji z backendem.

Pierwszy dowolny obraz w modelu UI: 100 — 262,026 → 650,206 ms; 500 — 1009,850 → 2188,659 ms. Na bazie mógł to być obraz poza viewportem; pomiar **nie ustanawia porównania time-to-first-visible**. Po C obrazy są żądane z geometrii viewportu. W bazowym eksperymencie time-to-first-visible pozostaje NOT RUN, bo przerwano próbę przy przekroczeniu budżetu.

### Microbenchmark dekodera: ten sam własny PNG, 20 prób, profil test/dev

| Metryka | Przed | Po |
|---|---:|---:|
| Cold image-cache decode p50/p95 [ms] | 109,270 / 112,209 | 121,350 / 124,997 |
| Warm lookup p50/p95 [ms] | 0,001052 / 0,001201 | 0,001352 / 0,001703 |
| Pierwsza próba [ms] | 111,645 | 122,570 |
| Bajty pojedynczej miniatury | 16 777 216 | 1 638 400 |

p50 oznacza górną próbkę środkową (11. z 20), a p95 — 19. posortowaną próbkę.

Pojedynczy cold decode jest tu około **11% wolniejszy** wskutek przygotowania mniejszego wyniku, a retencja jednej miniatury jest **10,24× mniejsza**. Nie deklaruje się przyspieszenia pojedynczego dekodowania. Warm lookup oznacza brak dekodowania i pomiar mapy, nie pełną latencję UI/LRU produkcji; cache systemu plików nie był czyszczony. Wcześniejszy wariant skalowania osiągnął p50/p95 956,452/1016,861 ms i został zastąpiony próbkowaniem; jego receipt też zachowano.

### Realny Slint i syntetyczny worker (oddzielny harness po C)

| Historia | Desktop: pierwszy widoczny wynik [ms] | Android UI na Linux [ms] | Idle: ticki CPU / dodatkowe skany modelu |
|---:|---:|---:|---|
| 0 | nie dotyczy | nie dotyczy | 0 / 0 |
| 100 | 266,426 | 203,282 | 0 / 0 |
| 500 | 897,320 | 514,955 | 0 / 0 |

Okno idle wynosi około 426 ms; `CLK_TCK=100`, więc zero ticków oznacza wynik poniżej rozdzielczości licznika, **nie dokładnie 0% CPU**. Fixture dekodera zwraca RGBA 640×640; te wartości nie są benchmarkiem natywnych kodeków Androida ani czasem dekodowania własnego PNG z poprzedniej tabeli.

Cache pusty ma 0 bajtów; częściowy jest mierzony metrykami runtime, np. desktop 3 276 800/6 553 600 bajtów przy 100/500 wiadomościach, Android 4 915 200/9 830 400. Pełne rozliczenie kosztów w testach 100/500/5000 obrazów nigdy nie przekracza 33 554 432 desktop / 16 777 216 Android — to sprawdzony charge budget, nie dodatkowy pomiar RSS. W overloadzie 500 kandydatów/100 szybkich generacji test stwierdza maksymalnie 1 aktywny worker i kolejkę ≤16; po cancellation i shutdown kontrolowane PID nie istnieją (0 pozostawionych procesów w tych przypadkach).


Pełne **RSS aplikacji**, GPU/renderer, wydajność z backendem oraz idle CPU natywnej aplikacji: **NOT RUN**. Podane RSS, czas pierwszego wyniku i CPU dotyczą wyłącznie opisanych harnessów headless. Budżet CPU pikseli jest sprawdzony testami; nie zastępuje pomiaru całej aplikacji. Obliczenia 100×16 MiB i 500×16 MiB są wyłącznie ilustracją ryzyka, nigdy pomiarem RSS.

## Weryfikacja i pozostałe ryzyka

**Linux:** wykonano pełny workspace: 329 PASS, 2 FAIL, 17 domyślnie ignored. Oba FAIL dotyczyły tego samego nowego testu obserwacji PID w dwóch binariach; proces nie był widoczny przez listę dzieci wątku w tym kontenerze. Obserwację zmieniono na dopasowanie własnego, unikalnego inputu w `/proc`; logika produkcyjna nie została przez tę korektę zmieniona. Obie dotknięte suity ponowiono w całości: **96 + 45 PASS**, zero FAIL. Po zastąpieniu ich poprzednich wyników pełne pokrycie wykonanych suit wynosi **331 PASS, 17 domyślnie ignored**. Nie oznacza to, że pierwotna komenda workspace zwróciła exit 0 — jej FAIL pozostaje w evidence.

**Android preview na Linux:** pełny zestaw **13 PASS** (9 adapter/decoder/cache + 4 viewport/cache). Po zachowaniu fallbacku Rust ponowiono wszystkie 9 testów adaptera: **PASS**. JNI jest syntetyczną granicą; kompilowany jest rzeczywisty mobile adapter i rzeczywiste Android Slint. Test weryfikuje 640×320 thumbnail, oryginał 2048×1024, ograniczony fallback po błędzie native oraz czyszczenie po logout. Początkowo brakowało jawnej testowej zależności `tempfile` i nazwy parametru w mocku — poprawiono bez pomijania testów.

**Clippy:** pełny workspace exit 0, z ostrzeżeniami istniejącego kodu. Natywny adapter testowy ma również ostrzeżenia o nieodczytanych metrykach diagnostycznych. **Rustfmt:** wszystkie wymienione nowe/zmienione moduły mediów i testy exit 0; pełny `cargo fmt --all -- --check` FAIL także na bazie. Zachowano pełny diff bazowego fmt oraz osobne sprawdzenie wyeksportowanych plików; fragmenty `chat.rs`/`login.rs` formatowano bez przepisywania istniejącego długu. **Slint, multimedia, account/session, pobieranie/SHA/rozmiary, upload/realtime:** wykonane regresje w opisanych suitach. Żadnego testu nie wyłączono dla PASS.

Raport Cargo timing potwierdza 6m04s kompilacji w profilu test, głównie powtarzanej kompilacji dużych targetów Slint (m.in. app test 43,28 s, app 36,47 s, kolejne testy UI 27–29 s). To czasy kontroli, nie benchmark aplikacji. Nie używano release/LTO.


- Windows natywny oraz Android APK/NDK/JNI/SAF/urządzenie: **NOT RUN**, brak odpowiednich runnerów i SDK/urządzenia. Test realnego Android Slint i kompilacja adaptera z syntetyczną granicą JNI na Linux nie ustanawiają sukcesu platformowego ani akceptacji HEIF/AVIF na urządzeniu.
- Pierwszy pełny workspace miał błąd niezmienionego testu updatera, ponieważ bazowy obraz nie znał uruchamianego UID 1000 w `getent`. Obraz pochodny dodaje wyłącznie konto z katalogiem roboczym testu; kod updatera i test nie są zmieniane.
- Zachowano błędy przygotowania: brak `md-5` offline, początkowy błąd typów adaptera, brak `git` w kontenerze formatera, wykrycie nadmiernych dirty scans oraz ENOSPC podczas Clippy/kompilacji spowodowane pełnymi kopiami VFS wielu czekających kontenerów. Sześć oczekujących wrapperów zatrzymano przed uruchomieniem Cargo, oznaczono NOT RUN i zastąpiono kolejnością seryjną; zwolniono ponad 20 GiB bez czyszczenia cache. Nie ukrywa się ich jako PASS. Cache nie został czyszczony.
- Cache obejmuje CPU RGBA i ma ograniczoną liczbę metadanych. Nie obejmuje pamięci aktywnego oryginału, renderera/GPU ani całego RSS natywnych kodeków. Jedna rozmowa z wyjątkowo wieloma jednocześnie widocznymi kartami podlega admission; preferencja widoczności działa w ramach budżetu.
- Miniatury Rust stosują szybkie próbkowanie; szczegółowy oryginał pozostaje bez zmian. Wymagana jest wizualna ocena jakości na rzeczywistych ekranach Windows/Androida.
- Nie uruchamiano produkcji, hostowego GUI ani przechwytywania urządzeń. Nie zmieniano backendu, kontraktów, wydania, podpisów ani deploymentu.

## Gotowość D–F i PR

GitHub Actions dla kodu `16f2163`: **NOT RUN — budżet**. GitHub pokazuje FAILURE, ale adnotacje wszystkich czterech jobów mówią: `The job was not started because an Actions budget is preventing further use.` [Windows/Linux](https://github.com/socir9/OrbitChat/actions/runs/39022858267), [Integration](https://github.com/socir9/OrbitChat/actions/runs/39022858239), [evidence-format](https://github.com/socir9/OrbitChat/actions/runs/39022858289). Potwierdzono brak startu, a nie błąd produktu ani PASS. Szczegóły w [obserwacjach API](evidence/stage-c/github-actions.json).

Etapy D–F można rozpocząć jako niezależne prace implementacyjne. C wymaga przeglądu oraz natywnej akceptacji platformowej; po scaleniu A/B konieczna jest integracja i odpowiednie powtórzenie regresji. Brak automatycznego merge, wydania i deploymentu.

PR: [#221 — bounded thumbnail memory and safe media decoders](https://github.com/socir9/OrbitChat/pull/221). Kod: `16f216376f06eb2182089e40060ef2858c21e6a7`. Przed publikacją ponownie potwierdzono: #219 i #220 OPEN; integration nadal `36c8fce1c4addab0303dd6a673e93c1a1a858dc7`.

## Test Evidence

Wpisy SELF-REPORTED. Polecenia, wyniki, czasy i manifesty pochodzą z `headless-checks.py`; tabelę wygenerowano przez `task-report.py`. Raw receipts i pełne logi wszystkich prób, w tym FAIL, są w [archiwum](evidence/stage-c/raw-check-artifacts.zip), a [raport czasów](evidence/stage-c/timings.md) rozróżnia pomiary od czasu bez pomiarów.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-app-first.json",
      "reason": "Początkowy błąd typu w nowym adapterze; poprawiono."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-benchmark-after.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-benchmark-before.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy-media-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy.json",
      "reason": "ENOSPC: kopie VFS czekających kontenerów, nie wynik lintu produktu."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--features\", \"synthetic-media-tests\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-benchmark.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-clippy.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_memory_probe\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-memory.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-mobile.json",
      "reason": "Brak jawnej zależności tempfile w testowym adapterze; poprawiono i pełne 13 PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-workspace.json",
      "reason": "Dwa FAIL nowego obserwatora PID w kontenerze; obie dotknięte suity po poprawce 96+45 PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"work/stage-c/format-base/media.rs\", \"work/stage-c/format-base/media_types.rs\", \"work/stage-c/format-base/process.rs\", \"work/stage-c/format-base/chat.rs\", \"work/stage-c/format-base/login.rs\", \"work/stage-c/format-base/sound_settings.rs\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-base.json",
      "reason": "Istniejące różnice formatowania także na bazie; zachowano diff. Nowe moduły i testy sprawdzono osobno."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"work/stage-c/baseline/screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-full-baseline.json",
      "reason": "Istniejące różnice formatowania także na bazie; zachowano diff. Nowe moduły i testy sprawdzono osobno."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-workspace.json",
      "reason": "Istniejące różnice formatowania także na bazie; zachowano diff. Nowe moduły i testy sprawdzono osobno."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-changed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/media_memory_tests.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_adapter.rs\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/media_memory_tests.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_adapter.rs\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-confirmed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks-host.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks.json",
      "reason": "Kontener formatera nie miał git; ponowiono na hoście."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_ui.rs\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-new-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-green-first.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_blocked_metadata_switch_and_shutdown_reap_children\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-lifecycle-observer.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"work/stage-c/baseline/screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_memory_probe\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-memory-red-baseline.json",
      "reason": "Oczekiwany RED 100/500: pozostawione referencje UI przekroczyły budżet."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-adapter.json",
      "reason": "ENOSPC przed kompilacją adaptera; ponowiono po zwolnieniu czekających kontenerów."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"thumbnail_adapter\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-fallback-green.json",
      "reason": "Brak nazwy parametru path w mocku testowym; poprawiono, wszystkie 9 testów ponownie PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"thumbnail_adapter\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-fallback-green2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--test\", \"emoji-rendering\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-observer-suites-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-red-online.json",
      "reason": "Oczekiwany RED: 16 MiB miniatury i brak deadline blokującego FIFO."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-red.json",
      "reason": "Brak md-5 w cache offline; przygotowanie, testy nie wystartowały."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-regressions-first.json",
      "reason": "Niezmieniony test updatera wymaga systemowego konta UID 1000; poprawiono obraz testowy."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"-t\", \"orbitchat-cloud-native:stage-c\", \"work/stage-c/image\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-test-user-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-cards.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-first.json",
      "reason": "Ten sam błąd typu w adapterze; poprawiono."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-geometry.json",
      "reason": "Wykryto niepotrzebne dirty scans; naprawiono semantyczne porównanie widoczności."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-idle-fix.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Lokalny proces Linux x86_64; Rust 1.98.0, Docker Debian 13, FFmpeg 7.1.5; headless i własne fixture. Formater hostowy i budowa obrazu są krokami przygotowania.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-second.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests -- --test-threads=1",
      "environment": "Brak natywnego runnera Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Nie wykonano kompilacji ani uruchomienia na Windows; Linux nie ustanawia sukcesu platformowego."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-media-lifecycle.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-final.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"authenticated_account_group_rejects_caller_supplied_privileges\", \"--\", \"--nocapture\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-updater-account.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--features\", \"synthetic-media-tests\", \"--\", \"--nocapture\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-benchmark-final.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_memory_probe\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-memory-green.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Oczekujący kontener Docker VFS; Cargo nie wystartowało",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-regressions-final.not-run",
      "reason": "Wrapper stopped before Cargo launch to release private Docker VFS copies; rescheduled serially, test selection unchanged."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "bash screenshare/android/scripts/build-apk.sh; akceptacja APK/JNI/AVIF/HEIF/SAF na urządzeniu",
      "environment": "Android SDK/NDK/urządzenie nie są skonfigurowane w sesji; Rust ma tylko target Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux Slint i mock JNI nie są natywną akceptacją Androida."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"work/stage-c/pr-event.json\"]",
      "environment": "Docker Debian 13; lokalny walidator struktury PR",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-pr-structure.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / ScreenShare / Headless windows-2022",
      "environment": "GitHub Actions dla kodu 16f2163; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/github-actions.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39022858267/job/117367972699",
      "reason": "The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / ScreenShare / Headless ubuntu-24.04",
      "environment": "GitHub Actions dla kodu 16f2163; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/github-actions.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39022858267/job/117367972824",
      "reason": "The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions / Test evidence structure / evidence-format",
      "environment": "GitHub Actions dla kodu 16f2163; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/github-actions.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39022858289/job/117367972555",
      "reason": "The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions / Integration / compose-validation",
      "environment": "GitHub Actions dla kodu 16f2163; żaden krok nie wystartował",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/github-actions.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/39022858239/job/117367972303",
      "reason": "The job was not started because an Actions budget is preventing further use."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"work/stage-c/pr-event.json\"]",
      "environment": "Lokalny Linux, walidator struktury zaktualizowanego opisu PR",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-pr-ci-structure.json"
    }
  ],
  "limitations": [
    "Wyniki lokalne SELF-REPORTED; nie ustanawiają hosted CI ani natywnej akceptacji Windows/Androida.",
    "331 PASS i 17 default ignored jako pokrycie wszystkich suit po ponowieniu dwóch dotkniętych suit (96+45); pierwotny workspace zachowuje FAIL obserwatora testowego.",
    "13 testów Android UI/adapter na Linux PASS; po dodaniu bounded Rust fallback ponowiono 9 testów adaptera PASS.",
    "Pełny fmt FAIL także na bazie. Nowe/zmienione moduły mediów i testy rustfmt PASS.",
    "RSS i latencje dotyczą opisanych harnessów; pełne RSS/idle CPU aplikacji z backendem NOT RUN.",
    "PR #219/#220 nadal OPEN; Android extra cards wymagają podłączenia geometrii po scaleniu A.",
    "Kod JNI/Java, HEIF/AVIF na urządzeniu i natywny Windows NOT RUN. Natywnego kodeka/Rust decode nie można przerwać w dowolnej instrukcji.",
    "Potwierdzono cztery adnotacje GitHub Actions: joby nie wystartowały z powodu budżetu; status FAILURE nie jest wykonanym testem produktu."
  ]
}
```
