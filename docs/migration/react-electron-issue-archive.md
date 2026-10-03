# React/Electron issue requirement archive

Retrieved 2026-10-03 through the official GitHub MCP server. Requirement content and significant comments are preserved below with credential/query redaction. This is a status snapshot; no issue or PR was closed by this export.

## #17 — Split Windows and Linux client builds and tests into independent pipelines

State: **open** · REQUIREMENT_STILL_VALID / SHARED · [GitHub](https://github.com/socir9/OrbitChat/issues/17)

## Goal
Treat Windows and Linux as separate supported products with explicit platform-specific validation.

## Work
- Separate Windows and Linux build, packaging, unit, integration, Electron, visual, media, and installer jobs.
- Keep shared tests where appropriate while preserving platform-specific failures and artifacts.
- Test real Windows packaging/NSIS behavior and real Linux AppImage/deb behavior independently.
- Add platform-specific smoke tests for startup, filesystem paths, sandboxing, permissions, notifications, media devices, screen sharing, and updates.
- Publish clearly named artifacts and reports per platform.

## Acceptance criteria
- A Windows failure does not hide Linux results, and vice versa.
- Each platform has its own required status checks and artifacts.
- Platform-specific code paths are covered.
- Release readiness cannot be declared unless both required pipelines pass.
- Documentation explains local reproduction for each platform.

Comment 5847396018 (2026-09-26T15:16:56Z):

Reopening after re-verification (2026-09-26). One acceptance criterion cannot be enforced right now.



| Criterion | Status |

| --- | --- |

| A Windows failure does not hide Linux results, and vice versa | DONE. The jobs are independent. Integration run 34272908554 shows Linux media/Arch failures while every Windows job succeeded |

| Each platform has its own required status checks and artifacts | **PARTIAL / BLOCKED**. The "Windows required" and "Linux required" aggregate jobs and per-platform `machine-evidence-*` artifacts exist. But GitHub cannot mark them as *required*: `GET /branches/main/protection/required_status_checks` returns 403 "Upgrade to GitHub Pro or make this repository public to enable this feature" (the same applies to rulesets on private free repositories) |

| Platform-specific code paths are covered | DONE. Separate Windows NSIS/installer/Electron/media jobs and Linux AppImage/deb/Arch/Wayland/Xvfb/media jobs |

| Release readiness cannot be declared unless both pipelines pass | DONE. "Both platforms release readiness" requires both `windows-required` and `linux-required` to succeed. It passed on PR #33 (run 34263989444) and failed on run 34272908554 |

| Documentation explains local reproduction per platform | DONE. `README.md`, `client/README.md`, `docs/DEVELOPMENT.md`, `client/docs/ARCH_LINUX.md` |



**Additional blocker:** since 2026-09-08, every workflow job stops with "The job was not started because an Actions budget is preventing further use" (e.g. PR #83 runs 36250604644/36250604647/36250604648/36250604683).



**What is needed to close:**

1. Enable required status checks for `Windows required`, `Linux required` and `Both platforms release readiness` on `integration`/`main`. This needs GitHub Pro/Team or a public repository.

2. Raise the Actions budget, then re-run PR #83 so the checks are shown as passing.



Comment 5899154056 (2026-09-29T21:20:40Z):

## Issue #17: Blocked by required-check enforcement

PR #94 merged into `integration`. Merge SHA: `10a09f33a88b4dbfac8c8901184182563a4963c2`.

Implemented and locally verified: independent Windows/Linux job gates remain intact; release readiness requires both; normal Windows NSIS, Linux AppImage/deb, and Arch packages omit the smoke marker; opt-in smoke packages use a UUID-bound marker and are excluded from release/signing outputs.

Final local validation:
- Windows `npm run test:release`: 48 files, 465 tests; 85.32% branch coverage.
- `npm run test:packaging`: 16 passed; `npm run test:security`: 41 passed.
- Workflow/evidence contracts: 27 passed; `test:e2e:electron`: 2 passed, 1 existing Linux-only notification test skipped.
- Real smoke: Windows NSIS install/start/clean-exit/uninstall passed; Linux AppImage and deb hidden startup passed; Arch X11 and native Wayland lifecycle passed. Normal builds verified marker-absent.
- Gitleaks staged scan: no leaks.
- Post-merge `npm run test:packaging`, `npm run test:security`, workflow contracts, typecheck, and normal build passed.

GitHub Actions: NOT RUN. Final Client run 36631461552 had zero executed steps for platform validation/machine evidence; no reruns were requested. Integration run 36631461579 and evidence-format run 36631461630 also executed zero steps. GitGuardian Security Checks passed.

Required checks: both `GET /branches/integration/protection` and `GET /rulesets?includes_parents=true` returned HTTP 403: “Upgrade to GitHub Pro or make this repository public to enable this feature.” Stable check names exist, but enforcement is unavailable.

Therefore #17 remains OPEN until Windows and Linux required status checks can be enforced. #78 remains OPEN and has not been started.

## #98 — [tracking] Stabilizacja po wdrożeniu: media, realtime, UI Windows/Linux i konfiguracja serwera

State: **open** · DEPLOYMENT / SERVER · [GitHub](https://github.com/socir9/OrbitChat/issues/98)

## Cel i źródła
Stabilizacja po zgłoszeniu operatora 2026-10-01: bieżący opis, 5 screenshotów UI, wcześniejszy błąd voice upload, `obritchatfix.md` (13 punktów) i `Wklejony tekst(20261001-150307).txt`. Wszystkie pozycje poniżej są OPEN — stworzenie issue nie oznacza naprawy.

Materiały graficzne/logi są załącznikami rozmowy, NIE zostały automatycznie załączone do GitHuba. Paczka dla wykonawcy zawiera ich kopie; prywatny tekst/avatary na screenshotach należy zredagować. Nie publikować sekretów, nagrań ani prywatnych wiadomości.

Baza sprawdzona przy tworzeniu: `integration@44fe2c59f73612db8c61586368c6c3a7111ff267` (merge #96). Na początku ustalić rzeczywisty SHA klienta/serwera, wersje obrazów i lokalny diff. Stary status COMPLETED nie zastępuje aktualnej reprodukcji. #17 pozostaje poza zakresem.

## Zadania
### Priorytet P1 — podstawowe działanie
- [ ] #99 — DM call znika / kanał głosowy nie dołącza; rzeczywisty transport i lifecycle.
- [ ] #100 — żółty reconnect po czasie, token/heartbeat i odtwarzanie sesji.
- [ ] #101 — wiadomości głosowe: rzeczywisty Blob.size, retry i odtwarzanie.
- [ ] #102 — podglądy obrazów, właściwe pobieranie i cache.
- [ ] #103 — lokalny odsłuch mikrofonu i faktycznie wspierane opcje przetwarzania.
- [ ] #112 — przypięcia wiadomości, panel, realtime i nawigacja.
- [ ] #116 — FreshClam DNS/aktualizacje oraz odtworzenie lokalnych poprawek deploymentu.

### Priorytet P2 — interfejs, dostępność i wydajność
- [ ] #104 — glify emoji na Linux.
- [ ] #105 — zamykanie pickera emoji i focus.
- [ ] #106 — avatary na różnych rozdzielczościach i przycisk X profilu.
- [ ] #107 — przyciski serwerów i panel administracyjny/kanałów.
- [ ] #108 — pisanie bez klikania composera, bez przechwytywania innych pól.
- [ ] #109 — dźwięki powiadomień z respektowaniem mute/DND.
- [ ] #110 — neutralny ciemny motyw.
- [ ] #111 — spójny i dostępny odtwarzacz audio.
- [ ] #113 — porównywalne pomiary RAM Linux/Windows i naprawa wycieków.
- [ ] #114 — zwięzła diagnostyka połączenia, prawdziwe GPU/kodeki/statystyki.
- [ ] #115 — czas 24h i odstępy About/Updates.

### Pozycja bez utworzonego numeru
Wysyłanie plików wideo i podgląd/odtwarzanie: próba utworzenia osobnego issue została odrzucona przez narzędzie. Gotowa treść będzie w pliku `VIDEO-ISSUE-DRAFT.md` paczki dla operatora; tej pozycji nie uznawać za zarejestrowaną ani ukończoną. Nie zgubić punktu 8 z `obritchatfix.md`.

## Mapa 13 punktów obritchatfix.md
1 avatar → #106; 2 focus → #108; 3 voice notes → #101; 4 About spacing → #115; 5 sound → #109; 6 dark not blue → #110; 7 image previews → #102; 8 video → draft bez numeru; 9 profile/X → #106; 10 audio player → #111; 11 pins → #112; 12 RAM Linux → #113; 13 24h → #115.

## Co wynika z dowodów, a co jest hipotezą
Logi zawierają serie POST `/media/direct-calls/{conversation_id}` 200, `/media/token` 201 i GET `/uploads/{upload_id}/content` 200. To nie dowodzi ustanowienia WebRTC ani żądań do jednego ID. Re-render/request storm wymaga korelacji i reprodukcji. VoiceRecorder na sprawdzonym SHA szacuje rozmiar z czasu, a ApiClient sprawdza Blob.size przed prepare — konkretny kandydat naprawy #101. FreshClam raportuje błędy DNS/aktualizacji; późniejsze clamd `Database status OK` nie potwierdza świeżości sygnatur. Brak statystyk bez rozmowy jest stanem braku danych, nie powodem wpisywania fikcyjnych zer.

## Dostęp do infrastruktury — informacje operatora
Operator wskazuje istniejący alias SSH: `ssh jointhefuture`. To alias wykonawcy, nie login ani domena do zgadywania. Najpierw lokalne `ssh -G jointhefuture`, następnie istniejąca autoryzacja i read-only inspekcja. Nie ujawniać ścieżek kluczy/sekretów ani nie zmieniać host-key verification. Brak aliasu/uprawnień = konkretny blocker tylko dla działań zdalnych, nie całego lokalnego batcha.

### OrbitChat na serwerze
- Checkout: `/opt/orbitchat` — lokalne poprawki mogą być niezacommitowane; żadnego reset/clean.
- Sekrety: `/etc/orbitchat/production.env` — NIE kopiować treści do logów, issue ani artefaktów.
- Lokalny override: `/etc/orbitchat/compose.images.override.yaml`.
- Compose: `/opt/orbitchat/compose.production.example.yaml`, `deploy/network.env.example`, powyższy override.
- Projekt Docker: `orbitchat-production`; usługi `api`, `migrate`, `postgres`, `redis`, `minio`, `minio-init`, `clamav`, `livekit`.
- Lokalne poprawki operatora: tmpfs jako pojedynczy string `"/tmp:rw,noexec,nosuid,size=64m"`; mapowania sekretów MinIO/LiveKit do `migrate`; obrazy `orbitchat-minio:7aac2a2`, `orbitchat-mc:77f82e1` z `pull_policy: never`.
- Źródła lokalnych obrazów: `/opt/orbitchat-local-images/minio`, `/opt/orbitchat-local-images/mc`. Sprawdzić aktualny stan, nie nadpisywać.

### Współdzielony Caddy/Matrix
- `/opt/matrix/docker-compose.yml`.
- Kontener `matrix-caddy-1` — NIE hostowa usługa systemd.
- `/opt/matrix/caddy/Caddyfile` i `/opt/matrix/caddy/orbitchat.caddy`.
- Sieci: `matrix_default`, `technolutions-proxy`, `orbitchat-proxy`.
- Prywatne upstreamy: `orbitchat-api:8000`, `orbitchat-minio:9000`, `orbitchat-livekit:7880`.
- Zachować Matrix/MAS, n8n, Technolutions, JTF MCP `/clarity/*`, `/ga/*`, `/gsc/*` i root `JTF MCP gateway OK`.

### Publiczne endpointy/porty
API `https://ghostdrive.zapto.org/api/v1/`; realtime `wss://ghostdrive.zapto.org/api/v1/realtime`; S3 `https://ghostdrive.zapto.org:9443`; LiveKit `wss://ghostdrive.zapto.org:9447`; RTC TCP 7883 / UDP 7882. TURN wyłączony — nie współdzielić Matrix coturn bez osobnej decyzji.

Operator podał LAN 192.168.1.16, gateway 192.168.1.1/enp5s0; zweryfikować aktualnie. UFW aktywny, publikacje Dockera sprawdzić osobno. Automatyczny PCP/NAT-PMP/UPnP/firewall manager usunięty i nie wraca do zakresu.

Cudze/rezerwowane: TCP 8443, TCP 7881, TCP/UDP 3478, UDP 49160–49259 i 50000–50100, TCP 9445. 443/9443 są współdzieloną infrastrukturą Caddy, nie wyłączną własnością OrbitChat.

Operator potwierdził wcześniej readiness JSON, zachowanie root JTF, TLS 9443/9447 i CORS dla `orbitchat://app`; nie oznacza to poprawnych rozmów/RTC/uploadu.

## Narzędzia, testy i zasady odbioru
Bez subagentów i bez wywoływania Codex Review. Używać dostępnych Serena, CodeAct, Graphify/Graphite, GitHub, Context7, shell/Docker i narzędzi screenshot/browser tam, gdzie pomagają. Nie zmyślać dostępności/użycia. CodeAct może być pluginem/skill, a nie serwerem MCP.

Dla każdego zadania: reprodukcja → test regresyjny → minimalna naprawa → testy → screenshot BEFORE/AFTER i faktyczne otwarcie/inspekcja obrazu dla UI → evidence na dokładnym SHA. Testy Windows/Linux w izolowanych sesjach, VM/Xvfb lub ukrytym Electron; bez fizycznej kamery/mikrofonu/ekranu użytkownika bez osobnej zgody. Syntetyczne konta i materiały. Test unit/mock/HTTP health nie zastępuje sprawdzenia dwóch uczestników i rzeczywistych bajtów audio/wideo.

Zmiany produkcji, restart czy migracja dopiero po diffie, backupie, rollbacku i osobnej zgodzie operatora. Nie restartować wspólnego Caddy/Matrix/n8n bez zgody. Żadnego `down -v`, force-push, usuwania branchy/worktree, resetu serwera, osłabiania TLS/CORS/CSP/sandbox/skanowania. `.tmp` i `.vscode` pozostają nietknięte.

Małe logiczne PR-y do `integration`. Merge/close tylko po rzeczywistych AC, deployment oddzielnie. CI bez runnera/kroków = NOT RUN; podawać wyłącznie potwierdzoną przyczynę. Nie ignorować wykonanych testów FAIL ani nierozstrzygniętych security findings.

Proponowana kolejność: #99/#100/#101 i rozpoznanie #116 → załączniki/audio/piny → UX → profilowanie końcowe i odbiór całego przepływu. Blokada produkcji nie blokuje niezależnych zadań lokalnych. Tracker zamknąć dopiero po rozliczeniu wszystkich pozycji, w tym niezarejestrowanego jeszcze zadania wideo.

## #99 — [P1][media] Rozmowa DM znika po otwarciu; nie można dołączyć do kanału głosowego

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/99)

Tracker i infrastruktura: #98. Priorytet proponowany: P1. Źródło: zgłoszenie operatora, zrzut `image(20261001-150635).png`, log `Wklejony tekst(20261001-150307).txt`.

## Obserwacja
Po wywołaniu połączenia w prywatnym czacie okno pojawia się na chwilę i znika. Kanał głosowy pokazuje `Could not stay in ... / Could not join the media room`. Logi zawierają serie POST `/media/direct-calls/{conversation_id}` (200) i `/media/token` (201). HTTP 200/201 nie dowodzi dołączenia do LiveKit; pętla inicjalizacji jest hipotezą, nie ustaloną przyczyną.

## Reprodukcja i diagnoza
Dwa izolowane konta/klienty: DM call → odbiór → media → hangup; osobno join/leave kanału. Zapisać rzeczywiste wersje/SHAs. Prześledzić lifecycle UI/effectów, identyfikator sesji, token grants, WSS, ICE, publish/subscribe, anulowanie i reconnect. Korelować zanonimizowane logi klienta/API/LiveKit. Endpoint produkcyjny WSS :9447; RTC TCP 7883, UDP 7882; TURN obecnie wyłączony. Nie włączać Matrix TURN ani nie zmieniać portów na ślepo.

## Acceptance criteria
- [ ] Jedna akcja użytkownika tworzy jedną logiczną próbę połączenia; brak lawiny create/token i zamykania nowego okna przez spóźniony cleanup starej próby.
- [ ] DM ringing/accept/reject/cancel/busy/hangup działa u obu uczestników; błąd pozostaje widoczny z bezpieczną możliwością ponowienia.
- [ ] Kanał głosowy utrzymuje dwóch uczestników przez co najmniej 5 minut; zmiana pokoju i trzy cykle join/leave nie pozostawiają tracków/listenerów.
- [ ] Syntetyczny sygnał audio faktycznie dociera i jest mierzony u odbiorcy w obu kierunkach; podgląd video, jeśli dostępny, ma zmieniające się klatki.
- [ ] Utrata sieci/token expiry/odmowa uprawnień mają deterministyczne przejścia stanów; brak resetu sesji od niepowiązanego eventu.
- [ ] Testy Windows i Linux obejmują realny SDK/transport oraz obrazy UI BEFORE/AFTER. Test przez publiczny endpoint dopiero według zasad #98; brak zewnętrznego RTC oznaczyć NOT RUN, nie PASS.
- [ ] Brak osłabienia auth, CSP, TLS i sandbox; żadnych tokenów ani prywatnego audio w evidence.

## Odbiór
Raport SHA, komend, stanów sygnalizacji/ICE, liczby żądań na próbę, pomiarów audio i ograniczeń. Powiązać z zadaniem reconnect/diagnostyki, lecz nie zakładać wspólnej przyczyny.

## #100 — [P1][realtime] Żółty reconnect po czasie: stabilność sesji i przywracanie rozmów

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/100)

Tracker/infrastruktura i zasady: #98. Zgłoszenie operatora + screenshot `image(20261001-150413).png`: po pewnym czasie pojawia się `Connection interrupted. Rejoining your conversations...`. Nie ustalono jeszcze, czy przyczyną jest timeout proxy, heartbeat, odświeżenie tokenu czy lifecycle klienta; nie zwiększać timeoutów na ślepo.

## Zakres
Prześledzić RealtimeClient, autoryzację/refresh, identyfikację aktualnej sesji, deduplikację subskrypcji, heartbeat/ack/replay, utratę focusu/tray i backend realtime. Oddzielić ten WebSocket od LiveKit (#99). Logi z dostarczonego pliku nie zawierają dowodu przyczyny zamknięcia WS.

## Acceptance criteria
- [ ] Reprodukcja zapisuje czas, WS close code/reason bez tokenów oraz stan klienta i backendu.
- [ ] Dwa konta utrzymują realtime w aktywnym i bezczynnym oknie przez co najmniej 30 minut; test obejmuje przekroczenie faktycznie skonfigurowanego czasu życia access tokenu.
- [ ] Kontrolowane offline/online i restart testowego backendu przywracają subskrypcje oraz wiadomości bez duplikatów i utraty kolejności; sprawdzony backoff bez lawiny żądań.
- [ ] Baner pojawia się wyłącznie przy rzeczywistej utracie połączenia i znika po potwierdzonym odtworzeniu sesji, nie po samym otwarciu socketu.
- [ ] Wylogowanie, zmiana konta/pokoju i spóźnione odpowiedzi nie przywracają starej sesji ani nie mieszają danych użytkowników.
- [ ] Brak utraty szkicu/focusu po niezwiązanym evencie; tray/background nie blokuje koniecznych heartbeatów.
- [ ] Windows/Linux: test integracyjny dwóch klientów, test upływu czasu, screenshot banera/error/recovered. Raport odróżnia test czasu rzeczywistego od testów z kontrolowanym zegarem.

Nie wyłączać auth, kontroli origin, TLS, idle protection ani nie ukrywać banera zamiast naprawy.

## #101 — [P1][voice] Wiadomości głosowe: rzeczywisty Blob.size zamiast szacowania z czasu

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/101)

Tracker/zasady: #98. Źródła: zgłoszenie, wcześniejszy screenshot `The selected file changed before upload.`, `obritchatfix.md` punkt 3. Inspekcja `integration@44fe2c59...` potwierdza: `VoiceRecorder.tsx` przekazuje `size: Math.max(1024, Math.round(preview.durationMs * 4))`; `ApiClient.performUpload` odrzuca `blob.size !== request.size` przed `/uploads/prepare`. To konkretny defekt w kodzie; wersję uruchomionego EXE jeszcze ustalić.

## Zmiana
Przekazywać rozmiar i MIME z jednego finalnego Blob po zakończeniu MediaRecorder. Obsłużyć brak/pusty blob oraz finalne dataavailable/stop, retry, cancel i zmianę konta/zakresu. Zachować walidację rozmiaru, checksum, limitów i typu w ApiClient/backendzie; nie usuwać zabezpieczenia.

## Acceptance criteria
- [ ] Dla rzeczywistego nagrania request.size równa się finalnemu Blob.size; brak estymacji jako metadanych uploadu.
- [ ] MIME, rozszerzenie, suma kontrolna i długość odnoszą się do tych samych bajtów; formaty faktycznie obsługiwane są jawnie określone.
- [ ] Test z Blob o rozmiarze celowo innym niż stary wzór odtwarza błąd przed poprawką i przechodzi po niej; pokrywa krótkie/dłuższe nagrania, pusty/brak źródła i spóźnione dataavailable.
- [ ] Retry zachowuje właściwe źródło i nie dubluje attachmentu/wiadomości; cancel zwalnia tracki i object URL, błąd wysyłania nie gubi nagrania.
- [ ] Realny przepływ dwóch klientów: nagranie syntetycznego audio → prepare → S3 upload → complete → wiadomość → odtworzenie u odbiorcy. Sam mock uploadu nie jest dowodem.
- [ ] Windows/Linux: screenshot preview/upload/error/sent, test bezpieczeństwa fałszywego rozmiaru/checksum nadal odrzuca zwykły zmieniony plik.
- [ ] Diagnostyka zawiera wyłącznie kod błędu, etap i rozmiary; bez surowego audio, URL z podpisem i tokenów.

Nie zmieniać routera/Caddy w ramach tej poprawki. Raport określa osobno sukces uploadu i odtwarzania.

## #102 — [P1][attachments] Podglądy zdjęć w wiadomościach i brak zbędnych pobrań treści

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/102)

Tracker/zasady: #98. Źródła: screenshot `image(20261001-150521).png` (JPEG jako zwykła karta pliku), `obritchatfix.md` punkt 7 i opis operatora. Logi pokazują wiele GET `/uploads/{upload_id}/content` 200; zanonimizowana ścieżka nie pozwala stwierdzić, że dotyczy to jednego ID. Zapętlenie pobrań wymaga potwierdzenia, nie jest jeszcze diagnozą.

## Zakres
Sprawdzić MIME/kind z backendu, mapowanie Attachment, komponent wiadomości, autoryzowane pobieranie, cache/object URL, CSP img-src i cleanup przy wirtualizacji. Obraz powinien mieć miniaturę i dostępny większy podgląd, bez robienia obiektów S3 publicznymi.

## Acceptance criteria
- [ ] Obsługiwane JPEG/PNG/WebP/GIF pokazują prawdziwą miniaturę, stan ładowania/błędu i większy podgląd; download pozostaje dostępny.
- [ ] Po odebraniu eventu i ponownym otwarciu historii drugi klient widzi obraz; uprawnienia/private scope są nadal sprawdzane.
- [ ] Pionowe, poziome, kwadratowe i duże obrazy zachowują proporcje, nie wychodzą poza wiadomość i nie powodują skoków layoutu.
- [ ] Rerender niezwiązanej wiadomości nie powoduje ponownego pobrania tego samego załącznika; cache ma ograniczenia i izolację kont. Object URL żyje wystarczająco długo i jest zwalniany po zakończeniu użycia.
- [ ] Usunięty, niedostępny, uszkodzony lub podmieniony typ pliku ma czytelny fallback; brak wykonywania HTML/SVG jako zaufanej treści.
- [ ] Windows/Linux: rzeczywisty upload/download dwóch kont, licznik pobrań danego testowego ID oraz screenshots BEFORE/AFTER w 800×600, 1280×800 i przy powiększeniu.

Użyć syntetycznych obrazów. Nie publikować prywatnego tekstu/avatarów z oryginalnego zrzutu. Powiązać z pomiarami RAM, lecz nie usuwać walidacji MIME/checksum/skanowania.

## #103 — [P1][audio] Test mikrofonu bez odsłuchu i stale niedostępne opcje przetwarzania

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/103)

Tracker i infrastruktura: #98. Źródła: zgłoszenie operatora i `image(20261001-150544).png`. Podczas testu mikrofonu użytkownik nie słyszy odsłuchu. Noise suppression i Echo cancellation są wyszarzone z komunikatem o sprawdzeniu mikrofonu. Oczekiwane: działające kontrolki, gdy wybrane urządzenie i runtime rzeczywiście je obsługują; nie deklarować wsparcia sztucznie.

## Reprodukcja
Wybrać wejście i wyjście → test mikrofonu → obserwacja poziomu i odsłuchu → wykrycie możliwości → zmiana ustawień → stop. Powtórzyć po zmianie urządzenia, restarcie oraz po zakończeniu rozmowy. Osobno sprawdzić odmowę dostępu i brak sprzętu.

## Acceptance criteria
- [ ] Test uruchamia wybrane wejście i jawnie włączony lokalny odsłuch na wybranym wyjściu; poziom wejściowy oraz faktyczny sygnał wyjściowy mają oddzielne dowody.
- [ ] Stan sprawdzania/obsługiwane/nieobsługiwane/błąd uprawnień jest czytelny. Po uzyskaniu właściwego tracku wspierane przełączniki stają się dostępne; ustawienia są stosowane i odczytane z tracku.
- [ ] Zmiana wejścia odświeża możliwości, zmiana wyjścia poprawnie kieruje monitoring; brak stale zapamiętanego stanu disabled.
- [ ] Test mikrofonu nie dołącza do LiveKit i nie publikuje głosu. Stop/zamknięcie ustawień/wylogowanie kończy tracki, AudioContext i odsłuch.
- [ ] Monitoring nie uruchamia się sam w tle, ma bezpieczny poziom i jest jawny dla użytkownika.
- [ ] Izolowane testy A/B na Windows/Linux mierzą odróżnialne syntetyczne sygnały i wybrany sink; screenshot BEFORE/AFTER stanów kontrolek. Fizyczny sprzęt tylko w osobnym teście operatora.

Wording zgłoszenia o elementach w Voice & Audio nie jest całkiem jednoznaczny: naprawić wyszarzone funkcje oraz odsłuch, nie usuwać całej sekcji bez uzgodnienia. Informacje techniczne i niedostępne statystyki mają osobne zadanie.

## #104 — [P2][linux] Emoji wyświetlają się jako kwadraty zamiast znaków

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/104)

Tracker/zasady: #98. Źródło: zgłoszenie operatora, Linux pokazuje puste kwadraty zamiast emoji. Dystrybucja i dokładny pakiet klienta wymagają ustalenia; nie wnioskować, że identyczny problem występuje na Windows.

## Zakres
Sprawdzić font fallback i dostarczanie zasobów w rzeczywistym pakiecie Linux, nie tylko w przeglądarce developera. Rozwiązanie ma działać offline; nie wymagać przypadkowych fontów z systemu autora. Ewentualne zależności/zasoby muszą mieć zgodną licencję i informacje w third-party notices.

## Acceptance criteria
- [ ] Emoji są czytelne w wiadomościach, reakcjach i pickerze na czystym testowym Linux oraz Windows.
- [ ] Zestaw testowy obejmuje zwykłe emoji, variation selectors, odcienie skóry i sekwencje ZWJ; sekwencje zachowują poprawny tekst przy kopiowaniu i wysyłaniu.
- [ ] Brak zastępowania nieznanego znaku pustym kwadratem bez czytelnego fallbacku; font fallback nie psuje zwykłego tekstu.
- [ ] Rozmiary i baseline nie rozpychają linii, reakcji ani przycisków przy DPI/zoom 100/150/200%.
- [ ] Test na zbudowanym pakiecie Linux w izolowanym środowisku bez fontów hosta, z wyłączoną siecią do CDN, oraz rzeczywiście obejrzane screenshots Windows/Linux.
- [ ] Zależności i licencje są udokumentowane; bez pobierania zasobów przy każdym wyświetleniu wiadomości.

Nie traktować udanego testu DOM zawierającego Unicode jako dowodu, że glify faktycznie się wyświetliły.

## #105 — [P2][composer] Picker emoji zamyka się tylko ponownym kliknięciem przycisku

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/105)

Tracker/zasady: #98. Źródło: operator musi ponownie klikać przycisk emoji, aby zamknąć popup; oczekuje normalnego zamykania okna.

## Acceptance criteria
- [ ] Picker zamyka się po kliknięciu poza nim oraz Escape, a przycisk nadal poprawnie przełącza otwarty/zamknięty.
- [ ] Klikanie/wyszukiwanie/nawigacja wewnątrz popupu nie zamyka go przed wyborem; wybór wstawia emoji dokładnie raz w pozycję kursora.
- [ ] Po wyborze/zamknięciu focus wraca w przewidywalne miejsce, bez zgubienia tekstu/zaznaczenia w composerze. Zachowanie po wyborze opisane i spójne.
- [ ] W danym zakresie nie pozostaje stary popup po zmianie rozmowy, wylogowaniu czy otwarciu innego modala; brak wiszących globalnych listenerów.
- [ ] Popup mieści się w oknie, nie jest ucięty przez scroll/overflow i działa klawiaturą; aria-expanded i powiązanie z przyciskiem są poprawne.
- [ ] Windows/Linux: testy pointer/keyboard oraz obejrzane screenshots dla 800×600, 1280×800, zoom 150%.

Nie rozwiązywać przez globalne blokowanie kliknięć czy resetowanie całego composera. Powiązane: #104 (same glify emoji) i zadanie inteligentnego focusu.

## #106 — [P2][profile] Skalowanie avatarów i przesunięty przycisk zamknięcia profilu

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/106)

Tracker/zasady: #98. Źródła: `obritchatfix.md` punkty 1 i 9 oraz zgłoszenie operatora o zdjęciu niedopasowanym do koła avatara.

## Oczekiwane zachowanie
Avatar ma zachować proporcje i wypełniać właściwy obszar koła bez rozciągania/wychodzenia poza obrys. Profil i przycisk X mają pozostać wyrównane i dostępne na różnych rozdzielczościach.

## Acceptance criteria
- [ ] Syntetyczne obrazy pionowe, poziome, kwadratowe, małe/duże i z przezroczystością poprawnie renderują się w ustawieniach, wiadomościach, DM i liście serwerów/użytkowników, gdzie avatar jest używany.
- [ ] Wspólny komponent/zasady kadrowania, clippingu, aspect-ratio i fallbacku inicjałów; brak przypadkowego rozciągania.
- [ ] Okno profilu ma stabilny nagłówek i X: bez nakładania na treść, ucięcia, skoku przy ładowaniu zdjęcia; długie nazwy nie psują układu.
- [ ] Escape/X/focus trap i powrót focusu działają, powiększenie tekstu i klawiatura nie blokują zamknięcia.
- [ ] Wymiana/usunięcie avatara jest widoczna po zapisie i restarcie oraz u drugiego klienta; stara treść nie pozostaje w cache konta.
- [ ] Rzeczywiste screenshots BEFORE/AFTER na Windows/Linux, 800×600, 1280×800, 1920×1080 i 100/150/200% skali; inspekcja obrazu, nie tylko DOM.

Brak potrzeby dodawania rozbudowanego edytora zdjęć: naprawić istniejący przepływ. Nie używać prywatnych avatarów w artefaktach.

## #107 — [P2][navigation] Uporządkować przyciski serwerów, menu administracyjne i listę kanałów

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/107)

Tracker/zasady: #98. Źródło: `image(20261001-150648).png` i zgłoszenie, że przyciski serwerów wyglądają nieprawidłowo. Zrzut pokazuje serię szerokich akcji administracyjnych oraz kontrolki kanału stłoczone w bocznym panelu; nie zakładać, że jest to zamierzony dropdown bez reprodukcji.

## Zakres
Sprawdzić pasek ikon serwerów, nagłówek aktywnego serwera, ekspozycję akcji administracyjnych, listę kanałów i kontrole zmiany kategorii/pozycji. Najpierw wykonać aktualny screenshot, następnie małą spójną korektę hierarchii, odstępów, align i overflow.

## Acceptance criteria
- [ ] Nawigacja serwer/kanał i administracja mają czytelne, rozdzielone role; kontrolki nie nachodzą na siebie, napisy nie są ucięte i nie wypychają podstawowej listy kanałów.
- [ ] Ikony i obszary klikalne mają spójne wymiary, stany hover/focus/active, tooltipy/accessible names i wyróżnienie aktywnego serwera.
- [ ] Gdy akcje są w menu, menu zamyka się przez click-outside/Escape, mieści się w oknie i działa klawiaturą.
- [ ] Uprawnienia nie są osłabiane: właściciel/moderator/member widzi odpowiednie akcje, backend nadal autoryzuje operacje.
- [ ] Długie nazwy, wiele serwerów/kanałów i małe okno nie niszczą scrollowania ani focusu.
- [ ] Obejrzane BEFORE/AFTER Windows/Linux w kilku rozmiarach i skali; funkcjonalny test tworzenia kanału oraz nawigacji, bez kopiowania cudzych assets/brandingu.

To zadanie dotyczy istniejącego UI, nie kompletnego przeprojektowania całej aplikacji.

## #108 — [P2][composer] Pisanie bez ponownego klikania pola, bez kradzieży focusu

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/108)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 2: użytkownik chce zaczynać pisać w aktywnej rozmowie bez każdorazowego klikania pola.

## Oczekiwane
Przewidywalne przywracanie focusu do composera przy wejściu w rozmowę, po wysłaniu i po zamknięciu powiązanego popupu. Gdy użytkownik pisze zwykły tekst w widoku rozmowy, focus może trafić do composera, ale nie może przechwytywać innych pól ani skrótów.

## Acceptance criteria
- [ ] Wejście do aktywnej rozmowy i pomyślna wysyłka pozostawiają/przywracają focus w odpowiednim miejscu; szkic i pozycja kursora zachowane.
- [ ] Zwykłe wpisywanie z nieedytowalnego obszaru czatu działa bez utraty pierwszego znaku.
- [ ] Nie przechwytywać input/textarea/contenteditable, wyszukiwarki, ustawień, modali, menu, nagrywania skrótu PTT, IME/composition ani klawiszy z Ctrl/Alt/Meta.
- [ ] Event realtime i rerender nie przenoszą focusu z elementu wybranego przez użytkownika; zaznaczanie/kopiowanie tekstu nadal działa.
- [ ] Tab/Shift+Tab i screen-reader keyboard navigation mają logiczny porządek; nie stosować ciągłego focus() w timerze/globalnej pętli.
- [ ] Windows/Linux: testy klawiatury, IME i regresji #105, nagranie krótkiego przebiegu lub screenshots kolejnych stanów focusu.

Ustalić zachowanie dla kanału bez prawa SEND_MESSAGES: nie kierować pisania do nieaktywnego pola i nie gubić danych.

## #109 — [P2][notifications] Brak dźwięku powiadomienia o nowej wiadomości

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/109)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 5 (`no notification sound`). Najpierw potwierdzić ustawienia dźwięku, mute/DND, focus, tray i różnicę pomiędzy systemowym powiadomieniem a dźwiękiem aplikacji.

## Acceptance criteria
- [ ] Przy włączonym dźwięku i spełnionych regułach powiadomień nowa wiadomość drugiego konta powoduje jeden słyszalny sygnał, także w tle/tray zgodnie z ustawieniami.
- [ ] Wyciszenie rozmowy/serwera, DND i globalne wyłączenie dźwięku są respektowane; własne wiadomości i odtworzone eventy po reconnect nie powodują duplikatów.
- [ ] Użytkownik ma jasną kontrolę włączenia i możliwość bezpiecznego testu; zasób jest lokalny, licencjonowany i działa offline.
- [ ] Dźwięk nie zależy przypadkowo od aktywnej rozmowy LiveKit; błąd wyjścia audio nie psuje dostarczania wiadomości.
- [ ] Windows/Linux: pomiar na izolowanym wyjściu audio potwierdza rzeczywisty sygnał, a nie tylko wywołanie mock.play(); testy wszystkich ścieżek mute.
- [ ] Screenshot ustawień oraz dowód jednorazowego odtworzenia dla eventu; brak fizycznych dźwięków na hoście operatora w automatycznych testach.

Nie odtwarzać agresywnych/powtarzanych alarmów i nie zmieniać globalnego poziomu dźwięku systemu.

## #110 — [P2][theme] Neutralny ciemny motyw zamiast wyłącznie granatowego

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/110)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 6: obecny dark mode jest odbierany jako blue mode; użytkownik chce właściwy neutralny dark mode.

## Acceptance criteria
- [ ] Dostępna neutralna ciemna paleta dla głównych teł/powierzchni, nie tylko zmiana nazwy istniejącego granatu. Akcent marki może pozostać kolorowy.
- [ ] Motyw jest spójny w logowaniu, czacie, menu, ustawieniach, profilu, popupach, komunikatach błędu i playerach; korzysta z tokenów kolorów zamiast przypadkowych override.
- [ ] Wybór zapisuje się i jest stosowany po restarcie bez jasnego błysku; istniejące preferencje mają przewidywalną migrację, granatowy wariant można zachować jako osobną opcję.
- [ ] Tekst, disabled/hover/focus/selected i komunikaty mają czytelny kontrast; znaczenie nie opiera się wyłącznie na kolorze.
- [ ] Windows/Linux: obejrzane screenshoty BEFORE/AFTER tych samych ekranów oraz test zmiany i zachowania preferencji.

Nie zmieniać równolegle całej struktury UI ani nie aktualizować baseline screenshotów bez obejrzenia różnic.

## #111 — [P2][audio-ui] Odtwarzacz audio spójny z OrbitChat zamiast surowych kontrolek HTML

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/111)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 10. Pliki audio wyglądają jak domyślne kontrolki przeglądarki; oczekiwana jest spójna karta/odtwarzacz aplikacji. Powiązane #101 (wysyłanie voice notes), ale styling nie zastępuje naprawy uploadu.

## Acceptance criteria
- [ ] Wysłane i odebrane pliki audio oraz preview nagrania mają spójny player z designem OrbitChat; kontrolki nie wystają poza wiadomość.
- [ ] Play/pause, czas bieżący/całkowity, przewijanie i głośność są dostępne myszą i klawiaturą, z poprawnymi nazwami dla technologii asystujących.
- [ ] Ładowanie, brak metadanych, koniec utworu i błąd pobierania są widoczne; bez autoplay z dźwiękiem.
- [ ] Faktyczne odtwarzanie, seek i ewentualna istniejąca zmiana prędkości działają; nie rysować fikcyjnych czasów/postępu zamiast odczytu z audio.
- [ ] Zmiana rozmowy/usunięcie wiadomości/wylogowanie zwalnia źródła i listenery zgodnie z przyjętą polityką; ograniczyć jednoczesne odtwarzanie i zduplikowane fetch.
- [ ] Windows/Linux: test rzeczywistego syntetycznego audio i screenshots BEFORE/AFTER, także w małym oknie, neutralnym dark mode i przy powiększeniu.

Nie jest wymagane dodawanie transkrypcji ani nowego systemu przetwarzania audio. Nie poświęcać dostępności tylko dla wyglądu.

## #112 — [P1][pins] Przypięcie wiadomości nie daje widocznego efektu

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/112)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 11 (`pin message doesnt seem to do anything`). Wcześniejsze zamknięcie #76 nie dowodzi poprawnego działania aktualnego klienta na tym serwerze.

## Reprodukcja
Konto z wymaganym uprawnieniem przypina wiadomość w kanale i DM. Sprawdzić faktyczny request, odpowiedź, stan wiadomości, panel pinów, drugi klient i ponowne otwarcie historii. Odróżnić brak uprawnienia od niesprawnego UI.

## Acceptance criteria
- [ ] Pin/unpin daje czytelną informację i zmienia stan właściwej wiadomości; błąd nie wygląda jak sukces.
- [ ] Panel przypiętych pokazuje prawdziwe wpisy i odświeża się w obu klientach bez ręcznego restartu, także po reconnect.
- [ ] Kliknięcie wpisu ładuje potrzebną historię, przewija, wyróżnia i fokusuje docelową wiadomość; brak/niedostępność ma czytelny stan.
- [ ] Stan utrzymuje się po restarcie; usunięte wiadomości i brak dostępu nie ujawniają treści.
- [ ] Uprawnienia są sprawdzane na backendzie; brak uprawnień w UI nie jest jedynym zabezpieczeniem. Retry nie duplikuje pinów.
- [ ] Realny stos z dwoma kontami plus testy odmowy dostępu; screenshots BEFORE/AFTER menu, wiadomości i panelu Windows/Linux.

Nie zamykać na podstawie samego 200 z endpointu ani testu mockowanego komponentu.

## #113 — [P2][performance] Nadmierny RAM na Linux: porównywalne pomiary i usunięcie wycieków

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/113)

Tracker/zasady: #98. Źródło: `obritchatfix.md` punkt 12 — RAM na Linux jest znacznie wyższy niż na Windows. Nie dostarczono liczb ani metody pomiaru, więc nie zakładać konkretnego procentu wycieku. Powiązane #99/#100/#102: pętle połączeń, subskrypcji i pobierania są hipotezami do profilowania.

## Acceptance criteria
- [ ] Porównanie tego samego SHA/pakietu, kont/danych, okna i scenariusza na Windows/Linux; zapisane OS, Electron, GPU/tryb renderowania i metodologia pamięci.
- [ ] Raport rozdziela main, renderer, GPU/utility oraz JS heap, uwzględnia pamięć współdzieloną i nie porównuje bez zastrzeżeń Linux RSS z Windows working set.
- [ ] Baseline idle, dłuższa historia z obrazami, 20 cykli zmiany rozmowy/podglądu, rozmowa audio i jej zakończenie; powtarzalne przebiegi BEFORE/AFTER.
- [ ] Potwierdzone wycieki object URL/Blob/audio contexts/tracków/listenerów/cache są naprawione; ustalony i udokumentowany budżet/regresyjny próg wynika z baseline, nie z arbitralnej liczby.
- [ ] Po zakończeniu scenariusza nie ma nieograniczonego przyrostu zatrzymanych obiektów/żądań; cache ma jasny limit i izolację kont.
- [ ] Nie wyłączać sandbox, izolacji procesów, zabezpieczeń ani funkcji tylko dla niższego odczytu RAM; wymuszone GC/trim nie może maskować wycieku.
- [ ] UI i media nadal przechodzą testy oraz wizualną inspekcję. Jeśli różnica wynika z metryki/systemu, udokumentować zamiast deklarować fikcyjną optymalizację.

Surowe heap dumpy mogą zawierać dane użytkownika: używać syntetycznych profili i nie publikować prywatnych snapshotów.

## #114 — [P2][diagnostics] Czytelny stan Connection quality i rzetelne informacje GPU/kodeków

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/114)

Tracker/zasady: #98. Źródło: wklejony przez operatora panel Connection quality. Bez aktywnej rozmowy widoczna jest długa lista `Unavailable`, lista GPU zawiera AMD Radeon RX 9060 XT oraz dwukrotnie Microsoft Basic Render Driver; runtime wymienia av1/vp9/vp8/h264, lecz negocjowany kodek i potwierdzenie hardware są niedostępne.

## Uwaga o interpretacji
Brak RTT/bitrate/codec bez połączenia jest poprawnym brakiem danych, nie dowodem uszkodzenia wszystkich metryk. Lista obsługiwanych kodeków ani globalne `available` nie potwierdzają sprzętowego kodowania aktualnego strumienia. Nie usuwać tej uczciwej informacji ani nie zastępować braku danych zerami/PASS.

## Acceptance criteria
- [ ] Bez rozmowy zwięzły stan `Join a call...` zamiast ściany pustych wartości; szczegóły capabilities mogą pozostać w zwijanym panelu diagnostycznym.
- [ ] W aktywnej rozmowie RTT/loss/jitter/bitrate/resolution/FPS/transport są mapowane z faktycznych dostępnych statystyk i odświeżane bez wycieku timerów.
- [ ] Wysyłanie/odbiór, brak publikowanego tracku, reconnect i zakończenie rozmowy mają rozróżnialne stany; dane starej rozmowy nie pozostają jako aktualne.
- [ ] Pokazywać rzeczywisty negocjowany kodek oraz potwierdzenie encoder/decoder tylko jeśli runtime dostarcza dowód; w przeciwnym razie jednoznacznie `not established`.
- [ ] Lista adapterów rozróżnia sprzęt/fallback i usuwa jedynie rzeczywiste duplikaty, nie udaje że każdy wymieniony GPU jest aktywny.
- [ ] Voice & Audio ma skupiać się na kontrolkach, obszerne dane techniczne w diagnostyce/About. Informacji licencyjnych nie usuwać z repo/pakietu; ich układ w UI skoordynować z About.
- [ ] Testy idle/connecting/connected/lost oraz screenshots Windows/Linux; realna rozmowa z #99 jest potrzebna do weryfikacji runtime stats.

Wymóg usunięcia konkretnych tekstów z Voice & Audio jest niejednoznaczny: zaproponować oszczędny layout, nie kasować funkcji na podstawie domysłu.

## #115 — [P2][preferences] Format czasu 24h i odstępy sekcji About/Updates

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/115)

Tracker/zasady: #98. Źródła: `obritchatfix.md` punkt 13 (czas 24h zamiast AM/PM) oraz punkt 4 (brak odstępu między Updates i tekstem `isolated electron renderer`). Dwie małe poprawki prezentacji, bez zmiany logiki updatera.

## Acceptance criteria
- [ ] Użytkownik może wybrać format 24h; dla tej konfiguracji czasy wiadomości i inne prezentowane godziny używają spójnego formatu bez AM/PM, również po restarcie.
- [ ] Format dotyczy prezentacji, nie zmienia timestampów API, sortowania ani strefy czasowej danych. Testy obejmują północ, południe, zmianę dnia i formatowanie w lokalnej strefie.
- [ ] Istniejące ustawienia języka/systemu nie są po cichu nadpisywane; migracja domyślnego wyboru jest opisana.
- [ ] About ma czytelny odstęp pomiędzy aktualizacjami, informacją o izolacji renderera i pozostałymi sekcjami; brak nakładania przy wąskim oknie/zoom.
- [ ] Informacje prawne/third-party pozostają dostępne; nie zmieniać update feed, kluczy zaufania ani publikowania.
- [ ] Screenshots Windows/Linux z godzinami 00:05, 12:05, 23:05 oraz About, test zapisu preferencji i regresji układu.

Skoordynować layout z #114, bez dublowania panelu diagnostycznego.

## #116 — [P1][deployment] FreshClam nie aktualizuje bazy; odtworzyć lokalne poprawki Compose w repo

State: **open** · DEPLOYMENT / SERVER · [GitHub](https://github.com/socir9/OrbitChat/issues/116)

Tracker z dostępem `ssh jointhefuture`, ścieżkami i zasadami produkcji: #98. Źródła: dostarczony log `Wklejony tekst(20261001-150307).txt` oraz historia uruchomienia operatora.

## Potwierdzone obserwacje
FreshClam raportuje `Could not resolve hostname`, błędy pobierania daily.cvd i `Update failed`. Później clamd startuje i raportuje `Database status OK`; to nie dowodzi pobrania aktualnych sygnatur. Repo produkcyjne wcześniej wymagało lokalnych poprawek: tmpfs zapisany jako jeden string, mapowania sekretów MinIO/LiveKit dla `migrate`, lokalne obrazy MinIO/mc z `pull_policy: never`. Zdiagnozować aktualny stan, nie nadpisywać działających override.

## Zakres i acceptance criteria
- [ ] Read-only audyt porównuje `integration`, `/opt/orbitchat` i `/etc/orbitchat/compose.images.override.yaml` bez ujawniania `.env`/sekretów; dokumentuje rzeczywiście użyte obrazy i wersje.
- [ ] Ustalona przyczyna błędu DNS/egress FreshClam: sprawdzić sieć, resolver i wyjście do repo sygnatur. Sieć internal-only jest hipotezą do weryfikacji, nie automatyczną diagnozą.
- [ ] W izolowanym produkcyjnym teście FreshClam potrafi pobrać/zweryfikować sygnatury; raport rozróżnia żywotność clamd od świeżości bazy i pokazuje sensowny stan degraded przy zaległych aktualizacjach.
- [ ] Scanner nie jest wyłączany ani omijany; port ClamAV nie jest publicznie publikowany. Zmiany egress mają minimalny zakres.
- [ ] Poprawne tmpfs i konfiguracja migracji są w wersjonowanym deploymentcie z regresjami startowymi; brak deweloperskich sekretów/fallbacku i brak konieczności ręcznych nieudokumentowanych edycji.
- [ ] Odtwarzalna, opisana ścieżka budowy/pobrania MinIO/mc z przypiętymi wersjami i wymaganiami runtime/healthcheck; nie zakładać dostępności registry wyłącznie z testu YAML.
- [ ] Czysty izolowany deployment przechodzi pull/build → migrate exit 0 → realne healthchecks; restart zachowuje dane. `compose config --quiet` jest tylko walidacją konfiguracji, nie dowodem startu.
- [ ] Poprawki produkcji dopiero po planie, backupie, rollbacku i zgodzie operatora; nie ruszać Matrix/Caddy/n8n, portów ani istniejących wolumenów.

Bez automatycznego router/firewall managera, bez `down -v`, bez surowego `docker inspect`/`compose config` z wartościami sekretów w evidence. Błąd FreshClam nie jest jeszcze ustaloną przyczyną problemu voice-upload #101.

## #117 — [P1][video] Wysyłanie, odbiór i bezpieczny podgląd plików wideo

State: **open** · REQUIREMENT_STILL_VALID (legacy implementation references retained) · [GitHub](https://github.com/socir9/OrbitChat/issues/117)

Tracker/zasady: #98. Powiązane: #102 (obrazy i cache), #111 (spójny odtwarzacz audio), #113 (pamięć). Źródło: zgłoszenie operatora oraz punkt 8 `obritchatfix.md`: możliwość wysyłania plików wideo i działający podgląd/odtwarzanie.

## Problem
OrbitChat nie ma działającego, kompletnego przepływu wysyłania i odbioru plików wideo w rozmowach. Użytkownik zgłasza, że wysłanie wideo nie kończy się użytecznym podglądem/odtwarzaniem, a po dłuższym czasie może pojawiać się ogólny komunikat o problemie z połączeniem. Nie zakładać, że reconnect jest przyczyną uploadu — trzeba rozdzielić diagnostykę transportu realtime od uploadu załącznika.

## Zakres
Zaimplementować i zweryfikować pełny prywatny przepływ wideo:
- wybór pliku wideo,
- walidacja typu/rozmiaru,
- prepare/upload/complete,
- wysłanie wiadomości z attachmentem,
- odbiór przez drugi klient,
- bezpieczne pobieranie autoryzowanej treści,
- inline preview/player,
- ponawianie/anulowanie/błąd,
- cleanup i cache.

Nie robić obiektów MinIO publicznymi. Nie omijać skanowania, checksum, MIME validation, auth ani CSP.

## Acceptance criteria
- [ ] Obsługiwany plik wideo może zostać wysłany z DM i kanału zgodnie z aktualnymi uprawnieniami oraz limitami backendu.
- [ ] Drugi klient otrzymuje wiadomość i może odtworzyć wideo bez ręcznego restartu/odświeżania rozmowy.
- [ ] Player pokazuje prawdziwe metadata z pliku (czas, stan ładowania), play/pause, seek, mute/volume i stan błędu; brak autoplay z dźwiękiem.
- [ ] Wideo zachowuje proporcje, mieści się w wiadomości i nie rozsadza layoutu dla pionowych, poziomych i kwadratowych materiałów.
- [ ] Nie ma niekontrolowanej pętli GET `/uploads/{upload_id}/content`; powtarzalny rerender nie pobiera tych samych bajtów bez potrzeby.
- [ ] Cache/object URLs mają ograniczony lifecycle, są izolowane per konto i zwalniane po usunięciu wiadomości/wylogowaniu/zmianie kontekstu.
- [ ] Unsupported MIME, zbyt duży plik, przerwany upload, wygasła autoryzacja, brak dostępu i uszkodzony plik mają czytelne błędy bez udawania sukcesu.
- [ ] Backend nadal weryfikuje claimed MIME/checksum/rozmiar i autoryzację; treść nie jest wykonywana jako HTML/SVG/script.
- [ ] Retry nie tworzy duplikatów attachmentów ani wiadomości; cancel naprawdę przerywa request i czyści stan lokalny.
- [ ] Realny test dwóch klientów używa syntetycznego wideo i przechodzi przez rzeczywisty backend + storage, nie tylko mock.
- [ ] Windows i Linux: screenshots BEFORE/AFTER oraz faktyczne obejrzenie obrazu; test co najmniej w 800×600 i 1280×800.
- [ ] Test z dłuższym klipem sprawdza pamięć i cleanup; brak nieograniczonego wzrostu RAM po wielokrotnym otwieraniu/zamykaniu playera.
- [ ] Jeśli runtime/browser nie wspiera konkretnego kodeka, UI pokazuje czytelny fallback zamiast pustego obszaru.

## Test media
Używać wyłącznie syntetycznych materiałów, np. krótkich klipów MP4/WebM z generowanym wzorem testowym i tonem. Nie używać prywatnych nagrań użytkownika w artefaktach.

Zakres formatów ma wynikać z aktualnego kontraktu/backendu i realnego wsparcia runtime; nie deklarować obsługi kodeka tylko dlatego, że nazwa pojawia się w capability list.

## Weryfikacja graficzna
Dla zmian UI:
1. screenshot BEFORE,
2. implementacja,
3. screenshot AFTER,
4. otwarcie i faktyczna inspekcja obrazu.

Sam fakt wygenerowania PNG ani test DOM nie jest dowodem poprawnego wyglądu.

## Bezpieczeństwo i produkcja
Bez zmian routera, Caddy, UFW ani publicznych portów w ramach tego issue, chyba że reprodukcja udowodni osobny problem infrastruktury. Każda zmiana produkcyjna wymaga odrębnego planu/zgody zgodnie z #98.

## Odbiór
Raport ma zawierać:
- root cause,
- dokładny SHA,
- pliki zmienione,
- formaty faktycznie przetestowane,
- wielkości testowych plików,
- liczby requestów prepare/upload/content,
- wynik dwóch klientów,
- screenshoty BEFORE/AFTER,
- PASS/FAIL/NOT RUN/BLOCKED bez zawyżania wyniku.

## PR #118

State: **open**, merged: **False** · [GitHub](https://github.com/socir9/OrbitChat/pull/118)

Stabilize media, sessions and attachments (#99-#103)

## Summary

Refs #99, #100, #101, #102, #103. No automatic issue closure: this is a draft with explicit remaining acceptance gaps.

- Align exact media origins/CSP and abort stale single-flight session refresh/account cursors.
- Finalize voice Blob size/MIME/checksum/Duration, cancel safely, retain upload and nonce on retry; reconcile the existing failed row.
- Keep all recorder controls visible in compact/zoomed viewports and clean up late media previews.
- Share authenticated account-scoped bounded image leases and accept validated WebP attachments without changing avatar formats.
- Add explicit conservative local microphone monitoring on the selected output, actual capabilities, and deterministic cleanup without RTC publication.
- Fix the strict slowmode render-clock regression without changing server wait/rounding or weakening thresholds.

Final PR head: 95a7abc2184f12f6413f8bedc932282295208bba. Tested executable source: 5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d; the final commit changes only the report, safe archive, and three coordination documents. Seven conventional commits carry Test-Evidence trailers. Intermediate commits were not independently certified.

Windows release 550/550, security 43, packaging 20, renderer 5, hidden native mock Electron 4 PASS/2 SKIP. Linux backend 258, real integration 9, final real-media 3/3 PASS. Full Ruff has the recorded unrelated E501 baseline failure; scoped upload Ruff and source Pyright pass. Historical real 31-minute/five-minute RTC proof predates final source and is not relabeled final-SHA proof.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/gitleaks-final-bundle-process.json -- docker run --rm --pull never --network none --read-only --tmpfs /tmp -v \"${PWD}/artifacts/stabilization-99-103/review-bundle-final:/review:ro\" -v \"${PWD}/artifacts/stabilization-99-103:/evidence\" zricethezav/gitleaks:v8.24.2 dir /review --redact --exit-code 1 --report-format json --report-path /evidence/gitleaks-final-bundle.json",
      "environment": "Windows Docker Linux; PowerShell cwd I:\\orbi chat; DISABLE_TELEMETRY=1; network disabled, review read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local gitleaks-final-bundle-process.json and gitleaks-final-bundle.json; archive integrity/hash recorded above",
      "reason": "Executed exit 0, zero leaks; local scanner provenance only"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/client-release-frozen-final-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:release",
      "environment": "Windows Node 22.16.0; ORBITCHAT_SOURCE_SHA=5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d; locked headless dependencies",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-client-release-frozen-final-windows.json; 550/550",
      "reason": "Final committed executable source; contracts/format/lint/types/coverage exit 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/security-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:security; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/packaging-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:packaging",
      "environment": "Windows locked headless suites; CI=1; source SHA 5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-security-frozen-windows.json, process-packaging-frozen-windows.json; 43/20 tests",
      "reason": "Each command executed exit 0; not a physical install or production penetration test"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/renderer-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:renderer",
      "environment": "Windows headless sandboxed Chromium; CI=1; ORBITCHAT_RENDERER_E2E_PORT=3501; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-renderer-frozen-windows.json; 5/5",
      "reason": "Exact final source, supported alternate loopback port, no host media"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/electron-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:electron",
      "environment": "Native hidden/muted sandboxed Electron mocks; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-electron-frozen-windows.json, windows-native-mock PNGs; 4 passed/2 skipped",
      "reason": "Final source; platform-specific skips; mocks are not Windows real RTC or monitoring"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/integration-frozen-linux.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Private fresh Linux real API/storage/LiveKit; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-integration-frozen-linux.json, 0a29d02797-lifecycle.json; 9/9",
      "reason": "Current committed source; sandbox true, isolated cleanup verified"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/media-frozen-final-linux.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization final storage|stabilization local monitoring|stabilization image visual'",
      "environment": "Private Linux Xvfb/PulseAudio real storage/API, actual recorder, synthetic two-client fixture, trace/video off; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1; source 5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-media-frozen-final-linux.json, c717ea12f3 metadata/lifecycle/12 PNGs; 3/3 in 50.8s",
      "reason": "Exact Blob checksum, same nonce retry and one sender/receiver row, cancel, playback, mic routing/logout, image and voice strict bounds; cleanup verified"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/client-release-complete-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:release",
      "environment": "Windows Node 22.16.0, locked dependencies, headless jsdom",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/stabilization-99-103/client-release-complete-windows.json; 550/550, 57 files",
      "reason": "Contracts, format, lint, renderer/Electron typecheck and coverage executed exit 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/security-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:security; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/packaging-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:packaging",
      "environment": "Windows locked headless security/packaging contract suites",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "security-windows.json 43 PASS; packaging-windows.json 20 PASS",
      "reason": "Existing security and packaging gates, not production/physical installation acceptance"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "CI=1 ORBITCHAT_RENDERER_E2E_PORT=9731 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/renderer-windows-port.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:renderer",
      "environment": "Headless sandboxed Chromium, test-mode mocks, supported free-loopback-port override",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "renderer-windows-port.json; 5 PASS",
      "reason": "Port override after default 5173 EACCES; no elevation or reservation workaround"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/electron-final-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:electron",
      "environment": "Native Electron hidden/muted deterministic mocks, sandbox/context isolation, no host media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "electron-final-windows.json; 4 passed, 2 skipped; four native capturePage PNGs",
      "reason": "Platform-specific skips are not PASS; mock evidence is not real Windows RTC or monitoring"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml build backend-test migrate-test; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/backend-final-linux.json -- docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml run --rm backend-test; docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml down --volumes --remove-orphans",
      "environment": "Fresh Docker Linux Python 3.12.13-alpine3.23 test image, isolated services, cleanup executed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend-final-linux.json; 258 tests in 144.11s",
      "reason": "Current server source; production untouched"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff check --no-cache src/orbitchat/uploads/validation.py tests/unit/test_upload_validation.py; docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff format --check --no-cache src/orbitchat/uploads/validation.py tests/unit/test_upload_validation.py; docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest pyright src",
      "environment": "Docker Linux current image, offline read-only, cache disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "ruff-upload-linux.json; ruff-upload-format-nocache-linux.json; pyright-linux.json",
      "reason": "Touched Ruff PASS and full source Pyright zero errors; full Ruff baseline FAIL retained separately"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/integration-final-linux.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Fresh isolated real API/storage/LiveKit Linux stack, headless sandboxed Chromium",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "integration-final-linux.json; run 9ef51839c2; 9/9",
      "reason": "Final executable tree; disposable cleanup, not production probe"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization AFTER'",
      "environment": "Private Linux Xvfb/PulseAudio, real API/storage/LiveKit, two synthetic Electron clients, real clock",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/a8ecaf1893/public/; 1 PASS 31.0m; lifecycle PASS destroyed true",
      "reason": "Historical pre-final-slowmode/harness source: 1852654ms, 26 rounds, expiry refresh and five-minute RTC; not final-SHA long proof"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/voice-storage-linux-post.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization final storage'; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/microphone-linux-ready.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization local monitoring'",
      "environment": "Private Linux Xvfb/PulseAudio, fresh real storage/API, actual recorder, trace/video off",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "voice-storage-linux-post.json 24.6s; microphone-linux-ready.json, run 5d188bb03c, 23.2s",
      "reason": "Blob equals prepare/multipart file, retry/cancel/playback; output/input switch, zero peers, silence/logout"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:release",
      "environment": "Earlier Windows headless baseline attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client-release-final-windows.json; 547/548",
      "reason": "Stale render clock displayed 31 seconds; deterministic strict receivedAt regression and final 550/550 recorded separately"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:e2e:renderer; npm --prefix client run test:e2e:electron",
      "environment": "Earlier Windows headless/hidden mock attempts",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "renderer-windows.json; electron-windows.json",
      "reason": "Default 5173 EACCES before renderer tests; wrong Profile selector in native test. Correct supported port/My account and final successful suites retained separately"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff check --no-cache src tests",
      "environment": "Full Docker Linux baseline static gate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "ruff-linux.json",
      "reason": "Pre-existing unrelated config.py:119 E501, 106>100. Not fixed; scoped Ruff/source Pyright PASS separately"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "Windows native two-real-client RTC, 30-minute realtime and virtual local monitoring acceptance",
      "environment": "Windows private virtual-media real-service fixture",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Safe native test build forces mocks; Linux real fixture relies on private Xvfb/PulseAudio. Approved isolated Windows two-client media harness unavailable; host GUI/media prohibited"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Physical microphone/output/camera/screen acceptance",
      "environment": "Windows physical hardware",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical media and visible host test GUI prohibited"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Physical microphone/output acceptance and production external probes",
      "environment": "Linux physical/production hardware",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only private synthetic fixture authorized; SSH alias unresolved and no production mutation authorized"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "git diff --no-ext-diff --no-color integration -- . ':!client/docs/verification/issues-99-103-evidence.zip' | node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/gitleaks-final-patch-process.json -- docker run --rm --pull never -i --network none --read-only --tmpfs /tmp -v \"${PWD}/artifacts/stabilization-99-103:/evidence\" zricethezav/gitleaks:v8.24.2 stdin --redact --exit-code 1 --report-format json --report-path /evidence/gitleaks-final-patch.json",
      "environment": "Windows PowerShell cwd I:\\orbi chat; DISABLE_TELEMETRY=1; offline read-only Linux Docker; exact final task diff against integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local artifacts/stabilization-99-103/gitleaks-final-patch-process.json and gitleaks-final-patch.json; not a CI artifact or part of the earlier ZIP",
      "reason": "Executed exit 0, zero findings; binary evidence was separately allowlisted/hash-verified and secret-scanned"
    }
  ],
  "limitations": [
    "Local-process evidence is not authenticated CI",
    "Windows real transport/30-minute/media NOT RUN",
    "Physical hardware NOT RUN on both platforms",
    "Full Ruff baseline FAIL is not a scoped PASS",
    "Historical 31-minute run predates final slowmode/harness refinements",
    "Per-issue acceptance incomplete; no issue closure or deployment approval"
  ]
}
```

## Artifacts And Limits

- [Full report](https://github.com/socir9/OrbitChat/blob/95a7abc2184f12f6413f8bedc932282295208bba/client/docs/verification/issues-99-103.md).
- [Safe synthetic evidence ZIP](https://github.com/socir9/OrbitChat/blob/95a7abc2184f12f6413f8bedc932282295208bba/client/docs/verification/issues-99-103-evidence.zip): 1154587 bytes, 80 entries/19 PNGs, SHA256 BC66BEA4FD0535BBE3F05ACAB4D51D647A238C7F5923F233598FB89F15EF8C03. Every entry has a checked size/hash and source/run label. No profiles, auth, raw audio, video or traces.
- Process manifests derive results from actual exits but are local-process proof, not authenticated CI. This body is self-reported. Branch CI is not yet proven; inspect live PR checks/Actions rather than assuming historical Actions-budget status.
- Windows real transport/30-minute/media acceptance, physical hardware on both platforms, production/external-network connectivity, and broader per-issue matrices remain NOT RUN/incomplete. Linux uses isolated synthetic Xvfb/PulseAudio/real services. Windows tests are hidden/muted mocks, not physical media proof.
- Production unchanged: no restarts, migration, image/env/Compose/Caddy/UFW/router changes. Read-only jointhefuture SSH alias did not resolve; server SHA unknown; no guessed host or weakened host-key checking.
- #104-#117 and #17 are not implemented or started. #117 already exists and is open; it is not a future draft.
- No merge, no issue closure, no Codex request, no subagents. Unrelated .tmp/.vscode/client.7z are preserved.


Changed shared/backend paths (first page, not a closure authorization):

- `server/src/orbitchat/uploads/validation.py`
- `server/tests/unit/test_upload_validation.py`

No automatic merge or closure. Recover/review useful shared changes before any legacy disposition.

## Other current open PRs

Bounded official MCP search returned 8 open PRs before the migration draft. Client dependency PRs remain relevant while the supported Electron/tests remain active. Shared contract-generator and backend dependency updates are retained. No PR was closed.

- #119: build(deps): bump urllib3 from 2.7.0 to 2.8.0 in /server
- #118: Stabilize media, sessions and attachments (#99-#103)
- #97: build(deps): bump pyjwt from 2.13.0 to 2.15.0 in /server
- #93: build(deps-dev): bump electron from 43.1.0 to 43.5.0 in /client
- #82: build(deps-dev): bump vitest from 4.1.10 to 4.1.11 in /client
- #81: build(deps): bump js-yaml and @redocly/openapi-core in /client/scripts/contract-generator
- #80: build(deps): bump httpcore2 from 2.5.0 to 2.10.0 in /server
- #79: build(deps-dev): bump httpx2 from 2.5.0 to 2.12.0 in /server
