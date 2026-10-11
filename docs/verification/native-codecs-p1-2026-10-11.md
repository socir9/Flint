# OrbitChat — kodeki i P1, 2026-10-11

**Status: implementacja do przeglądu, zadanie nie spełnia jeszcze wszystkich warunków ukończenia.**
Branch `feat/native-codecs-p1` pochodzi z pobranego `origin/integration`
`c27b8a6fda56c1543afe63fef55d37497689f862`. Początkowy working tree był czysty.
Nie wykonano resetu, force-push, operacji na produkcyjnej bazie ani wydania.

## Zmiany architektoniczne

### A — media

`video_policy` przechowuje typowany kodek i buduje właściwe SDK
`TrackPublishOptions.video_codec`, `video_encoder=Auto` i `video_encoding`.
Nie modyfikuje tekstu SDP. UI wychodzącego wideo zawiera H.264, HEVC, AV1;
stare `vp9` przechodzi na H.264. VP9 pozostaje w możliwościach odbiorczych.

Wersje pozostają przypięte: LiveKit Rust 0.9.3, libwebrtc 0.3.50,
webrtc-sys 0.3.48. SDK udostępnia H265 oraz backendy Auto/Software/Hardware/
NVENC/VAAPI/VideoToolbox/PreEncoded, ale ich rzeczywista dostępność zależy od
zbudowanego libwebrtc, sterownika i platformy. Testowany runtime zgłasza:

| Kodek | Nadawanie | Odbiór | Dowód |
|---|---|---|---|
| H.264 | Tak | Tak | RTP `video/h264`, OpenH264, dekoder FFmpeg |
| AV1 | Tak | Tak | RTP `video/av1`, libaom, dekoder dav1d |
| HEVC | Niedostępne tutaj | Niedostępne tutaj | Sender/receiver capabilities: false |

Dostępne backendy testowego runtime: Auto, Software, PreEncoded. **Wykonane
transmisje używały CPU. Nie potwierdzono AMF, QSV ani VAAPI na GPU.** Obecna
fabryka SDK nie zapewnia natywnej ścieżki AMF/QSV na docelowym Windows przez samo
ustawienie `Auto`; dopisanie opcji albo znalezienie enkodera w FFmpeg tego nie
naprawia. Pełna realizacja HEVC i akceleracji AMD/Intel wymaga dalszej pracy nad
fabryką/runtime i testów na tych urządzeniach. Aktualizacja samej wersji SDK nie
jest wykazanym rozwiązaniem. Nie dodano oddzielnego transportu medialnego.

Preflight przecina możliwości lokalnego sendera z deklaracjami decoderów
obecnych odbiorców. Opcjonalne `video_receive_codecs` w `/media/token` umieszcza
je w podpisanych atrybutach uczestnika, bez rozszerzenia uprawnień. Potrzeba tej
addytywnej zmiany jest opisana w [kontrakcie](../coordination/client-contract-requests.md).
Stary backend może odrzucić pole; klient ponawia wtedy stary format żądania.
Bez deklaracji zaawansowany kodek wymaga aktualizacji odbiorcy/serwera; jawne
H.264 nadal korzysta ze zwykłej negocjacji SDP.

Jeżeli żądany kodek nie jest wspólny, klient wybiera H.264 tylko przy wspólnej
obsłudze i pokazuje przyczynę fallbacku. Brak wspólnego kodeka odrzuca start.
Statystyki RTP weryfikują faktyczny kodek. Rozbieżność, brak postępu kodowania
przez 10 s albo brak możliwości weryfikacji zatrzymują capture. Nie oznaczają
żądanej transmisji jako udanej. **Ponowna publikacja H.264 po awarii aktywnego
enkodera oraz renegocjacja po dołączeniu nowego niezgodnego odbiorcy pozostają do
implementacji/testów.** Obecny bezpieczny fallback jest wykonywany na preflight.

`max_bitrate` jest sufitem, a nie gwarantowanym bitrate. Automatic (`0`) wybiera
limit z presetów SDK dla rozdzielczości/kodeka oraz FPS, w zakresie 2–40 Mbps;
pozostawia congestion control WebRTC. Ręczne limity 2/4/6/8/12/20/40 Mbps są
zachowane. Docelowy bitrate w diagnostyce pochodzi z RTCStats, rzeczywisty z
różnicy liczników bajtów i czasu; brak wartości jest oznaczany `—`.

`media_stats` obsługuje sender i receiver osobno: kodek, nazwa implementacji,
bitrate, lokalny capture/encode/decode FPS, straty, jitter, RTT kiedy dostępne,
rozdzielczość, odrzucone klatki oraz fallback. SDK nie odróżnia nieobecnego pola
hardware od domyślnego false, więc false nie służy jako dowód. Pole
power-efficient także nie jest deklarowane jako dowód konkretnego GPU.
Nie jest to pomiar opóźnienia od ekranu nadawcy do ekranu odbiorcy.

Pipeline pozostaje FFmpeg raw YUV420 → I420 → WebRTC → LiveKit. Zachowuje trzy
kopie płaszczyzn potrzebne obecnemu API. Lokalne RGBA preview jest ograniczone do
640 px szerokości i 20 FPS; klatki do sieci zachowują wybraną rozdzielczość/FPS.
Eksperyment 1080p: 120 pełnych konwersji RGBA zajęło 61,737 ms, 20 przeskalowanych
preview 15,743 ms. To mikrobenchmark, nie pomiar całej rozmowy.

### B — urządzenia i capture

Mikrofony są enumerowane przez ten sam `PlatformAudio`/ADM co rozmowa (WASAPI na
Windows, PulseAudio/ALSA na Linux). Zapisany GUID trafia do nagrywania i jest
sprawdzany podczas rozmowy co 2 s. Utrata urządzenia używa domyślnej/indeks-0
ścieżki SDK, zachowując preferencję dla powrotu urządzenia. Hot-swap zatrzymuje i
uruchamia nagrywanie; mute pozostaje na tracku. Przy błędzie zatrzymania ADM
publikowany track jest mimo to wyciszony; przy błędzie startu pozostaje wyciszony.
Test poziomu korzysta z rzeczywistych próbek PCM SDK i kończy się także przy
rozpoczęciu rozmowy. Testy fizycznych urządzeń pozostają NOT RUN.

Monitor jest rozwiązywany ze współrzędnych XRandR lub Windows Screen, a cały
pulpit z unii ekranów; ujemne położenia mają test. Okna X11 używają `wmctrl` oraz
numerycznego `window_id`. Windows enumeruje główne okna procesów i rozwiązuje
wybrany handle do jednoznacznego tytułu gdigrab przy starcie; niejednoznaczny
lub zniknięty tytuł jest odrzucany. Windows nie został tutaj skompilowany ani
uruchomiony. Okna pomocnicze bez głównego handle nie są enumerowane.

Zmiana/utrata geometrii monitora zatrzymuje udostępnianie i wymaga odświeżenia
źródeł oraz ponownego startu. FFmpeg EOF kończy utracone źródło. Zatrzymanie
czeka na kill/wait procesu przed unpublish; test sprawdza zniknięcie jego PID.
Podgląd źródeł przed wyborem nie został dodany. Rozmiary spoza obsługiwanych
160×90–3840×2160 (parzystych) używają istniejącego fallbacku 1280×720; dotyczy to
również bardzo szerokiego pulpitu w trybie Original.

Dźwięk systemowy i Wayland portal pozostają jawnie niedostępne. Nie uruchamiano
host capture ani nie obchodzono zgód. Regulatory gain bez podłączenia do ADM są
wyłączone z opisem; Opus bitrate jest rzeczywiście przekazywany przy następnej
rozmowie. Nie potwierdzono gorącej zmiany bitrate ani poziomu sprzętowego.

### C — czat

Klient pobiera `next_cursor` po 100 wiadomości, blokuje równoległy request strony,
weryfikuje scope i epoch konta, usuwa duplikaty oraz respektuje edycje/tombstones.
Przewinięcie do góry i przycisk pobierają starszą stronę; zmiana wysokości
zachowuje kotwicę. Widok konwersacji ma limit 500 wiadomości. Starszy widok nie
jest wypierany przez nowe realtime; przycisk powrotu pobiera kanoniczny latest.
Wypełnienie bieżącego widoku powoduje odświeżenie latest i nieprzezroczystego
kursora. Duże snapshoty, mapy tożsamości oraz prywatne pliki cache poza zachowanym
widokiem są zwalniane po zastosowaniu kolejki zdarzeń. Minimalne tombstones są
zachowywane do końca sesji, żeby opóźnione zdarzenia nie przywracały usunięć;
ich długotrwały wzrost pozostaje ograniczeniem do dalszego sprawdzenia.

Reakcje korzystają z istniejącego POST/DELETE i kanonicznego GET. UI pokazuje
licznik i własną reakcję. Realtime konsumuje snapshoty `reaction.added/removed`;
`reactions_revision` chroni przed przywróceniem usuniętej reakcji przez stary event.
Reconnect korzysta z kanonicznego odświeżenia.

Wiadomość zawiera do 10 plików, z osobną listą u odbiorcy i indeksem pobierania.
Wysyłanie zachowuje nonce i indywidualne próby uploadów przy częściowej awarii;
cancel nie wysyła wiadomości po anulowaniu, a retry zachowuje zakończone etapy.
UI pokazuje koaleskowany postęp upload/download i anuluje transfery konwersacji.
Pobieranie pozostaje autoryzowane i weryfikuje rozmiar/SHA256; konto i scope są
sprawdzane także po operacji. Zakończone, niepodłączone uploady podlegają
istniejącej retencji backendu. Pełna akceptacja wielu uploadów z MinIO i dwóch
GUI klientów jest NOT RUN.

### D — dystrybucja

PKGBUILD zachowuje `orbitchat-rust` i dodaje zależności potrzebne rzeczywistemu
runtime: dbus (potwierdzone przez ldd), alsa-lib/libpulse, xorg-xrandr i wmctrl.
Sprawdzono składnię oraz testy istniejącego packagera. Mechanizm podpisów,
SHA256, floor wersji i updater nie został zmieniony. Istniejące testy rollbacku,
własności pakietów, blokad i odzyskiwania przechodzą. Nie utożsamia się ich z
rzeczywistym `pacman -U`: zaufany lokalny obraz Arch przypięty w Dockerfile.arch
nie jest dostępny tutaj, więc build/install/update/remove/start na Arch są NOT RUN.
Nie podpisano ani nie opublikowano produkcyjnego wydania.

## Pomiary i ograniczenia

Izolowane kontenery Debian trixie x86_64, Rust 1.99.0, Clang/LLD 21; dwa klienty
Linux, lokalny LiveKit przypięty jak compose.test.yaml. Brak /dev/dri i Windows.

| Tor / wejście | Zmierzony encode FPS | Zmierzony bitrate | RTT/jitter | Interpretacja |
|---|---|---|---|---|
| I420 jednolity obraz, H.264 1080p/120 | 78–93 w końcowym powtórzeniu | 2,97–3,10 Mbps | 1 ms / 4,96–5,93 ms | CPU OpenH264; poniżej celu |
| I420 jednolity obraz, AV1 1080p/60 | 60 | 0,066–0,070 Mbps | 1 ms / 0,49–1,07 ms | łatwa treść, nie benchmark pulpitu |
| I420 jednolity obraz, AV1 1080p/120 | 117,7–119,9 | 0,133–0,137 Mbps | 1 ms / 0,63–2,69 ms | CPU libaom, kilka sekund |
| FFmpeg testsrc2→I420→H.264 1080p/120 | 34–56 pomiędzy próbami | 4,19–6,63 Mbps | 1–2 ms / 3,73–20,32 ms | CPU; capture około 119–120 FPS |
| FFmpeg testsrc2→I420→AV1 1080p/120 | 111,8–116,7 | 4,78–5,89 Mbps | 1 ms / 3,21–3,31 ms | CPU; capture około 120–122 FPS |

Receiver potwierdził H.264/FFmpeg (49 decoded FPS w próbce) i AV1/dav1d
(117 decoded FPS). Straty pakietów w tych próbach: 0. Wyniki bitrate dotyczą
zmiennych chwilowych odczytów, nie stałego profilu jakości. Krótkie testy i
mikrobenchmark nie potwierdzają stabilności 120 FPS, długiego działania ani
jakości przy złożonym rzeczywistym pulpicie. **Akceptacja stabilnego 1080p/120 FPS:
FAIL w dostępnym środowisku.** Funkcjonalne testy transportu mogą jednocześnie
mieć PASS. Nie zmierzono wiarygodnego CPU całego produktu, długotrwałego RSS ani
opóźnienia od ekranu do ekranu; docker memory zawiera także cache kompilacji.

Pozostałe NOT RUN: HEVC→HEVC, AMD RX 9060 XT/AMF, Intel Arc B580/QSV/VAAPI,
Windows build/GUI, fizyczne mikrofony/hotplug, ekran/okno/wielomonitorowość,
720p30/60, 1080p60 pełny capture, 1440p60, 4K30/60, wszystkie ręczne bitrate w
transporcie, kontrolowana utrata pakietów/RTT/reconnect, dwie fizyczne sesje GUI,
pełny MinIO upload/download/autoryzacja i rzeczywisty cykl pacman. OS fizycznego
komputera B pozostaje nieustalony; testowy receiver był Linux.

## Test Evidence

Ewidencja JSON i zanonimizowane podsumowania procesów są w
[native-codecs-p1-evidence](native-codecs-p1-evidence/). Są lokalnymi wynikami,
nie wynikami CI. Dokładne argv znajdują się w manifestach wrappera; środowisko
fixture i tokeny pozostają poza Git.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --workspace --all-targets",
      "environment": "orbit-p1-qa, Debian trixie, Rust 1.99.0, Clang21, debug symbols disabled; 313 passing executions, 10 ignored",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/client-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=h264 ORBITCHAT_TEST_FPS=120 ORBITCHAT_TEST_PIPELINE_SIZE=1920x1080 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --test native-video -- --ignored --nocapture --test-threads=1",
      "environment": "isolated loopback LiveKit; private fixture token path; process proxy disabled, Cargo offline; 2 cases",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/media-h264-pipeline.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=av1 ORBITCHAT_TEST_FPS=60 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --test native-video synthetic_video_is_encoded_and_decoded_with_requested_codec -- --ignored --nocapture",
      "environment": "isolated loopback SFU, private synthetic tokens, process proxy disabled; 1 case",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/media-av1-60.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=av1 ORBITCHAT_TEST_FPS=120 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --test native-video synthetic_video_is_encoded_and_decoded_with_requested_codec -- --ignored --nocapture",
      "environment": "isolated loopback SFU, private synthetic tokens, process proxy disabled; 1 case",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/media-av1-120.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pytest -q tests/unit tests/contract",
      "environment": "orbit-p1-backend, Python3.12/uv frozen dependencies; 190 tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/backend-unit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "pytest -q tests/integration/test_media_api.py tests/integration/test_messages_api.py",
      "environment": "isolated PostgreSQL/Redis/LiveKit; ORBITCHAT_RUN_INTEGRATION=1, fixture env outside Git, NO_PROXY explicit internal hosts; 16 tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/backend-integration.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check src tests && pyright",
      "environment": "orbit-p1-backend",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/backend-static.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python3 -m unittest discover -s screenshare/scripts -p 'test_*.py'",
      "environment": "orbit-p1-qa; 6 packager tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/packaging.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml --example native-media-probe; cargo run --offline --locked --manifest-path screenshare/Cargo.toml --example preview-benchmark",
      "environment": "orbit-p1-qa; native runtime capability and conversion probes; separate command processes returned 0",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/probe-and-benchmark.txt"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "bash -n screenshare/packaging/PKGBUILD",
      "environment": "workspace; syntax only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "report"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python3\",\"-c\",\"import re,sys; text=open(sys.argv[1]).read(); fps=re.findall(r\\\"steady pipeline[^\\\\n]*\\\\nTarget:[^\\\\n]*Local capture/encode/decode FPS: [0-9.]+/([0-9.]+)\\\",text); print(\\\"Measured steady encoded FPS:\\\",fps); assert fps and all(float(value)>=119.0 for value in fps), \\\"1080p120 acceptance failed: encoded FPS below target even with 1 FPS tolerance\\\"\",\"docs/verification/native-codecs-p1-evidence/media-metrics.txt\"]",
      "environment": "Python3 numeric acceptance of actual recorded 1080p120 steady samples: 56.0/116.7 encoded FPS; 1 FPS tolerance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/performance-acceptance.json",
      "reason": "Child exited 1 because samples were below 119 FPS; a short passing sample would still not prove sustained desktop acceptance"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --workspace --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "unavailable Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No Windows environment or physical AMD/Intel hardware"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "AMD RX 9060 XT / Intel Arc B580: GPU encode/decode, microphone hotplug, screen/window capture and mute steps in report",
      "environment": "physical computers A/B",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No access to those computers; OS of B unknown"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Physical X11 multi-monitor/window capture, resolution changes, microphone hotplug and two GUI clients",
      "environment": "headless sandbox",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No host capture or GUI access allowed; only owned synthetic media tested"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p orbit-p1-services -f compose.test.yaml up -d minio-test minio-init-test; full upload integration",
      "environment": "isolated test services",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "report",
      "reason": "Pinned MinIO image pull rejected (unauthorized/access denied); full suite not launched"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "makepkg; pacman -U; actual install/start/update/rollback/uninstall fixtures",
      "environment": "isolated Arch container",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "report",
      "reason": "Pinned local Arch base image unavailable; no pacman environment"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "HEVC to HEVC, controlled packet loss/RTT/reconnect, long RSS/latency soak and complete resolution/bitrate matrix",
      "environment": "native test transport",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "report",
      "reason": "HEVC capability absent; GPU/adverse-network/soak and full matrix not run"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions platform evidence and signed release acceptance",
      "environment": "CI/release",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Local results only; no production signing or publishing authorized"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --lib media_stats",
      "environment": "orbit-p1-qa; final drop-label adjustment, 2 tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/stats-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "orbit-p1-qa, default features; synthetic-media-tests disabled; compilation only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/production-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions ScreenShare job 114465862185",
      "environment": "GitHub Actions; requested runner was not assigned (runner_id=0); steps=[]",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/ci-snapshot.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38138035544/job/114465862185",
      "reason": "Workflow job failed before executing steps; logs unavailable (404); root cause not established"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions ScreenShare job 114465861992",
      "environment": "GitHub Actions; requested runner was not assigned (runner_id=0); steps=[]",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-codecs-p1-evidence/ci-snapshot.json",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38138035544/job/114465861992",
      "reason": "Workflow job failed before executing steps; logs unavailable (404); root cause not established"
    }
  ],
  "limitations": [
    "Task not complete: HEVC, AMD AMF/Intel QSV, Windows and stable 1080p120 acceptance remain open.",
    "CPU-only short synthetic tests; no end-to-end screen latency or reliable whole-product CPU/RSS measurement.",
    "System audio and Wayland portal capture unavailable; native gain controls disabled.",
    "Full MinIO transfers, actual pacman lifecycle and hardware device tests not run.",
    "Runtime encoder failure stops capture; automatic republish fallback and late receiver renegotiation remain open.",
    "Session tombstones retain deletion metadata until session end.",
    "CI attempts failed without running jobs; no remote platform acceptance. Ten ignored local external/native executions remain acknowledged."
  ]
}
```

Wcześniejsze nieudane próby: kompilacja z debug symbols wyczerpała dysk sandboxu
(naprawione ograniczeniem symboli w środowisku QA); błędy kompilacji nowych
powiązań Slint/SDK zostały poprawione; test retencji wykrył zbyt wczesne
zwolnienie snapshotu (poprawiono kolejność); tokeny lokalnej usługi wygasły
(odnowiono tylko fixture); lokalne żądanie SDK skierowane przez proxy nie
połączyło się (wyłączono proxy wyłącznie dla procesu loopback z Cargo offline).
Backend validation wymaga wyłączenia proxy dla wewnętrznej sieci testowej.
OpenH264 zgłaszał także ostrzeżenia walidacji timestamp/framerate; pozostają do wyjaśnienia w runtime i pomiarach na sprzęcie. Nie osłabiono istniejących asercji i nie usunięto testów.

## Sprawdzenie na AMD RX 9060 XT i Intel Arc B580

1. Użyć środowiska testowego, dwóch kont testowych oraz backendu z opcjonalnym
   polem capability. Nie testować przeciwko produkcyjnej bazie. Zanotować OS
   komputera B: `Get-CimInstance Win32_OperatingSystem` na Windows lub
   `cat /etc/os-release` na Linux. Zanotować model GPU i wersję sterownika.
2. Na obu maszynach uruchomić
   `cargo run --locked --manifest-path screenshare/Cargo.toml --example native-media-probe`.
   Sprawdzić osobno sender/receiver capabilities i dostępne backendy. Obecność
   AMF/QSV w `ffmpeg -encoders` nie stanowi dowodu działania WebRTC GPU.
3. Uruchomić klienta, wybrać zapisany mikrofon, sprawdzić poziom wejściowy,
   rozpocząć rozmowę, mute/unmute, odłączyć/podłączyć mikrofon i sprawdzić,
   że urządzenie wraca bez ponownego ujawnienia dźwięku podczas mute.
4. Wybrać konkretny monitor/okno, 1080p, 120 FPS, Automatic; włączyć diagnostykę.
   Zanotować faktyczny kodek, encoder/decoder, bitrate, encode/decode FPS,
   RTT/jitter/loss i fallback. Windows Task Manager Video Encode/Decode lub
   odpowiednie narzędzie Intel/AMD ma potwierdzić aktywność konkretnego GPU.
   Nie oznaczać GPU PASS na podstawie samego `Auto` albo power-efficient.
5. Powtórzyć H.264, HEVC, AV1; wykluczyć obsługę HEVC/AV1 u odbiorcy i sprawdzić
   jawny H.264 fallback. Jeżeli runtime nie zgłasza wspólnego HEVC, wynik jest
   unsupported/NOT RUN dla HEVC→HEVC, a nie PASS HEVC. Zmienić kodek pomiędzy
   transmisjami, źródło i rozdzielczość; sprawdzić zatrzymanie oraz restart.
6. Mierzyć co najmniej 10 minut przy ruchomym pulpicie: CPU/RSS, rzeczywisty FPS,
   bitrate, opóźnienie, źródłowe i decoder dropped frames. Sprawdzić 2/4/6/8/
   12/20/40 Mbps, słabszą sieć, stratę pakietów i reconnect. Po stop/leave/close
   nie może zostać proces FFmpeg należący do klienta.
7. Na Arch w odizolowanej maszynie użyć poleceń z
   [RELEASE.md](../../screenshare/packaging/RELEASE.md), wykonać makepkg i
   pacman -U, start, podpisaną fixture aktualizację/rollback, usunięcie;
   profil musi przetrwać. Nie zastępować kluczy produkcyjnych kluczami fixture.

## Zmienione pliki

- `contracts/openapi.yaml`
- `docs/coordination/backend.md`
- `docs/coordination/client-contract-requests.md`
- `docs/coordination/client.md`
- `docs/verification/native-codecs-p1-2026-10-11.md`
- `docs/verification/native-codecs-p1-evidence/README.md`
- `docs/verification/native-codecs-p1-evidence/backend-integration.json`
- `docs/verification/native-codecs-p1-evidence/backend-static.json`
- `docs/verification/native-codecs-p1-evidence/backend-unit.json`
- `docs/verification/native-codecs-p1-evidence/ci-snapshot.json`
- `docs/verification/native-codecs-p1-evidence/client-tests.json`
- `docs/verification/native-codecs-p1-evidence/media-av1-120.json`
- `docs/verification/native-codecs-p1-evidence/media-av1-60.json`
- `docs/verification/native-codecs-p1-evidence/media-h264-pipeline.json`
- `docs/verification/native-codecs-p1-evidence/media-metrics.txt`
- `docs/verification/native-codecs-p1-evidence/packaging.json`
- `docs/verification/native-codecs-p1-evidence/performance-acceptance.json`
- `docs/verification/native-codecs-p1-evidence/probe-and-benchmark.txt`
- `docs/verification/native-codecs-p1-evidence/production-build.json`
- `docs/verification/native-codecs-p1-evidence/results.txt`
- `docs/verification/native-codecs-p1-evidence/stats-final.json`
- `screenshare/Cargo.toml`
- `screenshare/examples/native-media-probe.rs`
- `screenshare/examples/preview-benchmark.rs`
- `screenshare/packaging/PKGBUILD`
- `screenshare/src/audio.rs`
- `screenshare/src/audio_devices.rs`
- `screenshare/src/backend.rs`
- `screenshare/src/capture.rs`
- `screenshare/src/capture_settings.rs`
- `screenshare/src/capture_sources.rs`
- `screenshare/src/chat.rs`
- `screenshare/src/devices.rs`
- `screenshare/src/downloads.rs`
- `screenshare/src/lib.rs`
- `screenshare/src/main.rs`
- `screenshare/src/media_stats.rs`
- `screenshare/src/network/api.rs`
- `screenshare/src/rtc.rs`
- `screenshare/src/video_policy.rs`
- `screenshare/tests/chat-history-scroll.rs`
- `screenshare/tests/native-video.rs`
- `screenshare/ui/app.slint`
- `screenshare/ui/calling.slint`
- `screenshare/ui/chat.slint`
- `screenshare/ui/settings.slint`
- `server/src/orbitchat/media/schemas.py`
- `server/src/orbitchat/media/service.py`
- `server/tests/integration/test_media_api.py`
- `server/tests/unit/test_media_unit.py`

## Commity i PR

- `d63b795` — opcjonalne możliwości dekodera w podpisanym tokenie, kontrakt i testy backendu.
- `7c0cacf` — polityka kodeków, pomiary i selektory urządzeń.
- `d7da858` — podłączenie mediów i interakcji Slint/czatu oraz testy regresji.
- `a0b51f3` — zależności runtime pakietu Arch.
- `3a3649d` — poprawna etykieta dropped frames nadawania/odbioru.
- Dokumentacja/evidence: kolejne commity tej gałęzi; patrz `git log`.

- [PR #155 — kontrakt możliwości dekodera](https://github.com/socir9/OrbitChat/pull/155), draft, do `integration`.
- [PR #156 — implementacja klienta i P1](https://github.com/socir9/OrbitChat/pull/156), draft, zależy od #155; baza `feat/video-receive-capabilities`. Po scaleniu #155 należy przestawić bazę na `integration`.

Nie scalono PR-ów. Nie uruchamiano wydania. CI nie było źródłem opisanych wyników;
zdalne próby CI dla e2ccf35 zakończyły się FAIL przed wykonaniem kroków.
Runner ID 0, kroki puste, logi 404. Przyczyny nie udało się ustalić przez dostępne API;
nie jest to dowód nieudanego testu aplikacji ani wynik PASS.
[ScreenShare](https://github.com/socir9/OrbitChat/actions/runs/38138035544),
[Integration](https://github.com/socir9/OrbitChat/actions/runs/38138035503),
[evidence-format](https://github.com/socir9/OrbitChat/actions/runs/38138051584).
