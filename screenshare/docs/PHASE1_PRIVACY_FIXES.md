# OrbitChat — OC-01 / OC-02, Phase 1

Zakres: klient; bez zmian serwera, kontraktów, wersji produktu, merge i deploymentu.
Audyt: `63d16b479b7b8ea28c0deaacee5c20cf93d6cfaa`.
Pierwsza sprawdzona baza: `20aa874c2b0ad13843ecdc6de69952b919588070`.
Końcowa baza PR: `4de88edb370ada6ba4048d41ae8c90a0a5ce1288` (`integration`, 0.2.29).
W trakcie zadania integration przesunęło się. Sześć zmienianych modułów produkcyjnych
było identycznych między obiema bazami; oba problemy nadal występowały.

## Przyczyny i zmiany

**OC-01.** Slint wywoływał synchroniczny callback logout, lecz adapter zlecał
unieważnienie API i czyszczenie vault dopiero zadaniu asynchronicznemu. Ponadto API
odnawiało wygasły access token przed unieważnieniem lokalnej sesji. UI mogło już
pokazywać wylogowanie, gdy stare operacje i zapisane cookies nadal były dostępne.

- `network/api.rs`: `begin_logout` najpierw anuluje token starej sesji, zabiera jej
  stan i zmienia epoch. Następnie serializuje czyszczenie magazynu za wcześniejszym
  zapisem i sprawdza odczytem, że sesja nie jest dostępna. Zachowuje istniejący
  trwały znacznik wylogowania ProfileVault także przy zablokowanym providerze.
  Błąd braku takiej ochrony jest jawny.
- `PendingLogout` odnawia i odwołuje wyłącznie przechwyconą starą sesję, na
  oddzielnym stanie i magazynie bez trwałego zapisu. Spóźniona odpowiedź nie może
  zapisać starej sesji ani dotknąć nowego konta. Publiczne `logout(all)` nadal
  oczekuje na wynik serwera; adapter UI oczekuje tylko na lokalną granicę.
- `backend.rs`: adapter kończy lokalne wylogowanie przed powrotem do callbacku;
  anuluje także tokeny oczekujących wysyłek. Odwołanie serwerowe działa w tle.
- `login.rs`: `LoginBackend::logout` zwraca wynik lokalny. Callback zachowuje błąd
  magazynu i wyłącza Remember Me przy takim błędzie, zamiast pokazywać sukces.
  Istniejące wiązania Slint pozostają wystarczające.

**OC-02.** Adapter desktop zawsze łączył się z aktywnym mikrofonem; worker startował
niewyciszony i przekazywał PCM przed publikacją. Bieżące `call_muted` było stosowane
dopiero przez timer UI po zainstalowaniu gotowego uchwytu RTC.

- `microphone.rs`: inicjalizacja przygotowuje wstrzymane wejście. Proces capture
  otwiera się dopiero po jawnym unmute. Wyszukiwanie urządzenia jest anulowane przy
  zmianie intencji lub cancel; proces `pactl` ma `kill_on_drop`.
- `rtc.rs`: nowa ścieżka UI publikuje istniejący, wyciszony track przy nadal
  wstrzymanym wejściu. Obecny timer stosuje najnowszą intencję dopiero po instalacji
  uchwytu. Późniejsze unmute ma prawdziwą publikację. Cancel wycisza i zabiera
  track pod wspólną blokadą z przełączaniem raw input. Starsze konstruktory
  zachowują jawne włączenie mikrofonu po bezpiecznej publikacji.
- `backend.rs`: desktop korzysta z nowego konstruktora. Ścieżka natywna Androida
  pozostaje bez zmian. `rtc_synthetic.rs` dopasowuje jedynie argument wewnętrzny;
  ograniczenia usług i danych testowych pozostają aktywne.

## Regresje i przegląd

Przed zmianami produkcyjnymi dodano i uruchomiono deterministyczne reprodukcje:
zablokowany refresh przy logout oraz niedostępne wejście, którego nie wolno otworzyć
przed jawnym unmute. Oba testy zawiodły zgodnie z oczekiwaniem: 73 PASS, 2 FAIL,
5 ignored (exit 101). Pierwsze wcześniejsze uruchomienie z błędnym filtrem wykonało
0 testów i nie jest dowodem reprodukcji.

Dodano także testy: granicy powrotu adaptera, anulowania pending send, restartu po
logout, spóźnionej odpowiedzi po zmianie konta, opóźnionego zapisu vault, providera
pozornie usuwającego dane, wyświetlania błędu i wyłączenia Remember Me w prawdziwym
headless UI, anulowanej inicjalizacji, wyciszonego natywnego track przed publikacją
i późniejszego unmute oraz konkurencji gotowego discovery z mute/cancel.

Jednorazowy niezależny przegląd wskazał oczekiwanie na discovery bez cancel;
potwierdzono je w kodzie i dodano przerwanie oraz test. Nie zgłoszono innych
konkretnych obejść. Istniejące testy Android mute wymagały uzupełnienia atrapy JNI
o brakujące `frame_pixels`; produkcyjny adapter Androida nie został zmieniony.

## Ryzyko i granice weryfikacji

- Lokalny logout nie czeka na HTTP; nadal musi poczekać na rozpoczęty lokalny zapis
  i usunięcie/zabezpieczenie danych. Nieodwołalnie wykonanej już operacji serwera
  nie da się cofnąć anulowaniem klienta. Niepotwierdzone zdalne odwołanie jest błędem.
- Remember Me, odtworzenie po restarcie, rotacja cookies i ponowne logowanie mają
  testy regresyjne. Trwała ochrona ProfileVault może polegać na tombstone, jeżeli
  provider nie pozwala na fizyczne usunięcie sekretu.
- Pierwsze unmute może nastąpić po ticku UI (50 ms). Błąd otwarcia wejścia może być
  teraz zgłoszony przy unmute, a nie podczas łączenia. Wymaga to sprawdzenia na
  rzeczywistych urządzeniach.
- Linux: kompilacja natywna i testy headless/syntetyczne w kontenerze; bez dostępu
  do urządzeń i sesji graficznej hosta. Brak akceptacji prawdziwego PulseAudio,
  PipeWire, mikrofonu, sterowników i zdalnego odbiornika podczas UI connect.
- Windows: brak Windows runnera i sprzętu; nie uruchomiono builda, testów ani
  akceptacji Credential Manager / DirectShow / mikrofonu.
- Android: test atrapy granicy JNI nie zastępuje builda NDK/Gradle, urządzenia,
  uprawnień ani weryfikacji natywnego magazynu sesji. Tych kontroli nie wykonano.

## Wyniki końcowe (Linux, baza 0.2.29)

| Kontrola | Wynik procesu | Zakres |
| --- | --- | --- |
| Rust workspace, biblioteki, binaria i testy, sequential | PASS, exit 0 | 31 zestawów; 304 PASS, 17 ignored; w tym 80 testów biblioteki, 88 aplikacji, Remember Me UI i 2 testy Android JNI |
| Ignorowane testy syntetycznego PCM | PASS, exit 0 | 2 PASS: gain od pierwszych próbek oraz mute / późniejsze unmute |
| Rzeczywisty backend z TTL 60 s | PASS, exit 0 | 1 PASS: wygasły JWT, rotacja cookies, mutacje oraz odwołanie sesji potwierdzone listą sesji |
| Clippy (domyślne linty, bez `-D warnings`) | PASS, exit 0 | Ostrzeżenia pozostają; m.in. istniejący lint liczby argumentów wewnętrznego connect, teraz 9 argumentów |
| rustfmt całego workspace | FAIL, exit 1 | Także czysty HEAD 0.2.29: FAIL, exit 1; nie rozszerzano PR o formatowanie niepowiązanego kodu |

Wcześniejsze nieudane przebiegi są zachowane: brak `frame_pixels` w atrapie JNI
(exit 101, uzupełniono atrapę); brak `SDL_AUDIODRIVER=dummy` w kontenerze (exit 101,
ustawiono sterowniki SDL dummy); równoległy przebieg 0.2.29 (exit 101, jeden niezmieniony
test odtwarzania wymagał >3 klatek w krótkim oknie, przeszedł sekwencyjnie).
Przebieg podczas aktualizacji bazy przerwano (exit 130), nie jest PASS.
Nie pomijano testów ani nie zmieniano ich asercji w celu uzyskania zaliczenia.
Finalny zestaw obejmuje standardowe cele Rust; pełnego `--all-targets` z testami
przykładów preview nie zaliczono na 0.2.29. Istniejące testy GPU, urządzeń,
restartu backendu i pozostałe wymagające specjalnych fixture są nadal ignored.

Wszystkie polecenia uruchamiano przez istniejący `scripts/headless-checks.py` z
trwałym cache. `scripts/task-report.py` wygenerował zestawienie z receiptów,
zachowujące wcześniejsze FAIL. Test backendowy uruchomił bezpośrednio binarium
zbudowane przez końcowe Cargo 0.2.29 (hash w poleceniu); równoważna reprodukcja:
`cargo test --locked --features synthetic-media-tests --test backend-live expired_access_mutations_and_logout -- --ignored --exact --nocapture`
w katalogu `screenshare`, z tymi samymi zmiennymi fixture. API, PostgreSQL, Redis,
MinIO i LiveKit korzystały z własnych kontenerów; bez usług produkcyjnych.

**Status: obie poprawki zaimplementowane; pierwotne regresje nie odtwarzają się
w wykonanych testach Linux. Pełna weryfikacja ma status `blocked`: rustfmt nie
przechodzi także na bazie, a testów natywnych Windows/Android i fizycznego audio
nie wykonano. Nie deklarujemy pełnego „naprawione i zweryfikowane” na wszystkich
platformach.** Nie wykonano merge, wydania ani deploymentu.

## P2 — osobny limit odwołań (review 4298012921)

Potwierdzono na HEAD PR `ec8db03dd527142bf82cf227d1e56eca29b33ea2`:
`begin_logout` klonowało `requests` razem z aktywnym klientem. Sześć zatrzymanych
refreshy zajmowało wszystkie sześć slotów, mimo wylogowania. Końcowe POST
`auth/logout` / `auth/logout-all` dodatkowo omijały limit.

Zmiana wyłącznie w `network/api.rs`: nowa współdzielona pula `revocation_requests`
ma dwa sloty, zachowywane przez klony i kolejne cykle logout/login. Odłączony klient
kieruje do niej `requests`; refresh korzysta z istniejącej obsługi transportu,
a końcowy POST jawnie pobiera ten sam permit. Aktywna pula pozostaje przy sześciu
slotach. Limit dwóch dotyczy łącznie równoczesnych żądań HTTP odwołań, nie każdego
logout osobno; pozostałe odwołania oczekują poza pulą użytkownika. Nie zmieniono
izolacji credentials, epoch, cancellation, persistence ani kodu mikrofonu.

Dwa nowe deterministyczne testy uruchamiają po sześć odwołań i blokują odpowiedzi
refresh albo logout/logout-all na lokalnym serwerze Axum. Bariery/pierwsze poll
zapewniają osiągnięcie badanej granicy bez sleep. Przed zwolnieniem odpowiedzi nowe
konto musi zalogować się i wykonać zwykłe API. Sprawdzane są: maksymalnie dwa
równoczesne żądania tła, wspólna pula między cyklami, zwrot permitów oraz niezmienione
token, epoch, cancellation i zapis nowej sesji po zakończeniu starych odwołań.

Wyniki tej poprawki: RED 2 FAIL (exit 101), GREEN 2 PASS; końcowy workspace
31 zestawów, **306 PASS, 17 ignored, exit 0**, obejmujący regresje OC-01/OC-02;
osobno syntetyczne PCM **2 PASS, exit 0**; Clippy **exit 0 z ostrzeżeniami**
(domyślna polityka, bez `-D warnings`). Rustfmt nowego bloku testów i
`git diff --check`: PASS. Pełnego formatowania repozytorium nie ponawiano;
wcześniejszy FAIL także na bazie pozostaje ograniczeniem PR.

Ponowny niezależny przegląd diffu P2 nie wykazał konkretnego pozostałego obejścia
ani regresji. Windows, natywnego Androida i sprzętowego audio nie uruchomiono;
nowe testy używają lokalnego kontrolowanego HTTP. Rzeczywistego backendu FastAPI
nie uruchamiano ponownie w tej iteracji (wcześniejszy wynik Phase 1 nie jest nowym
PASS dla P2). Bez merge i deploymentu.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib -- --nocapture",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local-process receipt: phase1-red.json (task delivery archive)",
      "reason": "Oczekiwany RED przed poprawkami: oba nowe regresyjne testy zawiodły."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 -e SDL_AUDIODRIVER=dummy -e SDL_VIDEODRIVER=dummy orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --no-fail-fast --features synthetic-media-tests -- --test-threads=1",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: integration029-rust-serial.json (task delivery archive)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --features synthetic-media-tests microphone::tests -- --ignored --nocapture --test-threads=1",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: integration029-microphone-pcm.json (task delivery archive)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e SCREENSHARE_TEST_DISPOSABLE=1 -e SCREENSHARE_TEST_SHORT_TTL=1 -e SCREENSHARE_TEST_API=http://127.0.0.1:8000/api/v1/ -e SCREENSHARE_TEST_STORAGE_ORIGIN=http://127.0.0.1:9000/ -e SCREENSHARE_TEST_MEDIA_ORIGIN=ws://127.0.0.1:7880/ orbitchat-phase1-checks /review/phase1-cache/target/debug/deps/backend_live-c49028aa3cf46d40 --ignored --exact expired_access_mutations_and_logout --nocapture",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: integration029-backend-expiry.json (task delivery archive)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo clippy --offline --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: integration029-clippy.json (task delivery archive)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-phase1-checks cargo fmt --manifest-path screenshare/Cargo.toml --all -- --check",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local-process receipt: integration029-format.json (task delivery archive)",
      "reason": "Formatowanie niezgodne także na czystej bazie; zakres PR nie obejmuje porządkowania repozytorium."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-phase1-checks cargo fmt --manifest-path /review/phase1-baseline029/screenshare/Cargo.toml --all -- --check",
      "environment": "Docker Debian 12 x86_64; Rust 1.98.0; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local-process receipt: baseline029-format.json (task delivery archive)",
      "reason": "Czysty integration 4de88ed: istniejące różnice rustfmt."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: cargo test --workspace --lib --bins --tests --features synthetic-media-tests; native microphone and credential-store acceptance",
      "environment": "Not available in this Linux environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Brak Windows runnera i sprzętu."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: Android NDK/Gradle build and device microphone/session-store acceptance",
      "environment": "Not available in this Linux environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Brak urządzenia, SDK/NDK oraz akceptacji natywnych adapterów Androida; testy atrapy JNI wykonano na Linux."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --features synthetic-media-tests blocked_background_ -- --nocapture --test-threads=1",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-red.json",
      "reason": "Oczekiwany RED na ec8db03 przed zmianą produkcyjną: dwa nowe testy potwierdziły współdzielenie/obejście budżetu."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --features synthetic-media-tests blocked_background_ -- --nocapture --test-threads=1",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 -e SDL_AUDIODRIVER=dummy -e SDL_VIDEODRIVER=dummy orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --no-fail-fast --features synthetic-media-tests -- --test-threads=1",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --features synthetic-media-tests microphone::tests -- --ignored --nocapture --test-threads=1",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-pcm.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_BUILD_JOBS=4 orbitchat-phase1-checks cargo clippy --offline --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --features synthetic-media-tests",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-clippy.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-phase1-checks rustfmt --edition 2021 --check /review/p2-budget-evidence/new-tests.rs",
      "environment": "Docker Debian 12 x86_64, Rust 1.98.0, DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local-process receipt: p2-test-format.json"
    }
  ],
  "limitations": [
    "Full cross-platform/device verification remains blocked; see platform limits above.",
    "rustfmt fails on candidate and unchanged integration base; Clippy ran with default warning policy.",
    "Preview example tests on final base and remaining explicitly gated GPU/device/service suites were not run.",
    "Reports are self-reported; local-process receipts do not establish hosted CI authority.",
    "P2 follow-up: Linux tests and default-policy Clippy executed; native Windows/Android and physical audio not run; prior global rustfmt failure remains."
  ]
}
```
