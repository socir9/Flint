# Etap A — załączniki Androida (OC-04 i OC-07)

Data: 2026-10-16. Baza: aktualne `integration` `36c8fce`, ponownie pobrane przed publikacją. Gałąź: `fix/android-attachments-stage-a`.

OC-04 i OC-07: **FIXED w zakresie implementacji, zweryfikowane headless**. Natywna akceptacja Androida i Windows pozostaje **NOT RUN**. Ten raport nie deklaruje sukcesu platformowego na podstawie zastępczego SAF.

## Przyczyna i zakres

OC-04: `mobile_downloads::save` kończył działanie przy pustej ścieżce. PDF/ZIP nie mają automatycznego podglądu, więc nigdy nie rozpoczynały authenticated fetch. Teraz zapis zgłasza jawną intencję i uruchamia istniejący indeksowany download. Do SAF trafia dopiero ścieżka opublikowana przez Hub po weryfikacji długości i SHA-256.

Zapis zgłoszony podczas trwającego podglądu też wcześniej ginął. Wspólny adapter rozróżnia teraz preload, preview i save, według rozmowy, wiadomości i indeksu; preload nie nadpisuje jawnej intencji. Istniejące przejście AttachmentReady obsługuje dokończenie pobierania, a zapis/anulowanie/błędy zachowują możliwość retry. Zakończenie transferu w innej rozmowie nie otwiera tam SAF; plik pozostaje dostępny po powrocie.

OC-07: model posiadał `extra-attachments`, ale mobilny MessageRow go nie renderował. Dodatkowe karty obsługują każdy indeks, zwykłe pliki, pobieranie mediów, podgląd oraz inline audio/video. Wysokość listy i pozycja potwierdzenia wiadomości uwzględniają wszystkie karty. Pierwszy zwykły plik można pobrać również dotknięciem karty. Callbacki przechodzą przez MessageRow → ChatPanel → AppWindow.

Nie zmieniono backendu, kontraktów, wersji, podpisów, logowania ani RTC. PR #218 jest scalony w bazie (`ec8db03`, `ccc7b29`); OC-01/OC-02 uwzględniono tylko w regresjach. Historię `63d16b4..36c8fce` i bieżące ścieżki sprawdzono przed implementacją; nie opierano zmian na starych numerach linii.

## RED i GREEN

- OC-04: `oc04-red-path-fixed` — oczekiwane żądania indeksów 0 i 3, rzeczywista lista pusta. `oc04-green` — PASS.
- OC-07: `oc07-red` — identyczny zakres przewijania [0, 0, 0] dla 0/1/10 plików. `oc07-green-layout-fixed` i test dotykowy `oc07-touch` — PASS.
- Intencja zapisu: `oc04-intent-red-location` — pierwsze zapisy, anulowanie i retry przechodzą, ale Save indeksu 9 po Preview kończy się timeoutem. `oc04-intent-green` — PASS po rozdzieleniu intencji.
- Końcowy E2E: produkcyjne callbacki mobilnego zapisu → Hub → lokalny HTTP z wymaganym Bearer → produkcyjna weryfikacja → zastępczy SAF. Kontrolowana bramka zatrzymuje pobieranie; przed weryfikacją nie ma zapisu. Sprawdzono PDF i indeksowane ZIP, błędny hash i rozmiar, retry po każdym błędzie, anulowanie pobierania i SAF, błąd SAF, przełączenie rozmowy oraz unieważnienie epoch. PASS.
- Test rzeczywistego mobilnego UI obejmuje 0/1/10 załączników, dotyk wszystkich indeksów 0–9, osobne preview/save dla obrazów/wideo/audio, otwarcie pobranego obrazu i odrzucenie nieistniejących indeksów/wiadomości. PASS.

## Wyniki kontroli i ograniczenia

Cały zestaw Rust: **307 PASS, 17 ignored, exit 0**. Osobne testy mobilnego UI: **2 PASS**. Istniejący headless przegląd ekranów/nawigacji na telefonie, w orientacji poziomej i na tablecie: **PASS**. Końcowy Clippy: **exit 0, z ostrzeżeniami w istniejącym kodzie**. Końcowy E2E po korekcie uchwytu testowego serwera: **PASS**. `git diff --check`: **PASS**.

Nowe pliki Rust i `mobile_downloads.rs`: `rustfmt --check` **PASS**. Pełne `cargo fmt --check`: **FAIL**. Niezależne `rustfmt --check` dla niezmodyfikowanych main.rs/backend.rs/chat.rs z `integration` również **FAIL**. Nie przeformatowano niepowiązanych fragmentów. Logi porównania zachowano w archiwum.

Historia zachowuje także nieudane przygotowanie testu (zła ścieżka, brak md-5 offline, brak display_name w fixture), przejściową pętlę layoutu i błąd Clippy `async_yields_async` w nowym teście. Wszystkie usunięto; żadnego testu ani zabezpieczenia nie wyłączono. Próba diff-check w kontenerze nie wystartowała z powodu braku git (127); kontrola w workspace przeszła. Szczegółowe przyczyny są przy wpisach FAIL w Test Evidence. Pierwsza walidacja draftu opisu PR odrzuciła etykietę platformy Android; schemat dopuszcza Windows/Linux/Other, dlatego Android ma Other z jawnym opisem środowiska. Końcowy walidator struktury opisu PR: exit 0.

Windows: **NOT RUN** — brak natywnego runnera. Android APK/JNI/Java/SAF: **NOT RUN** — brak SDK/NDK i urządzenia/emulatora. Faktyczne kodeki i fizyczne media pozostają poza tym etapem. Domyślnie ignorowane testy usług/sprzętu/instalatorów nie są PASS. Nie użyto produkcyjnych kont, credentials ani backendu.

Potencjalne regresje: wysokość długich wiadomości przy dynamicznych miniaturach; natywne zachowanie SAF przy zmianie Activity; renderowanie i kompilacja na Windows. Headless potwierdza indeksy, przewijanie oraz zachowanie wspólnego adaptera, ale nie zastępuje tych prób. Znany zakres cache/dekodera (OC-05/OC-14) jest odłożony do C; nie deklaruje się poprawy pamięci ani szybkości.

## Stan OC-03–OC-15

FIXED oznacza powyższy zakres testów i jawne ograniczenia, nie certyfikację platformową. Pozostałych findingów nie rewalidowano w etapie A.

| ID | Priorytet | Status | Testy | PR | Pozostałe ryzyko |
|---|---|---|---|---|---|
| OC-03 | P1 | NOT STARTED | NOT RUN | — | Do ponownej walidacji w B |
| OC-04 | P1 | FIXED | RED/GREEN, E2E HTTP + fake SAF | ten PR | Natywny Android/SAF NOT RUN |
| OC-05 | P1 | NOT STARTED | NOT RUN | — | Budżet pamięci i pomiary w C |
| OC-06 | P2 | NOT STARTED | NOT RUN | — | Uprawnienia i lifecycle w E |
| OC-07 | P2 | FIXED | 0/1/10, dotyk indeksów i mediów | ten PR | Urządzenie Android NOT RUN |
| OC-08 | P2 | NOT STARTED | NOT RUN | — | Do ponownej walidacji w D |
| OC-09 | P2 | NOT STARTED | NOT RUN | — | Generacje Kotlin/JNI w D |
| OC-10 | P2 | NOT STARTED | NOT RUN | — | Transmitowany PCM i gain w D |
| OC-11 | P2 | NOT STARTED | NOT RUN | — | Deadline complete w F |
| OC-12 | P2 | NOT STARTED | NOT RUN | — | Realtime i REST w B |
| OC-13 | P2 | NOT STARTED | NOT RUN | — | Własność importów w F |
| OC-14 | P2 | NOT STARTED | NOT RUN | — | Procesy dekodera w C |
| OC-15 | P3 | NOT STARTED | NOT RUN | — | Hierarchia Back w F |

## Kontynuacja

Następny etap B: OC-03 + OC-12. Zacząć od ponownego pobrania integration i testów zatrzymanego uploadu oraz powolnego REST przy kolejnych zdarzeniach WebSocket w `screenshare/src/backend.rs` i `src/network`. Osobny PR; nie zakładać merge A. Zmiany A obejmują w backend.rs tylko podłączenie testu i dostęp do fixture, a w chat.rs intencje załączników — uwzględnić te miejsca przy integracji.

C: ograniczenia cache i procesów w `src/media.rs` i `android/src/mobile_media.rs`, z pomiarami dla 100/500 obrazów. D: `android/src/rtc.rs` i natywne mostki `android/platform`, testy generacji capture i transmitowanego gain. E: Android manifest/foreground service/lifecycle mikrofonu. F: deadline complete w `src/network/file_transfer.rs`, własność importów oraz nawigacja Back. OC-13 nie był potrzebny do refaktoru A i pozostaje w F. Każdy etap wymaga własnego RED/GREEN i PR. Optymalizacje wydajności dopiero po naprawach funkcjonalnych, z pomiarami przed/po.

## Pomiary poleceń

Dane wygenerowano przez `scripts/task-report.py` z receipts `headless-checks.py`. Czasy są czasami procesów (mogą zawierać oczekiwanie na lock Cargo), nie benchmarkiem aplikacji. Czas poza pomiarami obejmuje analizę, edycję i operacje bez recorderów; nie jest czasem bezczynności.

| Krok | Sekundy procesu | Wynik |
|---|---:|---|
| `stage-a-rust-regressions` | 184.756 | PASS |
| `stage-a-mobile-regressions` | 116.123 | PASS |
| `stage-a-clippy` | 107.324 | FAIL |
| `oc04-intent-red-online` | 93.938 | FAIL |
| `oc04-red` | 74.175 | FAIL |
| `oc07-green-layout-fixed` | 53.099 | PASS |
| `oc04-intent-green` | 36.203 | PASS |
| `oc04-intent-red-location` | 35.580 | FAIL |
| `oc04-intent-red-fixture-fixed` | 34.678 | FAIL |
| `stage-a-end-to-end-final` | 31.017 | PASS |
| `stage-a-end-to-end` | 30.515 | PASS |
| `oc04-green` | 22.146 | PASS |
| `oc07-touch` | 21.748 | PASS |
| `oc07-red` | 21.685 | FAIL |
| `oc04-red-path-fixed` | 21.493 | FAIL |
| `stage-a-clippy-final` | 19.435 | PASS |
| `stage-a-fmt-workspace` | 1.921 | FAIL |
| `oc07-green` | 1.568 | FAIL |
| `stage-a-mobile-layout` | 1.168 | PASS |
| `stage-a-fmt-base` | 0.360 | FAIL |
| `stage-a-fmt-shared` | 0.329 | FAIL |
| `oc04-intent-red` | 0.064 | FAIL |
| `stage-a-pr-format` | 0.032 | PASS |
| `stage-a-fmt-new-final` | 0.032 | PASS |
| `stage-a-fmt-new` | 0.032 | PASS |
| `stage-a-diff-check-host` | 0.016 | PASS |
| `stage-a-diff-check` | 0.000 | FAIL |

Oryginalne receipts JSON, ich pomiary timing, dwa raporty Cargo timing HTML oraz logi formatowania zachowano bez zmian w [archiwum dowodów](evidence/android-attachments-stage-a/raw-check-artifacts.zip). Nazwy plików z Test Evidence i receipts wskazują pliki wewnątrz archiwum. Receipts dokumentują exit procesu, nie stanowią maszynowej atestacji GitHub CI. Raport zachowuje wszystkie wcześniejsze FAIL.

## Test Evidence

Polecenia zapisano jako dokładne argv procesu uruchomionego we wskazanym środowisku. Uruchomienia Cargo realizowano przez `docker exec orbitchat-stage-a-checks python3 screenshare/scripts/headless-checks.py --evidence-dir screenshare/docs/evidence/android-attachments-stage-a <krok> <argv>`; domyślny cache `/workspace/.orbitchat-integration/cargo-target`, profil test/dev, bez release/LTO. Wersja bazowa do porównania rustfmt została wyeksportowana z git do work/stage-a-format/base.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"attachment_downloads\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-intent-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-intent-red-fixture-fixed.json",
      "reason": "Oczekiwany RED: zapis po trwającym podglądzie nie dochodzi do granicy SAF."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-intent-red-location.json",
      "reason": "Oczekiwany RED z lokalizacją: timeout wyłącznie przy zapisie indeksu 9 po podglądzie; wcześniejsze zapisy i retry przeszły."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-intent-red-online.json",
      "reason": "Błąd fixture: brak wymaganego display_name w odpowiedzi syntetycznego users/me; poprawiony."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-intent-red.json",
      "reason": "Brak md-5 w cache offline; zależność pobrano z zachowaniem Cargo.lock."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"attachment_downloads\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-red-path-fixed.json",
      "reason": "Oczekiwany RED OC-04: brak żądań pobierania; oczekiwano indeksów 0 i 3."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"attachment_downloads\", \"--timings\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc04-red.json",
      "reason": "Błąd przygotowania testu: błędna względna ścieżka modułu; poprawiona przed właściwym RED."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc07-green-layout-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc07-green.json",
      "reason": "Przejściowy błąd implementacji: pętla wiązania wysokości Slint; usunięta przez jawne preferred-height."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"attachment_rows\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc07-red.json",
      "reason": "Oczekiwany RED OC-07: zakres przewijania dla 0/1/10 załączników wynosił [0, 0, 0]."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"attachment_rows\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — oc07-touch.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-clippy-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-clippy.json",
      "reason": "Nowy test zwracał awaitable JoinHandle z async (async_yields_async); poprawiono na AbortHandle bez wyłączania lintu."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/usr/local/bin/git\", \"diff\", \"--check\"]",
      "environment": "Linux workspace; git diff, bez kompilacji",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-diff-check-host.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-diff-check.json",
      "reason": "Brak git w obrazie testowym (exit 127); to samo sprawdzenie wykonano poprawnie w hoście workspace."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"android_attachment_save_flow\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-end-to-end-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"android_attachment_save_flow\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-end-to-end.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"work/stage-a-format/base/main.rs\", \"work/stage-a-format/base/backend.rs\", \"work/stage-a-format/base/chat.rs\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-fmt-base.json",
      "reason": "Istniejące różnice formatowania main.rs/backend.rs/chat.rs pobranych bez zmian z integration 36c8fce."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/android/src/mobile_downloads.rs\", \"screenshare/android/preview/tests/attachment_downloads.rs\", \"screenshare/android/preview/tests/attachment_rows.rs\", \"screenshare/src/backend/android_attachment_tests.rs\", \"screenshare/tests/support/android_save_boundary.rs\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-fmt-new-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/android/src/mobile_downloads.rs\", \"screenshare/android/preview/tests/attachment_downloads.rs\", \"screenshare/android/preview/tests/attachment_rows.rs\", \"screenshare/src/backend/android_attachment_tests.rs\", \"screenshare/tests/support/android_save_boundary.rs\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-fmt-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/main.rs\", \"screenshare/src/backend.rs\", \"screenshare/src/chat.rs\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-fmt-shared.json",
      "reason": "Wspólne pliki nadal zawierają istniejące różnice formatowania; nie przeformatowano niepowiązanych fragmentów."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-fmt-workspace.json",
      "reason": "Pełne cargo fmt --check zgłasza istniejące różnice repozytorium; nowe pliki i mobile_downloads.rs sprawdzono osobno."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/.orbitchat-integration/cargo-target/debug/flint-mobile-layout-check\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-mobile-layout.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-mobile-regressions.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/.orbitchat-setup/tools/node-v22.23.1-linux-x64/bin/node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"work/stage-a-pr-event.json\"]",
      "environment": "Linux workspace; Node 22.23.1, walidacja struktury opisu PR",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-pr-format.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0; DISABLE_TELEMETRY=1; wyłącznie headless i własne dane",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/android-attachments-stage-a/raw-check-artifacts.zip — stage-a-rust-regressions.json"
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
      "reason": "Nie wykonano kompilacji ani uruchomienia na Windows."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "bash screenshare/android/scripts/build-apk.sh i test SAF na urządzeniu/emulatorze: PDF/ZIP, 0/1/10 załączników, preview/save, cancel/retry, zmiana konta",
      "environment": "Android: brak SDK/NDK oraz urządzenia/emulatora",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Testy Rust i UI Slint na Linux nie zastępują natywnej akceptacji Androida."
    }
  ],
  "limitations": [
    "Windows: NOT RUN. Android APK, JNI/Java/SAF na urządzeniu lub emulatorze: NOT RUN — brak SDK/NDK i urządzenia.",
    "307 testów Rust PASS; 17 domyślnie ignored zachowano. Izolowany prawdziwy FastAPI/MinIO/SFU, GPU, fizyczne media i instalatory wymagające dodatkowego środowiska nie były uruchamiane.",
    "Pełny zestaw Rust przeszedł przed wyłącznie formatowaniem dwóch nowych fragmentów chat.rs i zmianą uchwytu serwera w teście na AbortHandle; po tej zmianie test E2E oraz Clippy ponownie PASS.",
    "Test E2E używa produkcyjnych callbacków zapisu Androida, Hub, klienta HTTP, weryfikatora i pętli chat; UI tego testu jest desktopowe, a SAF zastąpiono granicą testową. Osobne testy kompilują i dotykają rzeczywistego UI Androida.",
    "Nie uruchamiano usług produkcyjnych, widocznego GUI ani urządzeń hosta. Brak pomiarów wydajności aplikacji; czasy poleceń nie są benchmarkiem.",
    "Wyniki lokalne, bez autorytetu CI. Stan GitHub Actions należy odczytać z PR; niewystartowane zadanie nie jest PASS ani wykonanym testem.",
    "OC-03, OC-05, OC-06, OC-08–OC-15 nie były naprawiane ani ponownie audytowane w etapie A."
  ]
}
```
