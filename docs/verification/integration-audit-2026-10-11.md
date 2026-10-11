# OrbitChat — audyt integracji frontend ↔ backend, 2026-10-11

## Zakres i baza

Audyt wykonano na branchu `integration`, baza `a497ca990af2f33ee5453a81f57dc6bb31d053ee` (OpenAPI 0.8.0, realtime v1). Początkowy lokalny branch `work` zawierał starszy kod; po sprawdzeniu czystego Git pobrano aktualny `origin/integration` i utworzono lokalny `integration`. Nie nadpisano cudzych zmian, nie wykonywano resetu, rebase, force-push, wdrożenia ani zmian produkcji.

Aktualnym frontendem jest **ScreenShare 0.2.0 w Rust/Slint**, nie dawny klient Electron. `client/` zawiera instrukcje zastąpienia klienta. Backend i frontend znajdują się w tym samym repozytorium; nie wykryto drugiego repozytorium backendu wymaganego do tych funkcji.

Środowisko: Linux x86_64, własny izolowany zestaw usług Docker, syntetyczne konta i pliki, programowo renderowane okno Slint. Nie otwierano hostowego GUI, mikrofonu, kamery, ekranu ani powiadomień. Nie kontaktowano domyślnego serwera produkcyjnego. Wyniki dotyczą tej bazy i lokalnej konfiguracji testowej.

## Architektura i mapa komunikacji

| Warstwa / moduł | Odpowiedzialność i połączenia |
| --- | --- |
| `screenshare/ui/`, `src/main.rs` | Slint, callbacki UI, timery aktualizacji; rzeczywiste adaptery, nie demo |
| `src/login.rs`, `backend::AuthAdapter`, `network/api.rs`, `network/vault.rs` | Rejestracja, logowanie, refresh cookie, access JWT, pamiętanie sesji, wylogowanie; OS credential vault w aplikacji, MemoryVault wyłącznie w testach |
| `src/chat.rs`, `backend::Hub`, `backend::ChatAdapter` | Przyjaciele/DM, historia, wysyłanie/edycja/usuwanie, liczniki, download, sygnalizacja rozmów; osobny worker i kolejka UI |
| `network/endpoints.rs`, `models.rs`, `file_transfer.rs` | Walidacja adresów i struktur; REST JSON, strumieniowany PUT do MinIO oraz GET treści przez autoryzowane API |
| `network/realtime.rs` | WS `/api/v1/realtime`, auth, heartbeat, sequence/ACK, deduplikacja, replay, resync, backoff i refresh |
| `src/rtc.rs`, `capture.rs`, `audio.rs`, `devices.rs` | Native LiveKit/WebRTC; media niezależne od REST/WS wiadomości; przechwytywanie wymaga zgody użytkownika |
| `profile.rs`, ustawienia dźwięku/capture/theme, notifications | Nazwa/status częściowo sieciowe; wygląd i preferencje lokalne; część ustawień urządzeń nie steruje transportem |
| `update-core`, `update-helper`, `release-tool` | Podpisane metadane i pakiety aktualizacji, bez zastępowania API czatu |
| `server/src/orbitchat/api/` | FastAPI: auth, users, relationships, communities, messages, uploads, media, health, metrics |
| `auth`, `users`, `relationships`, `communities`, `messages`, `moderation`, `audit` | Logika domenowa, walidacja, autoryzacja, uprawnienia, transakcje i log audytowy |
| `db`, migracje Alembic, PostgreSQL | Użytkownicy, sesje, wiadomości, uprawnienia, stan odczytu, outbox/replay; aktualna baza migracji `20261009_0013` |
| Redis, `realtime/` | Presence/typing, rate limit, fanout zdarzeń; trwałość zdarzeń zapewnia PostgreSQL/outbox, nie samo Redis |
| MinIO, `uploads/`, adapter MinIO | Presigned PUT, prywatne obiekty, weryfikacja rozmiaru/SHA256, promocja do immutable obiektu, download z kontrolą scope; opcjonalny skaner |
| LiveKit, `media/`, adapter LiveKit | Tokeny ograniczone do pokoju i źródeł, SFU, webhooki, wyrzucanie uczestników i reconciliation; nie jest potrzebny drugi serwer sygnalizacji RTC |

API REST: `/api/v1`, Bearer JWT dla operacji domenowych; refresh w HttpOnly cookie z kontrolą Origin. Domyślny klient: `https://ghostdrive.zapto.org/api/v1/`, media WSS i osobny origin storage. `ORBITCHAT_DEVELOPMENT=1` dopuszcza lokalny HTTP/WS; endpoint parser odrzuca zdalny plaintext, userinfo, query/fragment i błędną bazową ścieżkę. Origin klienta: `orbitchat://app`.

W audycie publikowano wyłącznie loopback: API `127.0.0.1:38080 → 8000`, MinIO `39000 → 9000`, LiveKit `37880 → 7880`. PostgreSQL/Redis używały wewnętrznych nazw Compose. Rust uruchamiano we własnym kontenerze z siecią hosta demona dla dostępu do **tych lokalnych usług**, bez mountów urządzeń czy sesji graficznej. Nie służyło to obchodzeniu polityki wyjścia do Internetu.

Konfiguracja testowa nie jest produkcyjna: osobne wolumeny, podwyższony limit logowania dla kont testowych, API access TTL 60 s i clock skew 0 dla testu wygaśnięcia. TLS produkcji i produkcyjnych sekretów nie zmieniano.

### Najważniejsze istniejące kontrakty

- Auth: `POST /auth/register`, `/login`, `/refresh`, `/logout`, `/logout-all`; `GET /auth/sessions`, `DELETE /auth/sessions/{id}`, `POST /auth/change-password`.
- Profil: `GET/PATCH /users/me`, `GET /users/{id}`, `/users/search`. Serwer przyjmuje m.in. `display_name`, `avatar_upload_id`, bio, accent, privacy preference, status text; nie ma kontowego email ani account-delete w tej wersji API.
- Relacje: `/friends`, `/friends/requests`, accept/reject, `/blocks`, `/direct-conversations`.
- Wiadomości: `GET/POST /direct-conversations/{id}/messages` oraz odpowiedniki `/channels/{id}/messages`; `GET/PATCH/DELETE /messages/{id}`, reactions, pins, search i GET/PUT read-state. `client_nonce`/idempotency istnieje dla wiadomości.
- Pliki: `POST /uploads/prepare` → presigned PUT z dokładnym rozmiarem/hash → `POST /uploads/{id}/complete` → GET stanu `ready` → przypięcie upload ID do wiadomości; `GET /uploads/{id}/content` kontroluje uprawnienia.
- Media: `POST /media/token`, `GET /media/direct-calls`, `POST /media/direct-calls/{conversation_id}` z `call_id` i `action=start|accept|decline|end`; webhook LiveKit.
- Communities: istnieją API serwerów, kanałów, członków, ról, overrides, zaproszeń i moderacji. Brak odpowiednich widoków aktualnego klienta nie uzasadnia duplikowania tych API.
- Zdarzenia: `message.created` zawiera pełną wiadomość, `message.updated` zawiera `message_id`, `content`, `edited_at`; `message.deleted` identyfikator/scope; `read_state.updated` user/scope/cursor; presence, relacje i call state mają osobne zdarzenia. UI nie może deserializować każdego eventu jako pełnej encji.

## A. Stan integracji

Ocena funkcji rozdziela istnienie backendu, podłączenie klienta i dowód wykonania. Testy Axum/demo są dowodem regresji adaptera; **nie** są dowodem rzeczywistego działania FastAPI, MinIO ani LiveKit. Wyniki wykonania właściwych usług podano w D.

| Funkcja | Frontend ↔ kontrakt | UI, błędy i ograniczenia | Stan |
| --- | --- | --- | --- |
| Rejestracja / logowanie | Rzeczywiste REST; walidacja username/password i odpowiedź auth + `/users/me` | Konta syntetyczne; błędy auth sanitizowane; epoch odcina stare kontynuacje | Podłączone; test rzeczywisty w D |
| Wylogowanie / sesja / restore | Refresh przed wygasłym logout; logout-all; protected cookie restore | Lokalne sekrety usuwane również przy awarii; brak potwierdzenia revocation jest błędem, nie sukcesem | Naprawione; MemoryVault nie dowodzi systemowego keyringu |
| Profil — odczyt / nazwa | `/users/me`, `PATCH display_name`, odpowiedź aktualizuje Hub | Debounce 400 ms i epoch; błąd asynchroniczny nadal trafia do wspólnego feedback czatu, nie pełnej transakcji formularza profilu | Częściowo |
| Status online/away/dnd/invisible | Istniejące `presence.update` WS; odbiór `presence.changed` | Wybrany status ponawiany po reconnect; Offline w UI oznacza invisible przy utrzymaniu sesji | Podłączone i naprawione |
| Avatar / wygląd profilu | Avatar upload API istnieje; obecny wybór obrazka pozostaje lokalny | Peer avatar w kontaktach jest zastępowany ilustracją; motyw/background lokalne z założenia | Avatar sieciowy nie działa w tym UI |
| Email / zmiana hasła / recovery / account-delete | Email zapisuje tylko lokalny profil; change-password istnieje na serwerze; recovery/account-delete brak | Dialog hasła/usunięcia jawnie pokazuje placeholder; nie wykonuje operacji | Niezaimplementowane; email nie jest adresem konta |
| Wiadomości — wysyłanie / odbiór | Rzeczywiste REST i WS, nonce retry, autoryzacja scope | Pending send i retry/discard; brak automatycznego odtwarzania niejednoznacznego zapisu po 5xx | Podłączone |
| Historia / synchronizacja | GET historii + WS/replay + snapshot na reconnect | Pobierana jest tylko najnowsza strona 100; brak load-earlier i wykorzystania cursor | Częściowo — starsza historia niedostępna |
| Edycja / usuwanie | PATCH/DELETE; kompaktowy event edycji rozwiązywany przez autoryzowany GET | Tombstones i wersja chronią przed wskrzeszeniem oraz spóźnionym starszym wynikiem | Naprawione; realny peer-edit sprawdzany w D |
| Emoji | Picker wstawia Unicode do treści; API reakcji istnieje | Brak UI przydzielania/odbioru reakcji do wiadomości; nie mylić z pickerem emoji | Reakcje niepodłączone |
| Załącznik send / receive / download | Prepare/PUT/complete/status + autoryzowany GET, streaming i SHA256/size | Download na żądanie, bez fetch każdego pliku przy historii; UI przedstawia tylko pierwszy attachment | Jeden załącznik podłączony, multi-attachment niepełne |
| Przyjaciele / DM | Rzeczywiste żądanie, accept i tworzenie/lista DM | Toast nowego requestu; brak pełnego panelu incoming/outgoing, remove/block | DM podłączone, zarządzanie relacjami częściowe |
| Pokoje / communities / invites / role | Bogaty backend istnieje | Brak odpowiednich widoków; Meetings jest placeholderem | Niepodłączone w obecnym kliencie |
| Powiadomienia | Nowa incoming wiadomość i deduplikacja w modelu UI | Dźwięk/OS notification zależą od lokalnej platformy; brak weryfikacji hostowych powiadomień | Logika jednostkowa; OS NOT RUN |
| Odczyt / unread | GET i PUT istniejącego read-state + own-user event | Canonical counts przy login/reconnect; przy błędzie PUT odtworzenie; pełna kolejka nie zeruje licznika | Naprawione |
| Rozmowy głosowe | REST stan call i token, Native LiveKit | Join wymaga lokalnej zgody; hangup odcina media niezależnie od zatkanej kolejki historii | Sygnalizacja i transport sprawdzane w D; fizyczny mikrofon NOT RUN |
| Mute / wybór mikrofonu | Mute steruje nagrywaniem PlatformAudio; wybór urządzenia nie jest przekazywany | Używany systemowy mikrofon domyślny; brak dowodu fizycznego mute i odtwarzania | Częściowo / sprzęt NOT RUN |
| Wideo / screen share | Native track, świadome uruchomienie capture, cancel/unpublish | Windows/X11 cały desktop; Wayland portal/system audio/multi-monitor i równoczesna camera+screen niepełne | Transport kod/test syntetyczny; capture fizyczne NOT RUN |
| Reconnect | Backoff, heartbeat watchdog, refresh gate, sequence/replay i snapshot | Utrata API sprawdzana przez własny restart; nie wyłączano fizycznej sieci ani produkcji | Zakres dowodu w D; crash SFU odróżniony od close/rejoin |

### Kod demonstracyjny i lokalny

`DemoAuth`/`DemoBackend` i preview examples służą jawnym testom/preview; produkcyjny `main.rs` używa Hub/AuthAdapter/ChatAdapter. `backend-preview` używa rzeczywistego API i tych adapterów, jedynie renderer i credential vault są zastępowane fixture. Local profile image/email/theme oraz Meetings i dialogi niepodłączonych operacji nie są dowodem połączenia z backendem. Nie wprowadzono mock fallback przy niedostępności API.

## B. Problemy, poprawki i rekomendacje

Lokalizacje są nazwą pliku i funkcją (stabilniejsze od przesuwających się linii). Finalne numery linii oraz diff można sprawdzić w zmienionych plikach.

| ID / priorytet | Moduł i lokalizacja | Przyczyna → wpływ | Poprawka / dalszy krok |
| --- | --- | --- | --- |
| I01 High | `network/api.rs::request` | Refresh tylko dla GET lub nonce; PATCH/DELETE/PUT zwracały 401 po wygaśnięciu JWT mimo aktywnej sesji | Jedno ponowienie po **jawnej 401**, wspólny single-flight gate; brak retry po 5xx/timeout |
| I02 High | `network/api.rs:584::logout`, `backend.rs:1439::AuthAdapter::logout`, `login.rs:25` | Wygasły JWT wysyłany do logout; 401 błędnie uznawane za sukces; adapter ignorował błąd i nie śledził zadania → niepotwierdzone unieważnienie sesji | Refresh przed przechwyceniem credentials; każda nieudana revocation zgłaszana, także przez feedback strony logowania; lokalne czyszczenie trwałe; zadanie śledzone, stare konto nie może wylogować nowego |
| I03 High | `backend.rs::remote_event` | Kompaktowa `message.updated` deserializowana jak pełna wiadomość → peer edit pomijany | Canonical GET `/messages/{id}`, kontrola deleted/scope/tombstone; bez zmiany serwera/event schema |
| I04 High | `backend.rs:688::snapshot`, `1038::sync_unread`, `1582::mark_read`, `execute(Read)` | Snapshot ustawiał unread=0, zachowywał nieprawdziwy lokalny count; pełna kolejka gubiła read; peer delete nie poprawiał licznika; nowy event mógł podwoić count po snapshot | Canonical read-state przy snapshot, nowej incoming i deletion; `UnreadChanged`, own-user read event, readback po PUT także przy błędzie, zerowanie dopiero po przyjęciu do kolejki. Realny test ukrytej rozmowy odtworzył i potwierdził usunięcie błędu |
| I05 Medium | `backend.rs::remote_event(presence.changed)` | Każdy presence/heartbeat uruchamiał pełne friends/DM/history fetch → O(liczby rozmów) żądań na zdarzenie | Cache conversation→peer i samo `PresenceChanged`, bez HTTP; idle mapowany do Away |
| I06 Medium | `backend.rs::authenticated`, `request_refresh` | Reconnect nie odtwarzał canonical UI; burst eventów kolejkuje redundantne snapshoty | Refresh po `connected`, resync i błędzie odbioru; coalescing oczekującego refresh |
| I07 Medium | `profile.rs::on_profile_select_status`, `main.rs`, `Hub::update_presence` | Status był wyłącznie lokalny → inni widzą zły status | Istniejąca komenda WS; prawidłowe invisible; odtworzenie wyboru po reconnect i reset po logout |
| I08 Medium | `backend.rs::upsert_message` | Spóźniona odpowiedź HTTP może zastąpić nowszą edycję RT | Porównanie canonical updated_at/created_at; tombstone pozostaje nadrzędny |
| I09 Medium | `rtc.rs`, pętla RoomEvent | UI pozostawało connected podczas SDK reconnect | Obsługa Reconnecting/Reconnected; retry nadal realizuje SDK. Crash SFU/urządzenia wymagają osobnej weryfikacji |
| I10 Low | `main.rs::on_profile_sync_name` | PATCH i lokalny zapis na każdy znak → nadmiar operacji i kolejka | Debounce sieci 400 ms z kontrolą epoch; lokalny zapis nadal na znak |
| I11 High | `backend.rs:688::snapshot`, pętla history | Canonical deleted row był tylko pomijany, bez tombstone; równoległy replay starego created mógł ponownie dodać usuniętą wiadomość po relogin | Snapshot rejestruje canonical tombstones, a nowszą canonical edycję wprowadza do revision cache. Test rzeczywistego UI nie przechodził przed poprawką i przechodzi po niej |
| R01 High | `backend.rs:688::snapshot`, GET `messages?limit=100` | Ignorowany `next_cursor` → brak gwarancji pełnej starszej historii; replay może dodać część starszych rekordów, ale nie zastępuje paginacji | Pozostało: UI i adapter load-earlier/cursor; backend już ma paginację. Nie zastąpiono tego nieograniczonym preloadem całej bazy |
| R02 Medium | `backend.rs::message`, `chat.rs::Message` | Model UI ma Option jednego pliku, backend Vec attachments → ukryte kolejne pliki | Pozostało: model/widok wielu attachmentów; backend bez zmian |
| R03 High | `rtc.rs::connect`, `devices.rs`, ustawienia audio | Wybrany mikrofon nie trafia do PlatformAudio → nagrywa urządzenie domyślne | Pozostało: jawne mapowanie urządzeń i testy na Windows/Linux, bez przypadkowego otwierania sprzętu podczas audytu |
| R04 Medium | `profile.rs`, `ProfileAccountDialog`, `main.rs` | Avatar/email lokalne; hasło/usunięcie placeholder; brak pełnego ACK/error formularza | Pozostało: remote avatar przez istniejące uploads/users API, change-password UI, feedback potwierdzenia/rollback; email/account-delete/recovery wymagają zakresu domenowego |
| R05 Medium | `api.rs::resume_upload`, `uploads.py::prepare` | Utrata odpowiedzi prepare nie pozwala odzyskać upload ID; powtórzenie tworzyłoby duplikat | Klient bezpiecznie nie ponawia niejednoznacznego prepare; użytkownik ma discard. Pozostało: zgodna wstecznie idempotencja prepare / wyszukanie operacji po kluczu |
| R06 Medium | Snapshot / model wiadomości / worker RT | Snapshot jest sekwencyjny per DM; cache/tombstones rosną w długiej sesji; RT canonical GET może chwilowo zatrzymać konsumpcję | Pozostało: pomiar dużej historii, leniwe strony, ograniczone równoległe fetch i cache. Obecne kolejki i semafory ograniczają burst, ale nie dowodzą braku wycieku w wielodniowej sesji |
| R07 Low | `network/realtime.rs::retry_delay` | Deterministyczny backoff bez jitter → ryzyko burst przy masowym restarcie | Rekomendacja: jitter z zachowaniem Retry-After; lokalny restart nie jest testem obciążenia całej populacji |
| R08 Medium | `screenshare/Cargo.lock`, `livekit-net 0.1.3`, zależność `native/proxy.rs::connect_ws` | SDK sprawdza HTTP_PROXY/HTTPS_PROXY, ignoruje NO_PROXY → lokalne SFU przez niewłaściwy proxy, native connection fail | Nie zmieniono zależności ani globalnego proxy. Test ograniczony do własnych loopback origins wykonał się z pustym HTTP_PROXY/http_proxy **tylko dla tego procesu**, z zachowaniem HTTPS proxy/CA i konfiguracji rodzica. Produkcyjna obsługa proxy exclusions wymaga poprawki upstream lub wspieranego transportu |

Pozostałe lokalizacje: `network/api.rs:655` (I01), `backend.rs:918` (I03/I05), `backend.rs:637` i `421` (I06), `profile.rs:518`/`main.rs:185`/`backend.rs:432` (I07), `backend.rs:851` (I08), `rtc.rs:206` (I09), `main.rs:169` (I10), `backend.rs:800` (R02), `rtc.rs:95` (R03), `profile.rs:388`/`ui/profile.slint:207` (R04), `network/api.rs:967`/`server/src/orbitchat/api/uploads.py` (R05), `backend.rs:688`/`network/realtime.rs:169` (R06), `network/realtime.rs:148` (R07). Ścieżki bez prefiksu są względem `screenshare/src/`.

Nie znaleziono potwierdzonego problemu Critical w zbadanych ścieżkach. Nie oznacza to gwarancji braku luk poza zakresem testów.

### Bezpieczeństwo

Backend kontroluje JWT algorithm/issuer/audience/typ i sesję w bazie, revocation, expiry i password epoch; klient nie jest źródłem uprawnień. Edycja/usuwanie, pokoje/kanały i pliki mają kontrole autora/scope/relacji/permissions; testy cross-account są wymagane dla uznania integracji. Refresh families i reuse detection istnieją; nie dodano drugiego mechanizmu tokenów.

Redirecty requestów klienta są wyłączone, origin upload/media weryfikowany, payload JSON ograniczony, pliki weryfikowane po size/hash. Access token jest w pamięci, zapamiętana refresh-cookie w chronionym vault; login preferences nie zawierają hasła. Backend loguje route template/status/request ID; diagnostic API klienta przyjmuje tylko kody i metadane techniczne. Błędy SDK są sanitizowane zamiast kopiowania tokenizowanych adresów. Testy używają losowych syntetycznych kont; artefakty nie powinny zawierać JWT/cookies/passwords.

W produkcji należy potwierdzić TLS/WSS, reverse proxy/origins, secret rotation i systemowy vault. W fixture scanner nie był aktywny: `ready`/hash **nie** oznacza pliku wolnego od malware; `not_scanned` jest odrębnym stanem. Nie osłabiono kontroli dostępu, TTL produkcji, cookies ani walidacji, aby zaliczyć testy.

## C. Brakujące możliwości backendu

| Potrzeba | Backend teraz | Warstwa i status |
| --- | --- | --- |
| Refresh przed mutation/logout | Pełny auth/refresh/logout już istniał | Naprawiono frontend; żadnego nowego endpointu |
| Peer edit / unread / presence / reconnect | Canonical GET, read-state, WS/replay/outbox już istnieją | Naprawiono adaptery; kontrakt kompatybilny |
| Starsza historia / wiele plików / reakcje / communities / avatar | API już istnieją | Brak frontendu, nie potrzeba duplikatów backendu; pozostają prace UI |
| Bezpieczne wznowienie utraconego prepare | Brak idempotency key/odzyskania ID dla `uploads/prepare` | Proponowane rozszerzenie istniejącej operacji, **nie zaimplementowano** migracji ani publicznej zmiany API |
| Scope przy usunięciu wiadomości spoza załadowanej strony | `message.deleted` zawiera ID i czas, bez scope | Znane ID rozwiązywane lokalnie; nieznane wywołują coalesced snapshot. Opcjonalny scope poprawiłby koszt synchronizacji, **nie dodano go** do kontraktu |
| Email konta / recovery / usunięcie konta | Brak odpowiednich operacji w OpenAPI 0.8.0 | Wymaga obu warstw i zasad własności/retencji/reautoryzacji; lokalny email nie jest wymaganiem istniejącego backendu |
| Zmiana hasła / zarządzanie sesjami | Endpointy już istnieją | Praca frontendu; nie dodawać nowych odpowiedników |
| Osobny voice/video server / mute endpoint | LiveKit zapewnia media, backend call state/grants już istnieją | Nie dodawać duplikatu SFU/signaling; mute/capture to kontrola lokalnego źródła |

## D. Testy rzeczywiste i ograniczenia

Zestaw backendu i native acceptance wykonywano kolejno na tej samej bazie: jednoczesne uruchomienie API/outbox podczas pytest mogłoby zakłócić fixture. Testy niezależnych syntetycznych kont mogły współdzielić działające API, ale restart przeprowadzono po ich zakończeniu. Końcowe procesy zakończyły się kodem 0.

| Sprawdzenie | Wynik rzeczywisty | Artefakt |
| --- | --- | --- |
| Ruff format, Ruff lint, Pyright, pełne pytest z coverage | **PASS**: 338 testów, 564,09 s; 97,80% line+branch coverage, wymagane 90%; 198 bez markera integration + 140 integration | `artifacts/integration-audit/backend-verified.log` |
| Rust workspace all-targets | **PASS**: 300 wykonań testów, 0 FAIL, 8 domyślnie ignored, 30 binariów testowych. Examples powtarzają część modułów, więc nie są to 300 unikalnych scenariuszy | `artifacts/integration-audit/client-completion.log` |
| Dwa konta, rzeczywiste API/WS/PostgreSQL/Redis/MinIO/LiveKit token/call state | **PASS**: 1 named test, 2,07 s; refresh-cookie restore, friendship/DM, nonce retry, denied cross-account edit/delete/private file, >1 MiB i pusty plik, hash/size, presence, równoczesny PATCH/DELETE i tombstone | `artifacts/integration-audit/backend-live-contract.log` |
| Native SDK / rzeczywisty LiveKit | **PASS**: 1 test, 19,72 s; każdy peer odbiera ≥10 niezerowych zdekodowanych ramek PCM w obu cyklach, drugi po close/rejoin tej samej rozmowy | `artifacts/integration-audit/native-pcm-local.log` |
| Real AuthAdapter/ChatAdapter + Slint software renderer | **PASS**: login/history/render, server unread, peer edit, send/edit/delete, independent readback, tombstone relogin, hidden-conversation peer deletion/unread, logout oraz trzecie niepowiązane konto | `artifacts/integration-audit/ui-backend-complete.log` |
| Rzeczywiście wygasłe access JWT | **PASS**: TTL 60 s, skew 0, odczekanie 65 s; profile PATCH i message PATCH/DELETE po expiry; logout refresh i server session count 2→1 | `artifacts/integration-audit/expired-access-final.log` |
| Stop/start API przy aktywnych klientach | **PASS**: 17,22 s; odmowa żądania podczas outage, reconnect, zachowana historia, retry z tym samym nonce bez duplikatu | `artifacts/integration-audit/backend-restart.log`, `restart-controller.log` |
| Lokalna latency GET `/users/me` | p50 **4,49 ms**, p95 **6,42 ms**, max **10,49 ms**, 20 sequential samples (nearest-rank). Nie jest to benchmark produkcji ani obciążenia | `backend-live-contract.log` |
| Migracja uruchomionego API | `SELECT version_num FROM alembic_version` → **20261009_0013** | Odczyt wykonany przez psql w własnym kontenerze PostgreSQL |
| Git whitespace / zakres | `git diff --check` **PASS**; 15 plików, bez server/migration/CI/production config | Końcowy Git diff |

Po zakończeniu testów wykonano `docker compose -p orbitchat-audit-20261011 -f compose.test.yaml -f /tmp/orbitchat-integration-audit/compose.override.yaml --profile test down --volumes` oraz stop/remove własnego `orbitchat-audit-rust-runtime` (oba procesy exit 0). Usunięto wyłącznie kontenery, sieć i syntetyczne dane fixture tego audytu. Obrazy testowe, wyniki i cache kompilacji pozostawiono lokalnie. Kopia override w artefaktach to `compose.override.sanitized.yaml`, z ukrytym literalem credential testowego; nie jest wykonywalną konfiguracją. Właściwy tymczasowy override jest poza Git w `/tmp/orbitchat-integration-audit/`.

Full pytest wykorzystuje realne zależności integration, ale część testów jednostkowych i scenariuszy fault injection używa stubów. To nie dowodzi RTC audio; audio dowodzi osobny named Native PCM test. Restart sprawdza awarię procesu **API**, nie restart całej bazy, Redis, MinIO ani crash SFU. Reconnect/replay serwera obejmują także istniejące testy realtime; pojedynczy test restartu nie wymusza, aby każde zdarzenie powstało dokładnie podczas przerwy.

Cztery z ośmiu default ignored były następnie jawnie wykonane i zaliczone: contract, PCM, expiry, API restart. Pozostałe cztery: dwa systemowego keyringu, privileged updater restart i pacman/Arch installation — **NOT RUN**. Systemowy vault, Windows build/runtime, fizyczny mikrofon/mute/głośniki/kamera/screen, OS powiadomienia i file picker/save dialog — **NOT RUN**; dostępne jest jedynie Linux headless i Synthetic ADM. Brak dowodu pracy pod Wayland, reconnect po SFU crash, rzeczywistej utracie całego Internetu, dużych historii, multi-day leak i opóźnień produkcji. GitHub Actions nie uruchamiano i nie traktowano jako warunku ukończenia.

Przebiegi diagnostyczne zachowano w `artifacts/integration-audit/` (ignorowane przez Git): 198 testów backendu bez integration zaliczono; pierwszy pełny przebieg: 337 PASS, 1 FAIL, 97,80% coverage. FAIL był 403 proxy dla lokalnego LiveKit, skorygowany wyłącznie lokalnym NO_PROXY. Następny przebieg przerwano po ENOSPC wywołanym kopiowaniem warstw Docker VFS; nie jest dowodem regresji projektu.

Testy przed poprawkami: dwa transportowe testy Hub odtworzyły błąd kompaktowej edycji i unread, trzy API tests odtworzyły mutation-refresh i oba przypadki logout. Osobne błędy środowiska: brak FFmpeg, brak wpisu UID 1000 w passwd, a następnie zbyt szerokie uprawnienia `/tmp` jako home dla guardrail updatera. Przygotowano prawidłowy izolowany użytkownik/home 0700; **nie** osłabiono guardraila. Testy po tych zmianach należy oceniać oddzielnie od wcześniejszych nieudanych prób.

Rzeczywisty preview początkowo nie zaliczył deleted-history relogin; po canonical tombstone i śledzeniu logout task przeszedł. Rozszerzony preview wykazał następnie stale unread po peer-delete — `ui-unread-delete-before.log`; po read-state sync przeszedł `ui-backend-complete.log`. Pierwszy expiry test oczekiwał Message z DELETE, choć kontrakt daje 204; poprawiono **test** na Value + canonical GET, bez zmiany API. Pierwszy Native PCM nie połączył się wskutek SDK ignorującego NO_PROXY; wynik bez dostosowania testowego procesu pozostaje **FAIL**, a późniejsze PCM PASS nie oznacza naprawienia produkcyjnej obsługi proxy exclusions.

Obrazy MinIO/mc przypięte w Compose były niedostępne z dostępnego registry. Fixture używała zweryfikowanego digest `bitnamilegacy/minio@sha256:a26e42a4d6550d2fb7708c8ceefc60474b42c124b6f3273a081721ddf1d86b20`, z tą samą wersją upstream `RELEASE.2025-04-22T22-12-26Z`; bucket utworzył rzeczywisty Python MinIO SDK zamiast mc. Nie zmieniono produkcyjnego Compose. HTTPS downloady używały dostarczonej CA; nie wyłączano weryfikacji TLS/GPG i nie obchodzono odmowy dostępu do zewnętrznych domen.

## E. Zmiany i ryzyko regresji

- `screenshare/src/network/api.rs`: refresh mutacji i logout, 4 testy odrzucenia/replay/revocation.
- `screenshare/src/backend.rs`: canonical edit/tombstones, stale-version guard, read-state i peer-delete, kolejka read, logout tracking/feedback, presence cache/status, reconnect/coalescing; regresje i aktualizacja fixture zgodnie z realnym kontraktem.
- `screenshare/src/chat.rs`: UnreadChanged i status Away; kompatybilna wewnętrzna komunikacja UI, nie zmiana API serwera.
- `screenshare/src/main.rs`, `src/profile.rs`, `ui/app.slint`: status callback i debounce nazwy z epoch.
- `screenshare/src/login.rs`: odbiór asynchronicznego feedback niepotwierdzonej revocation po logout.
- `screenshare/src/rtc.rs`: stany SDK reconnect.
- `screenshare/tests/backend-live.rs`: dodatkowe testy expiry/restart, rzeczywista presence/concurrent edit-delete/latency i zamknięcie/rejoin Native PCM.
- `screenshare/examples/backend-preview.rs`: canonical unread, peer edit/delete, regresja tombstone i ukrytej rozmowy w rzeczywistych adapterach Slint.
- `screenshare/README.md`, `tests/BACKEND_LIVE.md`, `docs/coordination/client.md`, `docs/coordination/client-contract-requests.md`, ten raport: wymagania Clang/FFmpeg, procedury, dowody i zgodne wstecznie rekomendacje.

Nie zmieniono `server/**`, migracji, publicznego OpenAPI/realtime, produkcyjnych portów/sekretów, release podpisów ani GitHub Actions. API 401 ponawia się tylko raz: bezpieczeństwo wynika z istniejącej autoryzacji **przed** mutation; nie ma retry po błędzie, który mógł nastąpić po zatwierdzeniu transakcji. Edycja RT dodaje canonical GET; snapshot i nowa incoming/deletion dodają read-state GET, jednocześnie presence przestaje wielokrotnie pobierać historię. Unknown deleted ID używa coalesced refresh, ponieważ kontrakt nie zawiera scope. Te żądania i sekwencyjny preload są ważne przy przyszłych testach skali.

## F. Wynik końcowy

**Integracja podstawowego DM jest gotowa do dalszych testów akceptacyjnych w kontrolowanym środowisku; pełnej gotowości produkcyjnej wszystkich funkcji nie potwierdzono.** Po naprawach backend, klient i niezależne real-service acceptance mają wyniki PASS, w tym utrata API, wygaśnięcie JWT, cross-account authorization, pliki i audio SFU. Są to dowody wykonania, a nie jedynie obecność metod.

Pozostałe ograniczenia High (pełna starsza historia i wybór mikrofonu), niepodłączone avatar/reaction/community/account flows, proxy exclusions SDK oraz brak Windows/sprzęt/produkcyjnego TLS i wielodniowego load test wykluczają uczciwą deklarację „wszystkie funkcjonalności działają”. Przed szerokim udostępnieniem należy dokończyć frontowe braki, wykonać Windows i fizyczne media, sprawdzić produkcyjny vault/TLS/origins/scanner oraz potwierdzić paginację i zachowanie przy długiej sesji. Nie trzeba budować nowego API wiadomości, reakcji, pokojów ani serwera voice/video.

## Test Evidence

Dokładne komendy i środowiska poniżej; wszystkie wpisy są self-reported. Pełne logi i kopia lokalnych Dockerfile/override znajdują się w `artifacts/integration-audit/` (nie w Git). `restart-controller.py` zawiera faktycznie wykonany kontroler własnego API. Przy powtórzeniu należy utworzyć świeży katalog sygnałów i własny projekt Compose; nie używać produkcyjnych usług.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check --no-cache .; pyright; pytest -q -W error -p no:cacheprovider -m \"not integration\"",
      "environment": "Python 3.12 test image, 198 unit/contract tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-baseline.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "DISABLE_TELEMETRY=1 docker compose -p orbitchat-audit-20261011 -f compose.test.yaml -f /tmp/orbitchat-integration-audit/compose.override.yaml --profile test run --no-deps --rm backend-test sh -ec 'ruff format --check --no-cache .; ruff check --no-cache .; pyright; pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90'",
      "environment": "Owned PostgreSQL/Redis/MinIO/LiveKit; initial override missing backend-test NO_PROXY",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-full.log",
      "reason": "337 passed, 1 failed: local LiveKit validation incorrectly routed through proxy, HTTP 403"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "DISABLE_TELEMETRY=1 docker compose -p orbitchat-audit-20261011 -f compose.test.yaml -f /tmp/orbitchat-integration-audit/compose.override.yaml --profile test run --no-deps --rm backend-test sh -ec 'ruff format --check --no-cache .; ruff check --no-cache .; pyright; pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90'",
      "environment": "Owned fixture, Docker VFS exhausted disk during concurrent image/container creation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-full-final.log",
      "reason": "Interrupted after ENOSPC; invalid environment run, not accepted as project regression"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "DISABLE_TELEMETRY=1 docker compose -p orbitchat-audit-20261011 -f compose.test.yaml -f /tmp/orbitchat-integration-audit/compose.override.yaml --profile test run --no-deps --rm backend-test sh -ec 'ruff format --check --no-cache .; ruff check --no-cache .; pyright; pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90'",
      "environment": "Corrected local proxy exclusions and available disk; actual services, Python 3.12",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-verified.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Preliminary owned Rust images; missing Fontconfig/Clang 21/FFmpeg and invalid fixture UID/home",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/client-baseline.log; client-first-run.log; client-regressions-before.log; client-final.log",
      "reason": "Dependency/compiler and test-account environment errors corrected; security guardrails unchanged"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/workspace/OrbitChat/screenshare/target/debug/deps/screenshare-025d58a450564a60 --nocapture; /workspace/OrbitChat/screenshare/target/debug/deps/screenshare-6b578292625cea23 --nocapture",
      "environment": "Pre-fix binaries in owned Docker fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/client-confirmed-before.log",
      "reason": "Five new API/Hub regressions reproduced; additional missing-FFmpeg fixture failures separated"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; secure owned home /home/audit 0700",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/client-completion.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_backend_contract -- --ignored --nocapture --test-threads=1",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; real disposable API and storage",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-live-contract.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; inherited HTTP proxy",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/native-pcm.log",
      "reason": "Pinned SDK native WS ignores NO_PROXY; no local SFU connection"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit -e HTTP_PROXY= -e http_proxy= orbitchat-audit-rust-runtime cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; process-scoped local HTTP proxy exception only; parent and HTTPS proxy/CA retained",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/native-pcm-local.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; pre-canonical-tombstone code",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/ui-backend-preview.log",
      "reason": "Deleted-history relogin assertion failed; fixed canonical tombstones and tracked logout"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; additional hidden-conversation peer-delete regression before fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/ui-unread-delete-before.log",
      "reason": "Deleted incoming message left stale unread count; fixed canonical read-state sync"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit orbitchat-audit-rust-runtime cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; actual AuthAdapter/ChatAdapter and headless Slint pixels",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/ui-backend-complete.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit -e SCREENSHARE_TEST_SHORT_TTL=1 orbitchat-audit-rust-runtime cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live expired_access_mutations_and_logout -- --ignored --nocapture --test-threads=1",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; disposable JWT TTL 60s, skew 0",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/expired-access.log",
      "reason": "Added test incorrectly expected Message from DELETE 204; corrected test to Value plus canonical GET"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e HOME=/home/audit -e SCREENSHARE_TEST_SHORT_TTL=1 orbitchat-audit-rust-runtime cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live expired_access_mutations_and_logout -- --ignored --nocapture --test-threads=1",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; disposable JWT TTL 60s, skew 0; 180s outer deadline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/expired-access-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost python3 artifacts/integration-audit/restart-controller.py",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault; controlled stop/start of owned api-test only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-audit/backend-restart.log; restart-controller.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — isolated_secret_service_roundtrip / isolated_profile_keyring_restart_phase / real_user_restart_discards_root_home_and_privileged_environment / actual_pacman_install_start_rollback_interruption_and_uninstall",
      "environment": "Linux x86_64; owned Docker fixture; Rust 1.99, Clang 21, native LiveKit/WebRTC; no devices/display; guarded loopback service origins; MemoryVault",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Four remaining ignored tests require isolated unlocked keyring/session bus or fresh privileged/Arch guest; not available in the fixture"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets; real-service acceptance",
      "environment": "Windows host/runner unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Only Linux executor available; no Windows runtime proof"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN — physical microphone/mute/playback/camera/screen, OS notifications and file picker/save acceptance",
      "environment": "Host devices/display/session bus not mounted; root AGENTS.md requires headless",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Synthetic PCM and software window do not establish physical-device/OS integration"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "infrastructure",
      "command": "NOT RUN — production TLS/origins/vault/scanner, SFU crash recovery, full Internet loss, multi-day load/leak acceptance",
      "environment": "Owned disposable local services only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No production credentials/configuration or physical network manipulation; not implied by local restart/PCM"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN — GitHub Actions",
      "environment": "Local audit requested",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Explicitly not a completion requirement"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "git diff --check",
      "environment": "integration a497ca990af2f33ee5453a81f57dc6bb31d053ee plus audit patch",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "working-tree diff"
    }
  ],
  "limitations": [
    "Self-reported evidence; logs and observed exit codes, no CI-produced attestation",
    "300 test executions include repeated modules in examples; 8 ignored by default, 4 subsequently executed explicitly",
    "Production proxy exclusion behavior remains uncorrected in the pinned SDK",
    "Remaining High: full older history and selected microphone; multiple attachments/avatar/reaction/community/account UI incomplete",
    "Windows, system credential vault, physical devices, production TLS/scanning and long-session/load acceptance not verified"
  ]
}
```
