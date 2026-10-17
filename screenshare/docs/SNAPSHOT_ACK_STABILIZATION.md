# Snapshot ACK — synchronizacja fixture i deterministyczna regresja

Baza: czyste `integration` **14a5b5a46886976b5ee0e4697225d6ee0758ccfb**.
Zakres PR: wyłącznie test/fixture `backend/stage_b_tests.rs` i dowody.
Nie zmieniono produkcyjnego ACK, reconciliation, deadline ani kontraktów.

## Root cause

Licznik `connections` zwiększa się na serwerze przed wysłaniem `connection.ready`.
Warunek `connections == 1 && !refresh_pending` nie oznacza zakończenia startu
klienta: odświeżenie po authenticated mogło się już zakończyć, a uporządkowana
pętla klienta dopiero miała obsłużyć connected i zlecić następny snapshot.
Również `Command::Refresh` chwilowo ustawia pending=false przed zaplanowaniem
nowszej rewizji. Fixture dodawało rozmowę w tym oknie, więc startowy snapshot
zajmował pierwszą bramkę przygotowaną dla conversation.updated sequence 1.
Kolejna rewizja snapshotu i freshness tickets powodowały dodatkowe GET read-state.
Dwie bramki nie obejmowały już całej pracy; pozostałe GET czekały na domyślnym
zamkniętym read_gate, a test oczekiwał ACK przed ich zwolnieniem.

Nazwana diagnostyka odtworzyła dokładnie checkpoint **ACK 2 after new gate release**:
`reads=4, refresh_pending=true, refresh_revision=5, acks=[]`.
To błąd synchronizacji fixture, nie dowód deadlocku lub utraty sygnału w produkcji.
Produkcja poprawnie nie potwierdzała wciąż niegotowego stanu. Przejrzano
request_refresh, Command::Refresh, State.complete/advance i freshness tickets.
Nie znaleziono podstawy do wcześniejszego ACK ani zmiany kolejności produkcyjnej.

## Poprawka i zachowane asercje

Marker presence sequence 0 przechodzi przez rzeczywisty WS i tę samą uporządkowaną
pętlę co connection.ready. Dopiero zastosowany marker oraz opróżnienie pending
**i** work dopuszczają dodanie rozmowy. Nie ma sleep ani wydłużenia timeoutu.
Sequence 1 uruchamia snapshot/GET 1 z unread 128; sequence 2 uruchamia nowszy GET 2
z unread 4. Zwolnienie starego GET nie może wysłać ACK; dopiero nowszy unread
pozwala ACK 2. Sprawdzana jest też obecność wiadomości, dokładna liczba GET i
rewizja refresh, więc dodatkowe odświeżenie nie przejdzie niezauważone.

Dwa dodatkowe przypadki wykonują tę samą pełną sekwencję: 24 konkurencyjne zadania
Tokio po 4096 yield oraz jawny nowy refresh podczas wstrzymanego snapshotu.
Drugi przypadek kontroluje wszystkie **cztery** GET: stary snapshot, dirty unread,
nowszy snapshot i ponowiony unread po invalidacji ticket. Na każdej bramce ACK
pozostaje pusty, a finał to unread 4 i ACK 2. Nie zmniejszono asercji testu.

## RED / GREEN

| Kontrola | Wynik | Exit |
|---|---|---:|
| Czysta baza, izolowany test | FAIL | 101 |
| Czysta baza, 100 seryjnych uruchomień zachowanego binarium | **50 PASS / 50 FAIL** | 1; pojedyncze FAIL 101 |
| Nazwany checkpoint przed naprawą | FAIL; ACK 2, 4 GET | 101 |
| Trzy przypadki po poprawce | 3 PASS | 0 |
| Standardowy / obciążony / overlapping refresh, po 100 | **300 PASS, 0 FAIL** | 0 |
| Cała aplikacja seryjnie | **104 PASS, 0 FAIL** | 0 |
| Cały Stage B, 3 wątki testowe | **18 PASS, 0 FAIL** | 0 |
| Rustfmt zmienionego pełnego bloku testów | PASS | 0 |
| Windows / fizyczny Android | NOT RUN | — |

18 testów B obejmuje reconnect/replay, resync, nowszy unread po odwróceniu
kolejności HTTP, epoch/logout/account switch, stare ACK-continuations, burst,
limit workerów i command concurrency. 104 testy obejmują także dotychczasowe
regresje sesji. Czyste binarium i źródło bazy mają zapisane SHA-256; powtórzenia
bazowe nie używały pliku zastępowanego podczas kompilacji poprawki.

Próby przygotowawcze zachowano w ZIP: pierwszy runner odziedziczył WORKDIR głównego
checkoutu F (100 prób: 42 PASS / 58 FAIL), a początkowe --name było niepoprawnym
argumentem wrappera (exit 2, bez testów). Te wyniki **nie są** dowodem czystej bazy.
Po korekcie --workdir wykonano osobne powyższe pomiary na rzeczywistym integration.

[Receipts i źródła](evidence/snapshot-ack/TEST_EVIDENCE.json),
[serie GREEN](evidence/snapshot-ack/green-repetitions.json),
[seria RED](evidence/snapshot-ack/clean-repetitions.json),
[surowe logi i helpery](evidence/snapshot-ack/raw-evidence.zip).

## Test Evidence

Wpisy SELF-REPORTED; rzeczywiste child exit codes znajdują się w receipts.
GitHub Actions i natywna akceptacja nie są zastępowane lokalnym PASS.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-clean-integration.json",
      "exit_code": 101,
      "reason": "RED before fixture synchronization; original assertions retained. See checkpoint and repetition logs."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/final-stabilization/repeat.py\", \"/workspace/OrbitChat/work/final-stabilization/baseline-integration-tests\", \"100\", \"integration-14a5b5a\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-clean-100.json",
      "exit_code": 1,
      "reason": "RED before fixture synchronization; original assertions retained. See checkpoint and repetition logs."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--\", \"--exact\", \"--nocapture\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-named-checkpoint.json",
      "exit_code": 101,
      "reason": "RED before fixture synchronization; original assertions retained. See checkpoint and repetition logs."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"backend::stage_b_tests::stage_b_snapshot_ack\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-green-cases.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/final-stabilization/repeat-green.py\", \"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-e8c9fd59ed84f843\", \"100\", \"/workspace/OrbitChat/work/final-stabilization/ack-evidence/green-repetitions.json\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-green-300.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-e8c9fd59ed84f843\", \"--test-threads=1\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-main-serial.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-e8c9fd59ed84f843\", \"backend::stage_b_tests\", \"--test-threads=3\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-b-parallel.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--check\", \"/workspace/OrbitChat/work/final-stabilization/ack-tail.rs\"]",
      "environment": "Linux x86_64 Docker Debian 13; Rust 1.98.0, owned HTTP/WS loopback, no production accounts.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/snapshot-ack/ack-format.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 native platform regression",
      "environment": "No native Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No native Windows runner"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 native platform regression",
      "environment": "Android device/emulator unavailable; shared test fixture only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Android device/emulator unavailable; shared test fixture only"
    }
  ],
  "limitations": [
    "Local process evidence is not hosted CI authority.",
    "No native Windows or physical Android acceptance.",
    "Startup counter results from the initial wrong-checkout runner are excluded from clean-integration evidence."
  ]
}
```
