> Ten dokument jest pełnym zapisem wcześniejszego audytu, przeniesionym z zachowanego raportu HTML. **Nie przeprowadzono ponownego audytu, skanowania kodu ani uruchomienia testów.** Wyniki odnoszą się wyłącznie do audytowanego commita `6e922008589deda3c8d8dbf97d18ec378219cdf6`, a nie do późniejszych zmian w `integration`. Potwierdzenia wykonania i ograniczenia zachowano poniżej; dawne rezultaty PASS nie są nowymi wynikami z etapu publikacji dokumentacji.

> Oryginalne odnośniki do `test-evidence.json`, `findings.json` i `audit-evidence.zip` zostały zastąpione odnośnikami do sekcji tego pliku. Wszystkie ustalenia są także zapisane w [CSV](backend-audit-2026-10-14.csv). Zachowane źródła prób i logi są umieszczone w załączniku 2, dzięki czemu dokument nie wymaga wcześniejszych lokalnych artefaktów.

OrbitChat — audyt backendu integration



# OrbitChat — audyt techniczny backendu

Gałąź integration · 14 października 2026 · stan pobrany przez git fetch w tej sesji

**Commit:** [`6e922008589deda3c8d8dbf97d18ec378219cdf6`](https://github.com/socir9/OrbitChat/commit/6e922008589deda3c8d8dbf97d18ec378219cdf6)  
Commit w repo: 2026-10-14 19:50:48 +02:00, Europe/Warsaw; Merge pull request \#189 from socir9/release/flint-android-0.2.23.

[A. Executive Summary](#A) · [B. Confirmed Bugs](#B) · [C. Security Issues](#C) · [D. Performance Bottlenecks](#D) · [E. Reliability & Scalability](#E) · [F. Code Quality & Architecture](#F) · [G. Top 10 Recommended Changes](#G) · [H. Implementation Plan](#H)

<a id="A"></a>

## A. Executive Summary

Backend ma rozsądną architekturę modularnego monolitu. Nie ma podstaw, aby proponować jego przepisanie na mikroserwisy. Najpoważniejsze problemy dotyczą spójności autoryzacji między REST i realtime, odwoływania dostępu w LiveKit oraz współbieżności i odzyskiwania stanu. Nie potwierdzono problemu Critical; dwa ustalenia Security o priorytecie High wymagają pierwszeństwa.

Raport zawiera 17 ustaleń: 12 Confirmed i 5 Likely. Confirmed oznacza dowód w aktualnym kodzie i/lub małej próbie — nie zaobserwowany incydent produkcyjny. Likely oznacza potwierdzony mechanizm, ale niezmierzoną skalę wpływu lub niezweryfikowane warunki wdrożenia. Hipotezy wymagające decyzji o polityce są opisane osobno, bez podnoszenia ich do listy potwierdzonych błędów.



**Pierwsze 5 zmian:** OC-01 (odbiorcy i dostęp realtime), OC-02 (LiveKit revocation), OC-03 (ciągłość replay/retencja), OC-04 (kolejność blokad ról), OC-05 (atomowy ReadState). OC-06 jest dodatkową szybką, niezależną poprawką o małym koszcie.



### Zakres i architektura faktycznie używanego backendu

Przegląd objął server/src/orbitchat, modele PostgreSQL i migracje, wybrane testy i kontrakty, compose oraz backendowe deploy/infra. Priorytet miały auth/session, permissions, message/read state/reactions, gateway/outbox, presence/typing, legacy upload i nowy multipart v2, cleanup, media/calls/evictions. Frontend nie był osobnym przedmiotem audytu; screenshare to klient SFU, nie serwer głosu. infra/network analizowano jako wsparcie konfiguracji, bez szczegółowego audytu całego narzędzia.

    REST / WebSocket → adaptery FastAPI → serwisy domenowe
                                       ├ PostgreSQL: sesje, uprawnienia, wiadomości, outbox, lease
                                       ├ Redis: PubSub, rate limits, obecność, typing
                                       ├ MinIO: bezpośredni POST/part PUT, prywatne pobrania
                                       └ LiveKit: granty pokojów, webhook, durable eviction
    Po commit: OutboxPublisher → Redis → gateway użytkownika
    Multipart v2: prepare → signed parts → finalize 202 → worker + lease → READY

ApplicationResources tworzy jeden zestaw workerów na proces API. PostgreSQL jest źródłem prawdy i trwałą kolejką; Redis przechowuje stan efemeryczny i kanał dystrybucji. Historyczny checkout work miał inny commit (5d4f510…), dlatego po fetch utworzono osobny worktree bez zmiany plików użytkownika. Wszystkie numery linii i odnośniki są związane z powyższym SHA.

### Co jest dobrze zaimplementowane

- JWT ma wymuszony HS256, issuer/audience, wymagane claims i typ access; REST sprawdza aktualny stan konta oraz DeviceSession, a WS ma cykliczną walidację sesji i guard wygaśnięcia tokena.
- Refresh tokeny są losowe, przechowywane jako hash, rotowane pod lockiem; reuse odwołuje rodzinę sesji. Hasła używają Argon2 i to_thread, a login/rejestracja mają ograniczenia liczby prób.
- Permissions są sprawdzane po stronie serwera; istnieją hierarchie ról, reguły timeout i batched load_permission_contexts. Wyszukiwanie wiadomości ogranicza wyniki do dostępnych scope i escapuje LIKE; nie znaleziono konkretnego SQL injection w zbadanych ścieżkach.
- Message create ma unikalną idempotency i INSERT ON CONFLICT; załączniki wymagają właściciela, READY, zgodnego scope i braku wcześniejszego użycia. Outbox zapisuje zdarzenie w tej samej transakcji co zmianę domenową.
- Legacy upload weryfikuje długość/hash na dysku i publikuje zweryfikowane bajty pod unikalnym kluczem. Multipart ma trwały intent, lease token, heartbeat i fencing; digest jest strumieniowy. Pobrania zamykają SQL session przed strumieniem oraz HTTP response po anulowaniu.
- WS ma bounded outgoing queue i detekcję slow consumer; outbox sortuje odbiorców i publikuje w uporządkowanym strumieniu. To model co najmniej jednokrotnej publikacji z deduplikacją, nie exactly-once.
- Produkcja odrzuca domyślne sekrety i wymaga publicznego TLS; przykładowy Compose izoluje wewnętrzne usługi, API działa bez uprawnień root i ma read_only. MinIO używa bucket-scoped policy. Nie uznano przykładowych haseł testowych za wyciek produkcyjny.
- Brak AV, brak limitu wielkości/łącznych quota zwykłych załączników i stan not_scanned są jawnie zamierzoną polityką. Nie proponuję przywracania skanera ani kwot pod pozorem naprawy błędu.

<a id="tabela-wszystkich-ustalen"></a>

### Tabela wszystkich ustaleń

Tabela przewija się poziomo. Szczegółowe dowody, scenariusze, ryzyka i kryteria sprawdzenia znajdują się w sekcjach B–F.



| ID | Priorytet | Kategoria | Lokalizacja: plik / funkcja / linie | Problem | Skutek | Rozwiązanie | Korzyść | Koszt | Pewność |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [OC-01](#OC-01) | High | Security | [`server/src/orbitchat/messages/service.py`: 129–149](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L129-L149) MessageService.channel\_scope<br>[`server/src/orbitchat/messages/service.py`: 483–597](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L483-L597) MessageService.create | create ponownie sprawdza uprawnienia autora, ale do outboxa zapisuje scope.recipients wyliczone wcześniej. | Użytkownik otrzymuje treść wiadomości utworzonej już po odebraniu VIEW\_CHANNEL. REST może jednocześnie zwracać mu 404. | Wyliczać odbiorców w chronionej transakcji zapisu; ustalić wspólną kolejność blokad i synchronizację z mutacjami członkostwa, ról oraz override. Przy publikacji/replay egzekwować aktualny dostęp lub wersję uprawnień. Zdarzenia niedostępne zastępować neutralnym tombstone, zachowując sequence. | Zamyka praktyczny wyciek między REST a realtime i utrzymuje spójne reguły dostępu. | Medium | Confirmed |
| [OC-02](#OC-02) | High | Security | [`server/src/orbitchat/moderation/evictions.py`: 107–151](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/moderation/evictions.py#L107-L151) voice\_access\_allowed / reconcile\_voice\_participants<br>[`server/src/orbitchat/auth/service.py`: 330–427](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/auth/service.py#L330-L427) logout / logout\_all / terminate\_session | Reconciliation sprawdza VIEW\_CHANNEL i CONNECT, pomija sid, stan konta, SPEAK/STREAM i ustawienia publikacji kanału. Logout nie zleca usunięcia z SFU. Reconciliation obejmuje wyłącznie pokoje voice. | Wylogowana lub pozbawiona prawa nadawania sesja może zachować wcześniej uzyskany dostęp w SFU; cofnięcie JWT API nie zamyka istniejącego połączenia medialnego. | Przy revoke sesji/konta zlecać durable eviction dla właściwych identity we wszystkich pokojach. W reconciliation walidować user+sid i aktualne źródła publikacji; usuwać uczestnika lub aktualizować granty SDK. Obsłużyć także kończenie/blokowanie direct call. | Cofnięcie dostępu staje się egzekwowalne również dla klienta ignorującego lokalne polecenie rozłączenia. | Medium | Confirmed |
| [OC-03](#OC-03) | High | Reliability | [`server/src/orbitchat/realtime/gateway.py`: 46–167](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L46-L167) load\_replay / RealtimeConnection.run<br>[`server/src/orbitchat/maintenance/service.py`: 91–110](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/maintenance/service.py#L91-L110) RetentionService.cleanup | load\_replay bada minimalną sequence i limit, ale nie ciągłość wszystkich zwróconych zdarzeń. Retencja usuwa po occurred\_at, nie po pozycji w strumieniu. | Reconnect dostaje sequence 1,3 bez resync, pomija zmianę 2 i może utrwalić niespójny stan klienta. | Sprawdzać pełną ciągłość replay względem after i stabilnego high-water mark. Przy każdej luce wysyłać resync\_required. Retencję prowadzić po trwałym czasie zapisu/publikacji lub usuwać wyłącznie prefiks sekwencji odbiorcy. | Wykrywalne odzyskiwanie stanu zamiast cichego pomijania zmian. | Medium | Confirmed |
| [OC-04](#OC-04) | High | Bug | [`server/src/orbitchat/communities/role_service.py`: 110–242](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/role_service.py#L110-L242) \_role\_for\_update / \_move\_role / update / delete<br>[`server/src/orbitchat/db/models.py`: 474–478](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L474-L478) ServerRole.\_\_table\_args\_\_ | create blokuje serwer, natomiast update/delete najpierw blokują różne role, a później aktualizują wspólny porządek i tymczasowe pozycje. | PostgreSQL przerywa jedną operację błędem 40P01; adapter nie zamienia go na bezpieczne ponowienie ani kontrolowany konflikt. | Wszystkie zmiany kolejności ról serializować tą samą blokadą serwera, nabytą przed blokadą roli; po jej uzyskaniu odświeżyć rolę i uprawnienia. Zachować spójną kolejność create/update/delete. | Eliminuje reprodukowalne awarie przy dwóch moderatorach/urządzeniach. | Small | Confirmed |
| [OC-05](#OC-05) | Medium | Bug | [`server/src/orbitchat/messages/service.py`: 1053–1089](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L1053-L1089) update\_read\_state<br>[`server/src/orbitchat/db/models.py`: 823–846](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L823-L846) ReadState.\_\_table\_args\_\_ | FOR UPDATE nie blokuje nieistniejącego markera. Dwie sesje widzą None i obie wykonują INSERT. | Jedno żądanie kończy się IntegrityError/500; synchronizacja stanu odczytu pomiędzy urządzeniami jest zawodna. | Zapewnić atomowy INSERT ON CONFLICT lub blokadę dla pary user+scope, także przed pierwszym zapisem. Aktualizacja ma monotonicznie zachowywać najnowszy (created\_at,id), bez cofania markera. | Poprawna inicjalizacja i synchronizacja między urządzeniami. | Small | Confirmed |
| [OC-06](#OC-06) | Medium | Bug | [`server/src/orbitchat/realtime/gateway.py`: 303–315](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L303-L315) \_receiver / \_send\_error<br>[`server/src/orbitchat/realtime/gateway.py`: 475–492](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L475-L492) \_send\_error | exc.errors(include\_input=False) zachowuje ctx.error będące ValueError; RealtimeError.model\_dump(mode="json") nie potrafi go serializować. | Komenda \{"op":"ack"\} bez sequence wywołuje PydanticSerializationError, nie wysyła invalid\_command i przerywa worker odbiornika. | Budować bezpieczną listę type/location/message jak dla REST lub użyć include\_context=False. Ograniczyć długość odbijanego request\_id również na ścieżce błędu. | Niepoprawne dane klienta nie zrywają prawidłowo uwierzytelnionej sesji. | Small | Confirmed |
| [OC-07](#OC-07) | Medium | Reliability | [`server/src/orbitchat/communities/channel_service.py`: 287–322](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L287-L322) delete<br>[`server/src/orbitchat/communities/server_service.py`: 187–214](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/server_service.py#L187-L214) delete | Cascade usuwa wiadomości i MessageAttachment, ale nie oznacza powiązanego StorageObject jako DELETED. Cleanup pomija READY; orphan sweeper zachowuje klucz nadal wskazany przez metadata. | Storage rośnie mimo usunięcia całej historii; pliki zostają dostępne właścicielowi znającemu upload\_id. Automatyczne odzyskanie miejsca nie następuje. | Przed cascade transakcyjnie oznaczyć wyłącznie pliki załączników usuwanych wiadomości jako DELETED i pozostawić durable zadania fizycznego usunięcia. Dla starych danych dodać ograniczony audyt READY bez referencji, z osobną polityką dla profili i nieprzypiętych uploadów. | Usunięcie kanału odzyskuje miejsce i realizuje spójną semantykę usunięcia danych. | Medium | Confirmed |
| [OC-08](#OC-08) | Medium | Reliability | [`server/src/orbitchat/communities/channel_service.py`: 221–285](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L221-L285) update / \_event\_and\_audit<br>[`server/src/orbitchat/communities/channel_service.py`: 434–448](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L434-L448) \_event\_and\_audit | channel.updated/override\_updated jest wysyłane tylko do użytkowników widocznych po zmianie, bez uwzględnienia wcześniejszego zbioru. | Klient polegający na realtime zachowuje stary kanał lub otwarte okno do ponownego pełnego odczytu; nie dostaje sygnału usunięcia dostępu. | Wyliczyć before i after w tej samej chronionej mutacji. Nowym/obecnym odbiorcom wysłać aktualizację; utraconym odbiorcom neutralne zdarzenie usunięcia widoku z ID, bez nowych danych prywatnego kanału. | Spójność list kanałów i szybsze czyszczenie lokalnego stanu po zmianie uprawnień. | Small | Confirmed |
| [OC-09](#OC-09) | Medium | Bug | [`server/src/orbitchat/presence/service.py`: 24–85](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/presence/service.py#L24-L85) presence\_session\_key / set / disconnect<br>[`server/src/orbitchat/realtime/gateway.py`: 494–525](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L494-L525) \_set\_initial\_presence / \_cleanup | Klucz presence identyfikuje user+device\_session, nie konkretne połączenie WS. Disconnect bezwarunkowo usuwa wspólny klucz. | Zamknięcie starszego połączenia oznacza aktywnego klienta offline aż do następnego heartbeat; podczas reconnect może też resetować ustawiony status. | Nadać połączeniom unikalne connection\_id i agregować żywe rekordy z TTL lub zastosować atomowy rejestr aktywnych połączeń sesji. Disconnect ma usuwać wyłącznie własny rekord. | Poprawny status przy reconnect, dwóch oknach i wielu połączeniach tego samego urządzenia. | Small | Confirmed |
| [OC-10](#OC-10) | Medium | Bug | [`server/src/orbitchat/realtime/gateway.py`: 358–377](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L358-L377) \_typing\_start<br>[`server/src/orbitchat/realtime/gateway.py`: 397–416](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L397-L416) \_typing\_timeout | Po cancel starego timera nowy timer jest zapisany pod tym samym key; finally starego timera bezwarunkowo pop usuwa nowy wpis. | Nowy timeout traci target i nie publikuje typing.stopped; cleanup może stracić uchwyt do aktywnego zadania. expires\_at ogranicza długotrwałość efektu w poprawnym kliencie. | W finally sprawdzać tożsamość timera/generację przed usunięciem wpisów lub dokończyć anulowanie starego zadania przed zastąpieniem. Zachować własność wszystkich zadań. | Deterministyczna obsługa typing i pełny cleanup zasobów. | Small | Confirmed |
| [OC-11](#OC-11) | Medium | Reliability | [`server/src/orbitchat/realtime/publisher.py`: 157–193](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/publisher.py#L157-L193) \_publish\_recipient<br>[`server/src/orbitchat/db/models.py`: 1002–1022](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L1002-L1022) OutboxEvent.publish\_attempts | publish\_attempts ma SMALLINT, ale jest zwiększany bez saturacji. Po 32767 próbach następna aktualizacja nie mieści się w int16. | Błąd następuje przed Redis publish; nawet po powrocie Redis zaległe zdarzenie blokuje kolejne zdarzenia tego odbiorcy. | Ograniczyć licznik do 32767, analogicznie do MediaEviction, lub zmienić typ na szerszy z kontrolą granicy. Starsze rekordy na granicy muszą odzyskać możliwość publikacji. | Recovery po długiej awarii nie wymaga ręcznej naprawy danych. | Small | Confirmed |
| [OC-12](#OC-12) | Medium | Performance | [`server/src/orbitchat/communities/server_service.py`: 216–230](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/server_service.py#L216-L230) list\_members<br>[`server/src/orbitchat/communities/common.py`: 71–89](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/common.py#L71-L89) member\_response | list\_members pobiera całą listę, a member\_response osobno pobiera User+Profile oraz role\_ids dla każdego członka. | Czas odpowiedzi, liczba round tripów i zajęcie połączenia rosną liniowo; endpoint nie ma paginacji. | Pobrać ServerMember+User+Profile jednym zapytaniem oraz role wszystkich wybranych członków drugim. Dodać paginację dla dużych serwerów z uwzględnieniem kontraktu klienta. | Obecnie przy świeżej sesji 5+2N zapytań; po dwóch zbiorczych odczytach danych około 6 łącznie z 4 odczytami autoryzacji. Dla N=100 algebraicznie 205→6; to liczba zapytań, nie zmierzony wzrost szybkości. | Small | Confirmed |
| [OC-13](#OC-13) | Medium | Performance | [`server/src/orbitchat/adapters/redis.py`: 74–80](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/adapters/redis.py#L74-L80) values\_for\_pattern<br>[`server/src/orbitchat/presence/service.py`: 48–89](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/presence/service.py#L48-L89) heartbeat / aggregate / \_publish | Każdy aggregate wyczerpuje scan\_iter(match=...) od początku do końca; MATCH nie jest indeksem. Broadcast wykonuje osobne publish dla kolejnych odbiorców. | Przy wielu sesjach koszt heartbeat zależy od całego keyspace, a czas odnowienia broadcast rośnie z liczbą odbiorców. Skala opóźnienia nie została zmierzona. | Utrzymywać per-user rejestr połączeń z expiry (np. ZSET + payloady lub hash z kontrolą TTL); agregować tylko rekordy danego użytkownika. Wysyłkę ephemeral wykonywać ograniczonym pipeline. | Zastępuje pracę proporcjonalną do globalnego K pracą proporcjonalną do własnych S sesji. Przy H heartbeat koszt skanów ma mechanizm O(H·K), a odczyt rejestru zależy od H·S; bez prognoz procentowych. | Medium | Likely |
| [OC-14](#OC-14) | High | Performance | [`server/src/orbitchat/realtime/outbox.py`: 46–87](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/outbox.py#L46-L87) enqueue\_events<br>[`server/src/orbitchat/messages/service.py`: 591–597](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L591-L597) create | Dla każdego zdarzenia istnieje osobny OutboxEvent z data JSON dla każdego użytkownika. Reakcje zawierają pełny snapshot wiadomości z listą reakcji. EventSequence każdego wspólnego odbiorcy jest blokowane aż do commit. | Duże kanały zwiększają WAL, storage, serializację i contention także między różnymi kanałami współdzielącymi użytkowników. Publisher obsługuje odbiorców kolejno. | Najpierw mierzyć fanout i zmniejszyć payload reakcji do wersjonowanych agregatów/delta, korzystając z paginowanego reaction\_users. Przy potwierdzonym limicie wydzielić współdzielony niezmienny payload + per-user delivery/sequence; zachować durable replay i ograniczoną konkurencję publikacji. | Dla R odbiorców i payloadu P samo logiczne data ma R·P bajtów na zdarzenie (bez indeksów/WAL). Przy K reakcjach snapshot rośnie O(K), więc jeden reaction event ma koszt payloadów O(R·K). Deduplikacja usuwa R kopii treści, ale per-user metadata pozostaje. | Large | Likely |
| [OC-15](#OC-15) | Medium | Performance | [`server/src/orbitchat/uploads/worker.py`: 45–64](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L45-L64) start / \_run / run\_once / claim<br>[`server/src/orbitchat/uploads/worker.py`: 66–81](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L66-L81) claim | Każdy proces uruchamia jeden \_run, który czeka na całą weryfikację przed kolejnym claim i cleanup. multipart\_verification\_concurrency=4 jest wspólnym limitem lease, nie lokalną pulą 4 zadań. | Przy jednej instancji małe pliki czekają za dużym plikiem, a anulowane/porzucone transfery czekają na cleanup. Dodanie instancji zwiększa liczbę readerów, ale ustawienie samego limitu nie. | Oddzielić ograniczony scheduler weryfikacji od cleanup. Dopuścić kontrolowaną liczbę lokalnych readerów w ramach istniejącego wspólnego limitu lease; mierzyć czas kolejki i rozważyć fair scheduling. | Usuwa blokowanie wszystkich małych zadań przez jedno duże. Nie obiecuje 4× throughput: korzyść zależy od storage, CPU SHA-256 i pasma. | Medium | Likely |
| [OC-16](#OC-16) | Medium | Quality | [`server/src/orbitchat/uploads/multipart.py`: 135–162](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/multipart.py#L135-L162) owned / \_authorize<br>[`server/src/orbitchat/uploads/multipart.py`: 226–253](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/multipart.py#L226-L253) response | Status/initialization multipart oraz cleanup i eviction wykonują zewnętrzne I/O po FOR UPDATE. W DM autoryzacja interactive blokuje oba wiersze User i pozostaje aktywna podczas list\_parts. | Powolny MinIO lub SFU wydłuża zajęcie puli i blokuje inne operacje. Status transferu jednego DM może blokować inne interakcje tych samych użytkowników. | Rozdzielić krótką walidację/claim, zewnętrzne I/O bez SQL connection, a następnie krótkie fenced finalize/reconcile. Dla statusu nie wykorzystywać mutacyjnej autoryzacji z lockami User przez całe I/O. Zdefiniować deadline i retry dla każdego etapu. | Przejrzyste granice odpowiedzialności i mniej oczekiwania na bazę podczas awarii zależności. | Medium | Likely |
| [OC-17](#OC-17) | Medium | Security | [`server/src/orbitchat/api/messages.py`: 90–160](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/api/messages.py#L90-L160) create\_direct\_message / create\_channel\_message<br>[`server/src/orbitchat/realtime/gateway.py`: 319–355](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L319-L355) \_handle\_command | Rate limiting istnieje dla auth/invite/media i typing broadcast, ale nie dla ogólnego message/reaction fanout, presence.update/heartbeat ani tworzenia licznych transferów. Slowmode kanału jest opcjonalne, domyślnie 0. | Uwierzytelniony członek może wywoływać dużo kosztownej pracy SQL/Redis i zwiększać outbox. Praktyczny próg odmowy usługi zależy od infrastruktury. | Wprowadzić limity liczby i równoległości operacji per user/session oraz globalny admission control oparty na backlog/pool pressure. Zachować idempotentne retry i rozsądny Retry-After; throttle komend efemerycznych przed kosztowną autoryzacją/fanout. | Ogranicza amplification i chroni współużytkowników podczas błędnego klienta lub nadużycia. | Medium | Likely |





<a id="B"></a>

## B. Confirmed Bugs

Poniższe błędy potwierdzono ukierunkowanymi próbami. Wyjątki wskazują rzeczywistą niepoprawną ścieżkę, ale część prób celowo wymusza rzadki przeplot; nie jest to pomiar częstości produkcyjnej.

### OC-03 · Replay początkowy przepuszcza luki wewnątrz strumienia

High · Reliability · Confirmed · koszt Medium

[`server/src/orbitchat/realtime/gateway.py`: 46–167](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L46-L167) load_replay / RealtimeConnection.run  
[`server/src/orbitchat/maintenance/service.py`: 91–110](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/maintenance/service.py#L91-L110) RetentionService.cleanup

      58          if after > current_sequence:
      59              return ReplayBatch([], current_sequence, "cursor_ahead_of_stream")
      60          minimum = await session.scalar(
      61              select(func.min(OutboxEvent.sequence)).where(OutboxEvent.recipient_user_id == user_id)
      62          )
      63          if current_sequence > after and (minimum is None or int(minimum) > after + 1):
      64              return ReplayBatch([], current_sequence, "events_no_longer_retained")
      65          rows = list(
      66              (
      67                  await session.scalars(
      68                      select(OutboxEvent)
      69                      .where(
      70                          OutboxEvent.recipient_user_id == user_id,
      71                          OutboxEvent.sequence > after,
      72                      )
      73                      .order_by(OutboxEvent.sequence)
      74                      .limit(limit + 1)
      75                  )
      76              ).all()
      77          )
      78          if len(rows) > limit:
      79              return ReplayBatch([], current_sequence, "replay_limit_exceeded")
      80          return ReplayBatch([outbox_event_envelope(event) for event in rows], current_sequence)

**Dowód i poziom potwierdzenia.** Próba retention_replay_internal_gap: RetentionService usunął 1 rekord; load_replay zwrócił \[1,3\], resync_reason=null.

**Scenariusz.** Zdarzenia 1 i 3 są świeże; 2 to późno dostarczony webhook z occurred_at sprzed 10 dni. Zdarzenie 2 zostaje opublikowane i usunięte przez retencję, chociaż leży pomiędzy świeżymi zdarzeniami.

**Przyczyna techniczna.** Czas domenowy webhooka nie musi rosnąć zgodnie z przydzielaniem sequence. Kontrola live \_queue_event sprawdza luki, ale run wysyła początkowy replay bez tej kontroli. Odczyty READ COMMITTED wymagają też spójnego ograniczenia high-water mark.

**Skutek.** Reconnect dostaje sequence 1,3 bez resync, pomija zmianę 2 i może utrwalić niespójny stan klienta.

**Rekomendowana naprawa.** Sprawdzać pełną ciągłość replay względem after i stabilnego high-water mark. Przy każdej luce wysyłać resync_required. Retencję prowadzić po trwałym czasie zapisu/publikacji lub usuwać wyłącznie prefiks sekwencji odbiorcy.

**Korzyść / sposób pomiaru.** Wykrywalne odzyskiwanie stanu zamiast cichego pomijania zmian.

**Możliwe skutki uboczne.** Więcej resync przy retencji; zmiana zegara retencji może dłużej utrzymywać spóźnione zdarzenia. Nie resetować event_sequences i nie udawać exactly-once.

**Weryfikacja naprawy.** Retencja między zdarzeniami, replay 1/3, brak końcowego zdarzenia, równoczesny enqueue i cleanup; klient ma zawsze dostać komplet ciągłego zakresu albo jawny resync.

### OC-04 · Równoczesne przestawianie ról prowadzi do deadlocku

High · Bug · Confirmed · koszt Small

[`server/src/orbitchat/communities/role_service.py`: 110–242](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/role_service.py#L110-L242) \_role_for_update / \_move_role / update / delete  
[`server/src/orbitchat/db/models.py`: 474–478](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L474-L478) ServerRole.\_\_table_args\_\_

     110      async def _role_for_update(self, role_id: UUID) -> ServerRole:
     111          role = await self.session.scalar(
     112              select(ServerRole).where(ServerRole.id == role_id).with_for_update()
     113          )
     114          if role is None:
     115              raise ApiError(404, "role_not_found", "Role not found")
     116          return role
     117  
     118      async def _move_role(self, role: ServerRole, requested_position: int) -> None:
     119          max_position = await self.session.scalar(
     120              select(func.max(ServerRole.position)).where(ServerRole.server_id == role.server_id)
     121          )
     122          highest = max_position or role.position
     123          desired = min(max(requested_position, 1), highest)
     124          old = role.position

**Dowód i poziom potwierdzenia.** Próba concurrent_role_move_deadlock na PostgreSQL 17.10: \[40P01, success\]; synchronizacja po faktycznym FOR UPDATE dwóch ról.

**Scenariusz.** Dwie transakcje blokują role A i B. Jedna przenosi A na pozycję 3, druga B na pozycję 1. Ich aktualizacje zakresów i tymczasowe pozycje wzajemnie na siebie czekają.

**Przyczyna techniczna.** Algorytm przesunięć zakłada wyłączny dostęp do porządku całego serwera, lecz lock pojedynczej roli tego nie zapewnia.

**Skutek.** PostgreSQL przerywa jedną operację błędem 40P01; adapter nie zamienia go na bezpieczne ponowienie ani kontrolowany konflikt.

**Rekomendowana naprawa.** Wszystkie zmiany kolejności ról serializować tą samą blokadą serwera, nabytą przed blokadą roli; po jej uzyskaniu odświeżyć rolę i uprawnienia. Zachować spójną kolejność create/update/delete.

**Korzyść / sposób pomiaru.** Eliminuje reprodukowalne awarie przy dwóch moderatorach/urządzeniach.

**Możliwe skutki uboczne.** Zmiany kolejności będą celowo serializowane w jednym serwerze. Blokadę rodzica trzeba nabywać jako pierwszą, inaczej zostanie tylko przeniesione miejsce deadlocku.

**Weryfikacja naprawy.** Dwa równoczesne reorder, create+reorder, delete+reorder; końcowe pozycje unikalne i zwarte, brak 40P01, uprawnienia sprawdzane po uzyskaniu locka.

### OC-05 · Pierwszy równoczesny zapis ReadState kończy się konfliktem unikalności

Medium · Bug · Confirmed · koszt Small

[`server/src/orbitchat/messages/service.py`: 1053–1089](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L1053-L1089) update_read_state  
[`server/src/orbitchat/db/models.py`: 823–846](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L823-L846) ReadState.\_\_table_args\_\_

    1066              .with_for_update()
    1067          )
    1068          now = datetime.now(UTC)
    1069          if read_state is None:
    1070              read_state = ReadState(
    1071                  user_id=context.user.id,
    1072                  direct_conversation_id=scope.conversation_id,
    1073                  channel_id=scope.channel_id,
    1074                  scope_key=scope.key,
    1075                  last_read_message_id=target.id,
    1076                  last_read_at=now,
    1077              )
    1078              self.session.add(read_state)
    1079              await self.session.flush()
    1080          elif read_state.last_read_message_id is not None:
    1081              current = await self.session.get(Message, read_state.last_read_message_id)
    1082              if current is not None and (current.created_at, current.id.int) >= (
    1083                  target.created_at,
    1084                  target.id.int,
    1085              ):
    1086                  return self._read_response(read_state)

**Dowód i poziom potwierdzenia.** Próba first_read_state_race z barierą po rzeczywistym SELECT: \[IntegrityError, success\]. Nie utracono wiadomości; utracona jest poprawna odpowiedź jednej operacji.

**Scenariusz.** Dwa urządzenia po raz pierwszy oznaczają ten sam kanał jako przeczytany przed istnieniem wiersza read_states.

**Przyczyna techniczna.** Lock wiersza istniejącego chroni kolejne aktualizacje, lecz nie chroni tworzenia. Unikalny indeks zapobiega duplikacji danych, ale wyjątek pozostaje nieobsłużony.

**Skutek.** Jedno żądanie kończy się IntegrityError/500; synchronizacja stanu odczytu pomiędzy urządzeniami jest zawodna.

**Rekomendowana naprawa.** Zapewnić atomowy INSERT ON CONFLICT lub blokadę dla pary user+scope, także przed pierwszym zapisem. Aktualizacja ma monotonicznie zachowywać najnowszy (created_at,id), bez cofania markera.

**Korzyść / sposób pomiaru.** Poprawna inicjalizacja i synchronizacja między urządzeniami.

**Możliwe skutki uboczne.** ON CONFLICT musi zachować bieżący marker, jeśli retry niesie starszą wiadomość; nie emitować mylącego read_state.updated dla cofnięcia lub no-op.

**Weryfikacja naprawy.** Dwa pierwsze markery i starszy/nowszy target równocześnie: obie odpowiedzi kontrolowane, jeden rekord, końcowy marker najnowszy, spójny outbox.

### OC-06 · Niepoprawna komenda WS powoduje błąd serializacji zamiast odpowiedzi

Medium · Bug · Confirmed · koszt Small

[`server/src/orbitchat/realtime/gateway.py`: 303–315](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L303-L315) \_receiver / \_send_error  
[`server/src/orbitchat/realtime/gateway.py`: 475–492](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L475-L492) \_send_error  
[`server/src/orbitchat/realtime/schemas.py`: 90–103](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/schemas.py#L90-L103) ClientCommand.fields_match_operation

     303              try:
     304                  command = ClientCommand.model_validate(payload)
     305              except ValidationError as exc:
     306                  request_id: str | None = None
     307                  if isinstance(payload, dict):
     308                      candidate = cast(dict[str, object], payload).get("request_id")
     309                      if isinstance(candidate, str):
     310                          request_id = candidate
     311                  await self._send_error(
     312                      "invalid_command",
     313                      "Realtime command is invalid",
     314                      {"errors": exc.errors(include_input=False)},
     315                      request_id=request_id,

**Dowód i poziom potwierdzenia.** Próba invalid_ack_error_serialization na rzeczywistym \_receiver: PydanticSerializationError, 0 wysłanych ramek; transport zastąpiony minimalnym mockiem.

**Scenariusz.** Klient wysyła brak wymaganych pól ack/presence.update/typing.start, uruchamiając model_validator.

**Przyczyna techniczna.** Pydantic dodaje obiekt wyjątku do kontekstu błędu walidatora; usunięcie samego input nie usuwa obiektu ctx.

**Skutek.** Komenda {"op":"ack"} bez sequence wywołuje PydanticSerializationError, nie wysyła invalid_command i przerywa worker odbiornika.

**Rekomendowana naprawa.** Budować bezpieczną listę type/location/message jak dla REST lub użyć include_context=False. Ograniczyć długość odbijanego request_id również na ścieżce błędu.

**Korzyść / sposób pomiaru.** Niepoprawne dane klienta nie zrywają prawidłowo uwierzytelnionej sesji.

**Możliwe skutki uboczne.** Zniknie niebezpieczny lub nieserializowalny kontekst; publiczny kontrakt błędu powinien zachować potrzebne type i location.

**Weryfikacja naprawy.** Test endpointu WS dla wszystkich walidatorów: invalid_command jest poprawnym JSON, następny heartbeat działa, brak nieobsłużonego wyjątku.

### OC-07 · Usuwanie kanału/serwera zostawia nieużywane pliki READY

Medium · Reliability · Confirmed · koszt Medium

[`server/src/orbitchat/communities/channel_service.py`: 287–322](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L287-L322) delete  
[`server/src/orbitchat/communities/server_service.py`: 187–214](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/server_service.py#L187-L214) delete  
[`server/src/orbitchat/db/models.py`: 576–797](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L576-L797) Message / MessageAttachment / StorageObject  
[`server/src/orbitchat/uploads/service.py`: 429–467](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/service.py#L429-L467) cleanup_abandoned

**Dowód i poziom potwierdzenia.** Próba channel_delete_storage_orphan: state=ready, links=0, cleanup_count=0. MinIO delete było mockiem; decydujący brak zakwalifikowania do cleanup potwierdzono na SQL.

**Scenariusz.** Kanał zawiera gotowy załącznik. delete(channel) usuwa link i wiadomość; cykliczny cleanup nie usuwa obiektu.

**Przyczyna techniczna.** Relacja od załącznika do storage nie ma kaskady usuwającej storage. Storage ma scope_key jako tekst, bez FK do kanału; server_id ma SET NULL. Serwis pomija ścieżkę znaną z MessageService.delete.

**Skutek.** Storage rośnie mimo usunięcia całej historii; pliki zostają dostępne właścicielowi znającemu upload_id. Automatyczne odzyskanie miejsca nie następuje.

**Rekomendowana naprawa.** Przed cascade transakcyjnie oznaczyć wyłącznie pliki załączników usuwanych wiadomości jako DELETED i pozostawić durable zadania fizycznego usunięcia. Dla starych danych dodać ograniczony audyt READY bez referencji, z osobną polityką dla profili i nieprzypiętych uploadów.

**Korzyść / sposób pomiaru.** Usunięcie kanału odzyskuje miejsce i realizuje spójną semantykę usunięcia danych.

**Możliwe skutki uboczne.** Nie kasować avatarów, bannerów ani świeżych przygotowanych plików. Duże cascade i oznaczanie obiektów trzeba wykonywać w kontrolowanych partiach; fizyczne delete po commit z retry.

**Weryfikacja naprawy.** Kanał i serwer z legacy oraz multipart attachments: po usunięciu odpowiednie metadata są DELETED, job usuwa tylko ich klucze, retry działa przy niedostępnym MinIO.

### OC-08 · Utrata widoczności kanału nie trafia do wcześniejszych odbiorców

Medium · Reliability · Confirmed · koszt Small

[`server/src/orbitchat/communities/channel_service.py`: 221–285](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L221-L285) update / \_event_and_audit  
[`server/src/orbitchat/communities/channel_service.py`: 434–448](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/channel_service.py#L434-L448) \_event_and_audit

     434      ) -> None:
     435          event_type = "channel.deleted" if action == "channel.deleted" else "channel.updated"
     436          if action == "channel.created":
     437              event_type = "channel.created"
     438          await enqueue_events(
     439              self.session,
     440              recipient_user_ids=await self._visible_users(channel),
     441              event_type=event_type,
     442              occurred_at=now,
     443              data={
     444                  "server_id": str(channel.server_id),
     445                  "channel_id": str(channel.id),
     446                  "action": action,
     447                  "slowmode_seconds": channel.slowmode_seconds,
     448              },

**Dowód i poziom potwierdzenia.** Próba lost_channel_access_notification: po public→private 0 nowych zdarzeń dla wcześniejszego viewer. Nie badano wszystkich klientów; skutek UI zależy od ich sposobu synchronizacji.

**Scenariusz.** Publiczny kanał zostaje oznaczony is_private=True; dotychczasowy zwykły członek nie ma już VIEW_CHANNEL.

**Przyczyna techniczna.** Zbiór after wystarcza do dostarczania nowych danych, ale nie wystarcza do unieważnienia danych u osób usuniętych ze zbioru.

**Skutek.** Klient polegający na realtime zachowuje stary kanał lub otwarte okno do ponownego pełnego odczytu; nie dostaje sygnału usunięcia dostępu.

**Rekomendowana naprawa.** Wyliczyć before i after w tej samej chronionej mutacji. Nowym/obecnym odbiorcom wysłać aktualizację; utraconym odbiorcom neutralne zdarzenie usunięcia widoku z ID, bez nowych danych prywatnego kanału.

**Korzyść / sposób pomiaru.** Spójność list kanałów i szybsze czyszczenie lokalnego stanu po zmianie uprawnień.

**Możliwe skutki uboczne.** Wysłanie pełnego payloadu do union(before,after) mogłoby stworzyć wyciek. Stosować osobne minimalne invalidation, zgodne z OC-01 i numeracją outboxa.

**Weryfikacja naprawy.** Public→private, deny override, usunięcie allow override: poprzedni viewer dostaje jeden bezpieczny invalidation, nowy viewer otrzymuje odpowiednią aktualizację.

### OC-09 · Dwa WebSockety jednej sesji współdzielą klucz obecności

Medium · Bug · Confirmed · koszt Small

[`server/src/orbitchat/presence/service.py`: 24–85](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/presence/service.py#L24-L85) presence_session_key / set / disconnect  
[`server/src/orbitchat/realtime/gateway.py`: 494–525](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L494-L525) \_set_initial_presence / \_cleanup

**Dowód i poziom potwierdzenia.** Próba two_websockets_same_session_presence na prawdziwym PresenceService z prostym magazynem Redis: po dwóch set i jednym disconnect aggregate=offline.

**Scenariusz.** Nowy WS już się połączył z tym samym sid; teardown starego WS wykonuje disconnect.

**Przyczyna techniczna.** Współdzielone nazewnictwo nie pozwala rozróżnić właściciela TTL i operacji delete. Różne sid są agregowane poprawnie — błąd dotyczy tego samego sid.

**Skutek.** Zamknięcie starszego połączenia oznacza aktywnego klienta offline aż do następnego heartbeat; podczas reconnect może też resetować ustawiony status.

**Rekomendowana naprawa.** Nadać połączeniom unikalne connection_id i agregować żywe rekordy z TTL lub zastosować atomowy rejestr aktywnych połączeń sesji. Disconnect ma usuwać wyłącznie własny rekord.

**Korzyść / sposób pomiaru.** Poprawny status przy reconnect, dwóch oknach i wielu połączeniach tego samego urządzenia.

**Możliwe skutki uboczne.** Więcej małych kluczy; obecność musi nadal wygasać po crash. Warto połączyć zmianę z OC-13, aby nie zwiększać kosztu globalnego SCAN.

**Weryfikacja naprawy.** Dwa WS jednego sid, disconnect jednego, oba kolejności reconnect, TTL po crash; offline dopiero gdy ostatnie żywe połączenie znika.

### OC-10 · Stary timer typing usuwa nowy timer

Medium · Bug · Confirmed · koszt Small

[`server/src/orbitchat/realtime/gateway.py`: 358–377](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L358-L377) \_typing_start  
[`server/src/orbitchat/realtime/gateway.py`: 397–416](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L397-L416) \_typing_timeout

     397      async def _typing_timeout(self, target_key: str) -> None:
     398          try:
     399              await asyncio.sleep(self.settings.typing_timeout_seconds)
     400              target = self.typing_targets.get(target_key)
     401              if target is None:
     402                  return
     403              async with self.resources.database.sessions() as session:
     404                  service = TypingService(session, self.resources.redis, self.settings)
     405                  try:
     406                      refreshed = await service.target(
     407                          self.context,
     408                          channel_id=target.channel_id,
     409                          conversation_id=target.conversation_id,
     410                      )
     411                  except ApiError:
     412                      return
     413                  await service.stop(self.context, refreshed)
     414          finally:
     415              self.typing_timers.pop(target_key, None)
     416              self.typing_targets.pop(target_key, None)

**Dowód i poziom potwierdzenia.** Próba typing_timer_replacement_erased: anulowany rzeczywisty \_typing_timeout usunął wpis nowego timera i target. Nie czekano 8 s ani nie wykonywano testu obciążeniowego.

**Scenariusz.** Kolejne typing.start przychodzi zanim poprzedni timer wygasł; cancel zostaje obsłużone po utworzeniu następnego timera.

**Przyczyna techniczna.** Klucz target nie identyfikuje generacji. Anulowanie jest asynchroniczne, więc cleanup starego zadania działa już na nowym stanie.

**Skutek.** Nowy timeout traci target i nie publikuje typing.stopped; cleanup może stracić uchwyt do aktywnego zadania. expires_at ogranicza długotrwałość efektu w poprawnym kliencie.

**Rekomendowana naprawa.** W finally sprawdzać tożsamość timera/generację przed usunięciem wpisów lub dokończyć anulowanie starego zadania przed zastąpieniem. Zachować własność wszystkich zadań.

**Korzyść / sposób pomiaru.** Deterministyczna obsługa typing i pełny cleanup zasobów.

**Możliwe skutki uboczne.** Await starego zadania wymaga ostrożności, gdy jest ono w I/O; testować anulowanie również podczas wysyłania stop.

**Weryfikacja naprawy.** Kilka typing.start pod rząd i disconnect: końcowy stop wysłany, nowy wpis nie skasowany przez stary finally, brak niezebranych tasków.



<a id="C"></a>

## C. Security Issues

Najważniejsza granica bezpieczeństwa przebiega między przydzieleniem uprawnień, zapisem zdarzenia i jego późniejszym dostarczeniem. JWT i autoryzacja REST są rozsądną podstawą; sama poprawna autoryzacja pojedynczego endpointu nie zapewnia cofnięcia dostępu w outboxie i SFU.

### OC-01 · Nieaktualna lista odbiorców ujawnia nowe wiadomości po cofnięciu dostępu

High · Security · Confirmed · koszt Medium

[`server/src/orbitchat/messages/service.py`: 129–149](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L129-L149) MessageService.channel_scope  
[`server/src/orbitchat/messages/service.py`: 483–597](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L483-L597) MessageService.create  
[`server/src/orbitchat/realtime/gateway.py`: 46–80](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L46-L80) load_replay / \_redis_listener

     591          await enqueue_events(
     592              self.session,
     593              recipient_user_ids=set(scope.recipients),
     594              event_type="message.created",
     595              occurred_at=now,
     596              data={"message": response.model_dump(mode="json")},
     597          )

**Dowód i poziom potwierdzenia.** Próba stale_fanout_after_access_revoke: REST odmawia dostępu, a nowy message.created znajduje się w outboxie odbiorcy. Realny PostgreSQL; wymuszona kolejność dwóch operacji, bez żywego klienta WS.

**Scenariusz.** Żądanie nadawcy ładuje scope. Drugie żądanie odbiera odbiorcy VIEW_CHANNEL i zatwierdza zmianę. Pierwsze żądanie dopiero potem wykonuje create z wcześniejszym scope.

**Przyczyna techniczna.** Lista odbiorców jest snapshotem obiektu MessageScope. Blokada kanału i ponowna autoryzacja autora nie odświeżają tej listy; wydawca i replay nie filtrują obecnego dostępu do zasobu.

**Skutek.** Użytkownik otrzymuje treść wiadomości utworzonej już po odebraniu VIEW_CHANNEL. REST może jednocześnie zwracać mu 404.

**Rekomendowana naprawa.** Wyliczać odbiorców w chronionej transakcji zapisu; ustalić wspólną kolejność blokad i synchronizację z mutacjami członkostwa, ról oraz override. Przy publikacji/replay egzekwować aktualny dostęp lub wersję uprawnień. Zdarzenia niedostępne zastępować neutralnym tombstone, zachowując sequence.

**Korzyść / sposób pomiaru.** Zamyka praktyczny wyciek między REST a realtime i utrzymuje spójne reguły dostępu.

**Możliwe skutki uboczne.** Ponowna autoryzacja zwiększa koszt odczytów. Nie wolno po prostu usuwać pojedynczych wierszy outboxa: powstaną luki OC-03. Trzeba zachować kolejność locków i kompatybilność zdarzeń kontrolnych.

**Weryfikacja naprawy.** Deterministyczny test dwóch sesji: revoke commit → create; sprawdzić brak treści u byłego odbiorcy przy aktywnym WS i reconnect. Powtórzyć dla kick/ban, zmiany roli, override i reakcji.

### OC-02 · Cofnięcie sesji i uprawnień publikacji nie jest egzekwowane w istniejącym LiveKit

High · Security · Confirmed · koszt Medium

[`server/src/orbitchat/moderation/evictions.py`: 107–151](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/moderation/evictions.py#L107-L151) voice_access_allowed / reconcile_voice_participants  
[`server/src/orbitchat/auth/service.py`: 330–427](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/auth/service.py#L330-L427) logout / logout_all / terminate_session  
[`server/src/orbitchat/media/service.py`: 259–285](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/media/service.py#L259-L285) \_authorize_token_resource  
[`server/src/orbitchat/media/calls.py`: 95–151](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/media/calls.py#L95-L151) DirectCallService.command

**Dowód i poziom potwierdzenia.** Próba livekit_revoked_session_and_publish_permissions: rzeczywisty stan PostgreSQL + mock listy uczestników SFU; 0 eviction i 0 remove_participant. To potwierdza brak kontroli backendu. Nie wykonano próby z rzeczywistą transmisją RTC.

**Scenariusz.** Uczestnik jest już w SFU. Administrator odbiera SPEAK/STREAM, pozostawiając CONNECT, a sesja zostaje revoked. SFU nadal raportuje tego uczestnika.

**Przyczyna techniczna.** parse_participant_identity(...).user_id odrzuca informację o sesji. voice_access_allowed nie porównuje zakresu dawnych grantów z obecnym. Token TTL ogranicza dołączenie, nie jest mechanizmem odwołania ustanowionej sesji — także komentarz w schedule_server_voice_evictions to rozróżnia.

**Skutek.** Wylogowana lub pozbawiona prawa nadawania sesja może zachować wcześniej uzyskany dostęp w SFU; cofnięcie JWT API nie zamyka istniejącego połączenia medialnego.

**Rekomendowana naprawa.** Przy revoke sesji/konta zlecać durable eviction dla właściwych identity we wszystkich pokojach. W reconciliation walidować user+sid i aktualne źródła publikacji; usuwać uczestnika lub aktualizować granty SDK. Obsłużyć także kończenie/blokowanie direct call.

**Korzyść / sposób pomiaru.** Cofnięcie dostępu staje się egzekwowalne również dla klienta ignorującego lokalne polecenie rozłączenia.

**Możliwe skutki uboczne.** Usunięcie uczestnika przerwie też legalny odbiór, jeśli tylko prawo nadawania się zmieniło. Aktualizacja grantów wymaga poprawnej obsługi reconnect i idempotentnych eviction; nie usuwać innych urządzeń przy revoke jednej sesji.

**Weryfikacja naprawy.** Lokalny SFU: join, revoke sid, próba dalszego odbioru/publikacji i ponownego join; osobno SPEAK, STREAM, video_enabled, screen_share_enabled, block i end direct call. Zweryfikować retry podczas awarii LiveKit.

### OC-17 · Brak budżetu kosztownych operacji po zalogowaniu

Medium · Security · Likely · koszt Medium

[`server/src/orbitchat/api/messages.py`: 90–160](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/api/messages.py#L90-L160) create_direct_message / create_channel_message  
[`server/src/orbitchat/realtime/gateway.py`: 319–355](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/gateway.py#L319-L355) \_handle_command  
[`server/src/orbitchat/messages/service.py`: 530–552](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L530-L552) create  
[`server/src/orbitchat/api/uploads.py`: 78–101](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/api/uploads.py#L78-L101) prepare_multipart  
[`infra/caddy/orbitchat.caddy`: 1–5](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/infra/caddy/orbitchat.caddy#L1-L5) orbitchat_api

**Dowód i poziom potwierdzenia.** Brak kontroli w tych ścieżkach potwierdzono przeglądem wszystkich odwołań rate_limit/set_if_absent. Nie sprawdzano zewnętrznego proxy działającej instalacji i nie udowodniono pełnego DoS; klasyfikacja Likely.

**Scenariusz.** Zalogowany użytkownik w dużym kanale wysyła nowe wiadomości z różnymi idempotency keys albo szybko zmienia presence, omijając wyłącznie limit auth.

**Przyczyna techniczna.** Limit auth chroni uzyskanie sesji, nie koszt używania już ważnej sesji. Ograniczenie kolejki WS po stronie odbiorcy nie ogranicza tworzenia zdarzeń w bazie.

**Skutek.** Uwierzytelniony członek może wywoływać dużo kosztownej pracy SQL/Redis i zwiększać outbox. Praktyczny próg odmowy usługi zależy od infrastruktury.

**Rekomendowana naprawa.** Wprowadzić limity liczby i równoległości operacji per user/session oraz globalny admission control oparty na backlog/pool pressure. Zachować idempotentne retry i rozsądny Retry-After; throttle komend efemerycznych przed kosztowną autoryzacją/fanout.

**Korzyść / sposób pomiaru.** Ogranicza amplification i chroni współużytkowników podczas błędnego klienta lub nadużycia.

**Możliwe skutki uboczne.** Zbyt ostre limity utrudnią reconnect i legalne synchronizacje. Nie proponuję limitu rozmiaru zwykłych załączników, agregatowych quota ani skanowania AV: brak tych ograniczeń jest obecną świadomą polityką projektu.

**Weryfikacja naprawy.** Krótki test budżetu z syntetycznymi żądaniami, nie długi load test: kontrolowane 429/503, brak lawiny outbox, fair share; osobno retry tego samego klucza i ruch wielu urządzeń.

### Pozostałe granice bezpieczeństwa i jawne niepewności

Replay zwraca pełne snapshoty message.created nawet po usunięciu kanału; próba deleted_channel_message_replay potwierdziła utrzymanie treści. Usunięcie wiadomości w REST nie usuwa dawnych kopii payloadu outbox. To potwierdzona retencja danych, ale dopuszczalność odtwarzania treści historycznie uprawnionemu użytkownikowi wymaga określenia polityki. Nie przedstawiam jej automatycznie jako dodatkowej luki High. Jeżeli delete ma cofać możliwość pobrania niewysłanej treści, potrzebne są redakcja payloadu, neutralny tombstone i testy z OC-01/03.

W \_authorize_token_resource brak rekordu DirectCall pozostawia ścieżkę legacy bez accepted call. Nie uznałem samego istnienia tej ścieżki za dowiedziony podsłuch: grant pozostaje ograniczony do uczestnika rozmowy i pokoju, a zdalna transmisja wymaga publikującego klienta. Należy potwierdzić, czy kompatybilność jest nadal potrzebna i czy nowa rozmowa ma obowiązkowo wymagać zaakceptowanego invitation.

Nie znaleziono źródłowego dowodu cross-user IDOR w pobraniach plików ani SQL injection w zbadanych operacjach. Nie oznacza to gwarancji całego repo. Nie wykonywano aktywnych ataków, skanowania AV ani testów na produkcji; nie sprawdzano rzeczywistych sekretów.



<a id="D"></a>

## D. Performance Bottlenecks

Rozróżniam zmierzony N+1 od spodziewanych problemów przy skali. Nie podaję procentów RAM/CPU ani obiecanej liczby równoczesnych użytkowników bez benchmarku.

### OC-12 · Lista członków wykonuje dwa zapytania na każdego użytkownika

Medium · Performance · Confirmed · koszt Small

[`server/src/orbitchat/communities/server_service.py`: 216–230](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/server_service.py#L216-L230) list_members  
[`server/src/orbitchat/communities/common.py`: 71–89](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/communities/common.py#L71-L89) member_response

**Dowód i poziom potwierdzenia.** Próba member_list_n_plus_one: rzeczywisty list_members dla 2 członków wykonał 9 zapytań. Potwierdza 5+2N dla tej ścieżki i świeżej sesji.

**Scenariusz.** Otwieranie listy członków serwera z setkami użytkowników.

**Przyczyna techniczna.** Batched permission loading już istnieje, ale serializer członków jest asynchronicznym N+1. Samo asyncio.gather na jednej AsyncSession nie jest poprawną naprawą.

**Skutek.** Czas odpowiedzi, liczba round tripów i zajęcie połączenia rosną liniowo; endpoint nie ma paginacji.

**Rekomendowana naprawa.** Pobrać ServerMember+User+Profile jednym zapytaniem oraz role wszystkich wybranych członków drugim. Dodać paginację dla dużych serwerów z uwzględnieniem kontraktu klienta.

**Korzyść / sposób pomiaru.** Obecnie przy świeżej sesji 5+2N zapytań; po dwóch zbiorczych odczytach danych około 6 łącznie z 4 odczytami autoryzacji. Dla N=100 algebraicznie 205→6; to liczba zapytań, nie zmierzony wzrost szybkości.

**Możliwe skutki uboczne.** Paginacja wymaga aktualizacji kontraktu i klienta. Bulk loading musi zachować stan członkostwa, kolejność i widoczność profili.

**Weryfikacja naprawy.** Licznik SQL dla 2/100/1000 syntetycznych członków; po batch count stały dla strony. Zmierzyć p50/p95 API i czas checkout przy lokalnych realistycznych danych.

### OC-13 · Heartbeat obecności skanuje całą przestrzeń kluczy Redis

Medium · Performance · Likely · koszt Medium

[`server/src/orbitchat/adapters/redis.py`: 74–80](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/adapters/redis.py#L74-L80) values_for_pattern  
[`server/src/orbitchat/presence/service.py`: 48–89](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/presence/service.py#L48-L89) heartbeat / aggregate / \_publish  
[`server/src/orbitchat/presence/service.py`: 169–198](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/presence/service.py#L169-L198) \_publish

**Dowód i poziom potwierdzenia.** Mechanizm potwierdzony kodem; istnienie produkcyjnego bottlenecku ma status Likely, zależny od liczby kluczy i połączeń.

**Scenariusz.** Wiele użytkowników co kilkadziesiąt sekund odnawia presence; Redis przechowuje też rate limits i typing.

**Przyczyna techniczna.** SCAN jest bezpieczniejszy niż blokujące KEYS, ale pełne przejście dla każdego użytkownika nadal nie skaluje się jako selektywny odczyt.

**Skutek.** Przy wielu sesjach koszt heartbeat zależy od całego keyspace, a czas odnowienia broadcast rośnie z liczbą odbiorców. Skala opóźnienia nie została zmierzona.

**Rekomendowana naprawa.** Utrzymywać per-user rejestr połączeń z expiry (np. ZSET + payloady lub hash z kontrolą TTL); agregować tylko rekordy danego użytkownika. Wysyłkę ephemeral wykonywać ograniczonym pipeline.

**Korzyść / sposób pomiaru.** Zastępuje pracę proporcjonalną do globalnego K pracą proporcjonalną do własnych S sesji. Przy H heartbeat koszt skanów ma mechanizm O(H·K), a odczyt rejestru zależy od H·S; bez prognoz procentowych.

**Możliwe skutki uboczne.** Nowy rejestr trzeba odtwarzać po restart i usuwać wygasłe rekordy atomowo. Nie wprowadzać trwałego cache autoryzacji; presence pozostaje stanem efemerycznym.

**Weryfikacja naprawy.** Krótki pomiar na syntetycznym Redis: stała liczba sesji użytkownika i rosnący obcy keyspace; liczba SCAN, CPU Redis, p95 heartbeat, czas broadcast. Benchmarku nie wykonano.

### OC-14 · Outbox kopiuje pełny payload na każdego odbiorcę i serializuje wspólne strumienie

High · Performance · Likely · koszt Large

[`server/src/orbitchat/realtime/outbox.py`: 46–87](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/outbox.py#L46-L87) enqueue_events  
[`server/src/orbitchat/messages/service.py`: 591–597](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L591-L597) create  
[`server/src/orbitchat/messages/service.py`: 874–886](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L874-L886) add_reaction  
[`server/src/orbitchat/realtime/publisher.py`: 116–125](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/publisher.py#L116-L125) publish_once

      54      recipients = sorted(recipient_user_ids, key=str)
      55      # Sorted chunks keep overlapping fanouts in the same lock order. An atomic
      56      # upsert increments existing streams and starts new streams at sequence 1.
      57      for offset in range(0, len(recipients), 500):
      58          rows = (
      59              await session.execute(
      60                  insert(EventSequence)
      61                  .values(
      62                      [
      63                          {"user_id": recipient, "last_sequence": 1}
      64                          for recipient in recipients[offset : offset + 500]
      65                      ]
      66                  )
      67                  .on_conflict_do_update(
      68                      index_elements=[EventSequence.user_id],
      69                      set_={"last_sequence": EventSequence.last_sequence + 1},
      70                  )
      71                  .returning(EventSequence.user_id, EventSequence.last_sequence)
      72              )
      73          ).all()
      74          session.add_all(
      75              [
      76                  OutboxEvent(
      77                      recipient_user_id=recipient,
      78                      sequence=sequence,
      79                      event_type=event_type,
      80                      occurred_at=occurred_at,
      81                      data=data,
      82                      published_at=None,
      83                      publish_attempts=0,
      84                  )
      85                  for recipient, sequence in rows

**Dowód i poziom potwierdzenia.** Wzmocnienie zapisu i shared-lock footprint są bezpośrednio widoczne w kodzie. Nie wykonano benchmarku ani nie ustalono progu użytkowników; High dotyczy wpływu przy dużym fanout.

**Scenariusz.** Aktywny kanał z dużą publicznością oraz często zmienianymi reakcjami; użytkownicy są członkami kilku takich kanałów.

**Przyczyna techniczna.** Batch upsert w porcjach 500 rozwiązuje liczbę round tripów, ale nie liczbę rekordów ani blokowanie tych samych EventSequence. Posortowane locki ograniczają deadlocki, nie contention.

**Skutek.** Duże kanały zwiększają WAL, storage, serializację i contention także między różnymi kanałami współdzielącymi użytkowników. Publisher obsługuje odbiorców kolejno.

**Rekomendowana naprawa.** Najpierw mierzyć fanout i zmniejszyć payload reakcji do wersjonowanych agregatów/delta, korzystając z paginowanego reaction_users. Przy potwierdzonym limicie wydzielić współdzielony niezmienny payload + per-user delivery/sequence; zachować durable replay i ograniczoną konkurencję publikacji.

**Korzyść / sposób pomiaru.** Dla R odbiorców i payloadu P samo logiczne data ma R·P bajtów na zdarzenie (bez indeksów/WAL). Przy K reakcjach snapshot rośnie O(K), więc jeden reaction event ma koszt payloadów O(R·K). Deduplikacja usuwa R kopii treści, ale per-user metadata pozostaje.

**Możliwe skutki uboczne.** To zmiana wymagająca projektu migracji i wersji kontraktu. Referencja do mutowalnej wiadomości nie zastąpi poprawnego niezmiennego replay; kasowanie payloadu musi respektować retencję i OC-01/03.

**Weryfikacja naprawy.** Mały kontrolowany benchmark fanout dla R=1/100/1000 i różnych K: p95 commit, lock waits, WAL bytes, pg_total_relation_size, outbox lag, RSS. Dopiero potem decyzja o przebudowie.

### OC-15 · Jedna duża weryfikacja multipart blokuje kolejkę i cleanup w procesie

Medium · Performance · Likely · koszt Medium

[`server/src/orbitchat/uploads/worker.py`: 45–64](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L45-L64) start / \_run / run_once / claim  
[`server/src/orbitchat/uploads/worker.py`: 66–81](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L66-L81) claim  
[`server/src/orbitchat/uploads/worker.py`: 181–218](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L181-L218) run_once

      56      async def _run(self) -> None:
      57          while True:
      58              try:
      59                  worked = await self.run_once()
      60                  await self.cleanup_once()
      61              except Exception:
      62                  logger.exception("multipart_worker_iteration_failed")
      63                  worked = False
      64              await asyncio.sleep(0.25 if worked else 2.0)

**Dowód i poziom potwierdzenia.** Jednoprocesowa sekwencyjność potwierdzona kodem. Nie mierzono opóźnienia dużych rzeczywistych plików. Inspekcja plików ≤8 MiB dodatkowo jest synchroniczna na event loop; próba to potwierdziła, ale bez istotnego zmierzonego lagu nie traktuję tego jako osobnej pilnej optymalizacji.

**Scenariusz.** Przed małym załącznikiem w kolejce leży wielogigabajtowy obiekt, którego hash wymaga pełnego odczytu.

**Przyczyna techniczna.** Await run_once obejmuje cały digest. Cleanup wywołane dopiero po jego zakończeniu. Odczyt jest strumieniowy i nie trzyma SQL connection — to dobra właściwość, lecz nie eliminuje head-of-line blocking.

**Skutek.** Przy jednej instancji małe pliki czekają za dużym plikiem, a anulowane/porzucone transfery czekają na cleanup. Dodanie instancji zwiększa liczbę readerów, ale ustawienie samego limitu nie.

**Rekomendowana naprawa.** Oddzielić ograniczony scheduler weryfikacji od cleanup. Dopuścić kontrolowaną liczbę lokalnych readerów w ramach istniejącego wspólnego limitu lease; mierzyć czas kolejki i rozważyć fair scheduling.

**Korzyść / sposób pomiaru.** Usuwa blokowanie wszystkich małych zadań przez jedno duże. Nie obiecuje 4× throughput: korzyść zależy od storage, CPU SHA-256 i pasma.

**Możliwe skutki uboczne.** Więcej readerów zwiększy pasmo i liczbę HTTP connections. Utrzymać heartbeat, fencing token, cancellation ownership i globalne limity; uniknąć równoczesnej publikacji tego samego transferu.

**Weryfikacja naprawy.** Deterministyczny storage fake blokuje jeden digest; drugi mały transfer i cleanup powinny móc postąpić. Następnie krótki pomiar queue wait i bandwidth przy 1/2/4 readerach.

### Jak wiarygodnie mierzyć zysk

- CPU i SQL: osobno query count/round trips oraz p50/p95 API. OC-12 zmniejsza liczbę zapytań, lecz nie dowodzi tego samego procentu redukcji CPU.
- RAM: current streaming pobrania i digest mają bufor 64 KiB, więc nie są O(rozmiar całego pliku). Nie ma podstaw do obietnicy dużego zysku RAM z ich przepisywania. Mierzyć RSS przy równoczesnych download, liczbie WS, średnim payloadzie i queue occupancy.
- Outbox: rejestrować R, rozmiar payloadu P, liczbę zdarzeń E, WAL i rozmiar tabel/indeksów. R·P·E to jawny szacunek logicznej treści, nie rozmiar całej bazy.
- Redis: OC-13 mierzyć przy rosnącym obcym keyspace. Każdy WS ma obecnie własny PubSub connection; sprawdzić CLIENT LIST/maxclients i rozważyć multiplexing na proces przy rzeczywistym limicie.
- Przepustowość i użytkownicy: najpierw ustalić SLO latency i maksymalny backlog, potem krótki pomiar mieszanego ruchu. Pool_size=10 przy braku max_overflow używa domyślnego dodatkowego overflow SQLAlchemy; budżet połączeń wyliczać dla wszystkich API i jobów, nie traktować samego pool_size jako twardego maksimum.



<a id="E"></a>

## E. Reliability & Scalability

Outbox i PostgreSQL lease zapewniają trwałość ważnego stanu po restarcie. Redis PubSub i obecność są celowo efemeryczne. Najważniejsze poprawki odzyskiwania i współbieżności są opisane jako OC-03, OC-04, OC-05, OC-07–10; poniżej dodatkowy błąd retry.

### OC-11 · Licznik retry outboxa może trwale zatrzymać strumień odbiorcy

Medium · Reliability · Confirmed · koszt Small

[`server/src/orbitchat/realtime/publisher.py`: 157–193](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/realtime/publisher.py#L157-L193) \_publish_recipient  
[`server/src/orbitchat/db/models.py`: 1002–1022](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/db/models.py#L1002-L1022) OutboxEvent.publish_attempts

**Dowód i poziom potwierdzenia.** Próba outbox_retry_smallint_overflow: DBAPIError / asyncpg DataError, value=32768, value out of int16 range, 0 Redis publish. Granicę ustawiono bez tysięcy retry.

**Scenariusz.** Długotrwała awaria Redis i narastające retry albo rekord już na granicy licznika. Przy stałym 30-sekundowym odstępie osiągnięcie granicy wymaga około 11,4 dnia; wiele publisherów może zmienić tempo.

**Przyczyna techniczna.** Retry jest bezterminowe, retention usuwa tylko published, a licznik ma skończony zakres. Zwiększenie licznika jest zatwierdzane przed próbą publikacji.

**Skutek.** Błąd następuje przed Redis publish; nawet po powrocie Redis zaległe zdarzenie blokuje kolejne zdarzenia tego odbiorcy.

**Rekomendowana naprawa.** Ograniczyć licznik do 32767, analogicznie do MediaEviction, lub zmienić typ na szerszy z kontrolą granicy. Starsze rekordy na granicy muszą odzyskać możliwość publikacji.

**Korzyść / sposób pomiaru.** Recovery po długiej awarii nie wymaga ręcznej naprawy danych.

**Możliwe skutki uboczne.** Saturacja zachowuje retry/backoff, ale licznik przestaje mierzyć pełną liczbę prób; osobna metryka może dalej rosnąć. Nie pomijać lub usuwać zdarzenia.

**Weryfikacja naprawy.** Ustawić pending.publish_attempts=32767 w testowej bazie, uruchomić publisher przy zdrowym Redis i sprawdzić publikację oraz zachowanie sekwencji.

### Awaria, restart i działania operacyjne

Niedostępność Redis blokuje auth rate limiting w trybie fail-closed i zatrzymuje doręczenie realtime, ale transakcyjny outbox zachowuje ważne zdarzenia. PostgreSQL jest głównym punktem dostępności API i trwałej kolejki. Produkcyjny przykład ma pojedyncze instancje DB, Redis, MinIO i SFU; bez odczytu rzeczywistego wdrożenia nie stwierdzam, czy działa HA lub backup.

Zerwanie i reconnect WS mają guard token/session, replay limit i jawny resync, ale OC-03 wymaga naprawy. Po utracie PubSub brakujące zdarzenie jest odzyskiwane przy zauważonej kolejnej sequence lub reconnect; nie potwierdzono end-to-end zachowania przy cichej utracie ostatniego zdarzenia podczas ponownej subskrypcji Redis. Warto dodać ukierunkowany test, zamiast twierdzić, że recovery obejmuje każdą awarię sieci.

deploy/README.md i server/README.md jawnie wymagają osobnego harmonogramu uploads.cleanup i maintenance.cleanup. Compose nie uruchamia tych jobów. To zależność operacyjna do zweryfikowania, nie dowód, że produkcja nie ma harmonogramu. Monitorować najstarszy pending outbox, liczbę nieusuniętych DELETED obiektów, wiek jobów i próby eviction; sam health/ready bada usługi, nie postęp workerów.

close workerów czeka na własne zadania, co jest ważne dla poprawnego zwracania połączeń i ownership wątków. Jednocześnie zamknięcie może trwać tyle co zaległe I/O. Przed skalowaniem ustalić kontrolowany deadline shutdown/SQL i sposób odzyskania lease, bez porzucania pracujących wątków. Nie wykonywano restart-testu całego wdrożenia.



<a id="F"></a>

## F. Code Quality & Architecture

Warto utrzymać modularny monolit i istniejące adaptery. Uzasadnione uproszczenia dotyczą granic transakcji i rozdzielenia odczytowej autoryzacji od mutacji, a nie nazewnictwa lub stylu kodu.

### OC-16 · Wywołania storage/SFU nadal występują wewnątrz transakcji z lockami

Medium · Quality · Likely · koszt Medium

[`server/src/orbitchat/uploads/multipart.py`: 135–162](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/multipart.py#L135-L162) owned / \_authorize  
[`server/src/orbitchat/uploads/multipart.py`: 226–253](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/multipart.py#L226-L253) response  
[`server/src/orbitchat/messages/service.py`: 165–176](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/messages/service.py#L165-L176) direct_scope  
[`server/src/orbitchat/uploads/worker.py`: 305–374](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/uploads/worker.py#L305-L374) \_cleanup_once  
[`server/src/orbitchat/moderation/evictions.py`: 172–204](https://github.com/socir9/OrbitChat/blob/6e922008589deda3c8d8dbf97d18ec378219cdf6/server/src/orbitchat/moderation/evictions.py#L172-L204) attempt_evictions

**Dowód i poziom potwierdzenia.** Trzymanie locków przez I/O potwierdzone statycznie; skala contention i timeoutów pozostaje Likely. Nie przeprowadzono fault injection na rzeczywistym MinIO/LiveKit.

**Scenariusz.** Klient odpytuje status DM upload, a MinIO list_parts odpowiada powoli. Lub cleanup przetwarza 20 obiektów przy awarii storage.

**Przyczyna techniczna.** ToThread usuwa blokowanie event loop, ale nie zwalnia transakcji ani blokad SQL. Poprawnie rozdzielone complete/digest i OutboxPublisher stanowią już wzorce do zastosowania tutaj.

**Skutek.** Powolny MinIO lub SFU wydłuża zajęcie puli i blokuje inne operacje. Status transferu jednego DM może blokować inne interakcje tych samych użytkowników.

**Rekomendowana naprawa.** Rozdzielić krótką walidację/claim, zewnętrzne I/O bez SQL connection, a następnie krótkie fenced finalize/reconcile. Dla statusu nie wykorzystywać mutacyjnej autoryzacji z lockami User przez całe I/O. Zdefiniować deadline i retry dla każdego etapu.

**Korzyść / sposób pomiaru.** Przejrzyste granice odpowiedzialności i mniej oczekiwania na bazę podczas awarii zależności.

**Możliwe skutki uboczne.** Release locka przed I/O tworzy nowe okna race; potrzebne durable state, token właściciela i sprawdzenie wersji po powrocie. Nie usuwać locków chroniących block-user lub cancel bez zastępczej synchronizacji.

**Weryfikacja naprawy.** Fake storage/SFU z kontrolowanym opóźnieniem: monitorować checkout i pg_locks, inne DM oraz cancel; po refaktoryzacji żadne długie I/O nie zajmuje mutacyjnego locka, fencing nadal działa.

Najbardziej opłacalne uproszczenie to jeden wyraźny schemat: authorize/claim → krótkie commit → I/O → fenced finalize. Nie należy dodawać ogólnego frameworka workflow. Istniejące publisher, upload generation i lease już pokazują potrzebne mechanizmy. Wspólne helpery powinny nazywać konkretną gwarancję, np. odczyt bez locków vs mutacja z blokadą relacji.

Diagnostyka jest użyteczna: request_id, metryki SQL/outbox/pool/WS i bezpieczne błędy. Brakuje potwierdzonego pomiaru czasu kolejki multipart i postępu jobów; warto dodać je razem z OC-15/16. Tryb media wyjątków usuwa wrażliwe stringi SDK; nie należy go osłabiać przez wypisywanie pełnych tokenów lub URL podpisanych.



<a id="G"></a>

## G. Top 10 Recommended Changes

1.  **OC-01.** Usunąć stale-recipient fanout i określić egzekwowanie dostępu przy doręczeniu/replay. Pierwszeństwo: potwierdzony wyciek nowej treści.
2.  **OC-02.** Odwoływać dostęp SFU według sesji, aktualnych źródeł publikacji i stanu call. Potwierdzony brak backendowej kontroli istniejącego uczestnika.
3.  **OC-03.** Sprawdzać ciągłość początkowego replay i naprawić retencję. Zmiana chroni odzyskiwanie stanu wszystkich urządzeń.
4.  **OC-04.** Ujednolicić kolejność blokad zmian ról. Mały koszt, reprodukowalny deadlock.
5.  **OC-05.** Atomowo inicjalizować i monotonicznie aktualizować ReadState. Mały koszt, bezpośredni wpływ na synchronizację wielu urządzeń.
6.  **OC-06.** Naprawić serializację validation errors WS. Bardzo szybka niezależna poprawka poprawności protokołu.
7.  **OC-07.** Objąć pliki usuwaniem kanałów i serwerów. Zatrzymuje narastanie nieużywanych danych; ostrożne wprowadzenie cleanup.
8.  **OC-12.** Usunąć N+1 listy członków. Jedyny bottleneck z rzeczywistym policzonym kosztem SQL i małym kosztem zmiany.
9.  **OC-08 / OC-09 / OC-10.** Uzupełnić invalidation kanałów i naprawić ownership presence/typing. Niezależne drobne zmiany poprawiają spójność realtime.
10. **OC-15 / OC-16.** Oddzielić cleanup od długiego digest oraz usunąć I/O z transakcji mutacyjnych. Przed zwiększeniem konkurencji sprawdzić fencing i budżet puli.

OC-11 można wykonać równolegle jako małą korektę licznika. OC-13 i OC-17 warto zaplanować po pierwszych poprawkach poprawności, z krótkim pomiarem kosztu. OC-14 jest kandydatem do większej zmiany dopiero po potwierdzeniu fanout/lock bottlenecku; nie rekomenduję kosztownej migracji outboxa wyłącznie na podstawie stylu.



<a id="H"></a>

## H. Implementation Plan

1.  Etap 1 — kontrakt bezpieczeństwa i regresje: dodać małe deterministyczne testy dla OC-01/02/03. Ustalić kiedy revoke obowiązuje, co wolno replay po delete i jak zachować sequence przy redakcji. Nie usuwać historycznych payloadów ad hoc.
2.  Etap 2 — pierwsze naprawy: wdrożyć OC-01 razem z OC-08 po sprawdzeniu porządku blokad; OC-02 niezależnie w media/auth; OC-03 przed zmianami retencji lub filtrowaniem replay. OC-04 i OC-05 można implementować niezależnie, ale testować wspólnie z message/outbox lockami.
3.  Etap 3 — szybkie niezależne zmiany: OC-06, OC-10, OC-11 i batched OC-12. OC-09 wymaga przemyślenia keyspace/TTL; najlepiej projektować razem z OC-13, bez konieczności wdrażania obu w jednym dużym patchu.
4.  Etap 4 — cykl życia storage: OC-07 z oznaczaniem nowych delete i ograniczonym dry-run istniejących READY bez referencji. Dopiero po audycie referencji zatwierdzić porządkowanie istniejących danych w odrębnym zadaniu. OC-15/16 wymagają fault injection cancellation, lease expiry, cancel/finalize i storage unavailable.
5.  Etap 5 — pomiary i skalowanie: dodać krótkie pomiary SQL/Redis/outbox/multipart, dobrać budżety OC-17. Zmianę payloadów i modelu outbox OC-14 prowadzić jako osobny projekt z migracją, kompatybilnością kontraktu i rollback. Nie przenosić teraz monolitu do mikroserwisów.

Niezależne, mało ryzykowne: OC-06/10/11/12. Powiązane: OC-01/03/08 (autoryzacja, invalidation i ciągłość), OC-09/13 (presence), OC-07/15/16 (storage lifecycle i fencing). Szczególnej ostrożności wymagają usuwanie istniejących obiektów, kolejność locków i migracja outboxa. Koszt Small/Medium/Large jest względnym zakresem zmiany, nie deklaracją liczby godzin.



**Jednoznaczna rekomendacja:** zacząć od OC-01, OC-02, OC-03, OC-04 i OC-05. Te pięć zmian zamyka potwierdzony wyciek, niepełne cofnięcie dostępu medialnego, ciche luki synchronizacji oraz dwie reprodukowalne awarie współbieżności. Większe optymalizacje uzależnić od pomiarów.





<a id="evidence"></a>

## Test Evidence i ograniczenia audytu

Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.

Wykonano 72 wybrane istniejące testy jednostkowe (PASS, 1.28 s), 12 głównych małych scenariuszy i 2 dodatkowe próby (PASS), oraz alembic upgrade head na odrębnej pustej bazie (PASS, 20261013_0016). Wszystkie odczyty źródeł w kontenerach miały mount read-only; skrypty, wyniki i dane testowe powstały poza repo. Końcowe git status --porcelain i git diff --stat były puste.

Dwa początkowe nieudane uruchomienia odnotowano w evidence: brak praw dostępu UID obrazu do mountu oraz zbyt wąska oczekiwana klasa wyjątku w próbie overflow. Zmieniono jedynie sposób uruchomienia i skrypt audytu, nie aplikację. Nie przedstawiam tych uruchomień jako PASS.

### Wyniki ukierunkowanych prób

    {
      "first_read_state_race": [
        "IntegrityError",
        "success"
      ],
      "stale_fanout_after_access_revoke": {
        "rest_denies_viewer": true,
        "new_message_enqueued_for_viewer": true
      },
      "concurrent_role_move_deadlock": [
        "40P01",
        "success"
      ],
      "member_list_n_plus_one": {
        "members": 2,
        "queries": 9
      },
      "retention_replay_internal_gap": {
        "deleted": 1,
        "sequences": [
          1,
          3
        ],
        "resync": null
      },
      "two_websockets_same_session_presence": "offline",
      "typing_timer_replacement_erased": true,
      "channel_delete_storage_orphan": {
        "state": "ready",
        "links": 0,
        "cleanup_count": 0
      },
      "livekit_revoked_session_and_publish_permissions": {
        "queued_evictions": 0,
        "remove_calls": 0
      },
      "lost_channel_access_notification": {
        "events_for_former_viewer": 0
      },
      "deleted_channel_message_replay": {
        "snapshot_still_returned": true
      },
      "multipart_inspection_event_loop": true,
      "invalid_ack_error_serialization": {
        "exception": "PydanticSerializationError",
        "frames_sent": 0
      },
      "outbox_retry_smallint_overflow": {
        "exception": "DBAPIError / asyncpg DataError",
        "value": 32768,
        "reason": "value out of int16 range",
        "redis_publish_calls": 0
      }
    }

### Dokładne polecenia końcowej walidacji

    docker run --rm --user 0 --network none --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python -m pytest -p no:cacheprovider tests/unit/test_auth_security.py tests/unit/test_realtime_unit.py tests/unit/test_permissions.py tests/unit/test_upload_streaming.py tests/unit/test_storage_cancellation.py tests/unit/test_presence_typing_faults.py tests/unit/test_media_unit.py -q

    docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --mount type=bind,src=/workspace/work/audit-probes,dst=/probes,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python /probes/probe.py

    docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --mount type=bind,src=/workspace/work/audit-probes,dst=/probes,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python /probes/extra.py

    docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 -e ORBITCHAT_DATABASE_URL=postgresql+asyncpg://audit:audit-only-disposable@orbitchat-audit-postgres:5432/audit_migrations orbitchat-integration-backend-test:latest alembic upgrade head

Próby probe.py wymuszają określone przeploty barierami i operują wyłącznie na syntetycznych danych. Nie są nowym frameworkiem testowym projektu ani benchmarkiem. Skrypt resetuje tylko własny izolowany schemat audytu; nie uruchamiać go na istniejącej bazie z danymi użytkowników.

### Ograniczenia i niewykonane sprawdzenia

- Analiza statyczna wybranych najważniejszych ścieżek; nie każdy plik i każda kombinacja uprawnień zostały przebadane jednakowo.
- Główne próby DB korzystały ze schematu Base.metadata.create_all; migracje na osobnej pustej bazie zweryfikowano niezależnie. Nie badano migracji starej rzeczywistej produkcyjnej bazy.
- MinIO, Redis i LiveKit w próbach kontrolerów zastąpiono mockami lub małym magazynem; nie badano transmisji RTC, TLS, NAT/TURN ani reconnect prawdziwej usługi Redis.
- Nie mierzono produkcyjnych p95/p99, RSS/CPU, WAL, liczby użytkowników ani przepustowości. Liczby w raporcie to wyniki lokalnych prób lub jawne zależności algebraiczne.
- Nie sprawdzano sekretów, aktualnej konfiguracji działającego serwera, backup/restore ani bieżącej bazy CVE. Przegląd produkcji dotyczy wyłącznie przykładów w repo.
- Context7 nie był udostępniony; zachowanie serializacji i drivera potwierdzono z zainstalowanymi bibliotekami zgodnymi z lockfile. GitHub MCP nie był potrzebny.
- Pełna formalna procedura codex-security:security-scan nie została uruchomiona: referencje scan-prologue/core-scan nie były dostępne z pakietu. Ten dokument jest lokalnym audytem technicznym, nie raportem ukończonego skanu Codex Security.

Windows: NOT RUN. GitHub Actions, pełny zestaw testów, testy długiego obciążenia i testy rzeczywistego serwera: NOT RUN zgodnie z zakresem. Nie dokonano zmian produkcyjnego kodu, konfiguracji serwera, zależności, PR, merge ani deploy.

Materiały: [test-evidence.json](#zalacznik-1-wczesniejsze-dowody-wykonania) · [findings.json](#tabela-wszystkich-ustalen) · [audit-evidence.zip](#zalacznik-2-zachowane-skrypty-i-logi-prob)






## Test Evidence

Poniższy zapis dotyczy wyłącznie przygotowania i publikacji fizycznych dokumentów. Kontrola dokumentów opisana jako PASS jest wykonywana po utworzeniu plików; nie obejmuje uruchomienia aplikacji ani jej testów.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "backend",
      "command": "python3 /workspace/work/audit-probes/verify_docs.py",
      "environment": "Etap publikacji dokumentacji; istniejące pliki audytu, bez usług i testów aplikacji",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/audits/backend-audit-2026-10-14.md; docs/audits/backend-audit-2026-10-14.csv",
      "reason": "Wyłącznie kontrola istnienia, kompletności dokumentów, zgodności CSV i zachowania tekstu wcześniejszego raportu."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest / skanowanie backendu",
      "environment": "Etap publikacji dokumentacji",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Użytkownik zakazał ponawiania audytu, testów i skanowania. Dawne wyniki pozostają historycznymi dowodami w załączniku 1."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest / skanowanie backendu",
      "environment": "Etap publikacji dokumentacji; brak wykonania na Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Publikacja istniejących wyników; zakaz nowych testów. Ta sesja używa Linux."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions",
      "environment": "PR dokumentacji do integration",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Wyraźny zakaz użytkownika; commit i PR mają znacznik [skip ci]."
    }
  ],
  "limitations": [
    "Wyłącznie przeniesienie istniejącego raportu, bez ponownej oceny ustaleń.",
    "Raport jest związany z audytowanym SHA; nie przypisuje dawnych wyników nowemu stanowi integration.",
    "Kontrola plików nie jest testem aplikacji, CI ani nowym skanem bezpieczeństwa."
  ]
}
```

<a id="zalacznik-1-wczesniejsze-dowody-wykonania"></a>

## Załącznik 1 — wcześniejsze dowody wykonania

Pełny zachowany zapis historyczny, bez zmiany rezultatów, poleceń, statusów FAIL/NOT RUN i ograniczeń.

```json
{
  "version": 1,
  "commit": "6e922008589deda3c8d8dbf97d18ec378219cdf6",
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "git fetch origin integration; git rev-parse FETCH_HEAD; git worktree add --detach /workspace/work/orbitchat-audit FETCH_HEAD",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "metadata.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 0 --network none --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python -m pytest -p no:cacheprovider tests/unit/test_auth_security.py tests/unit/test_realtime_unit.py tests/unit/test_permissions.py tests/unit/test_upload_streaming.py tests/unit/test_storage_cancellation.py tests/unit/test_presence_typing_faults.py tests/unit/test_media_unit.py -q",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "unit-tests.log (72 passed in 1.28s)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --mount type=bind,src=/workspace/work/audit-probes,dst=/probes,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python /probes/probe.py",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "probe-results.json (12 ukierunkowanych assertions/scenariuszy)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --mount type=bind,src=/workspace/work/audit-probes,dst=/probes,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python /probes/extra.py",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "extra-results.json (2 ukierunkowane scenariusze)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 -e ORBITCHAT_DATABASE_URL=postgresql+asyncpg://audit:audit-only-disposable@orbitchat-audit-postgres:5432/audit_migrations orbitchat-integration-backend-test:latest alembic upgrade head",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "migrations.log (head 20261013_0016)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker exec orbitchat-audit-postgres psql -U audit -d audit_migrations -Atc 'SELECT version_num FROM alembic_version'",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "metadata.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python -m pytest -p no:cacheprovider tests/unit/test_auth_security.py tests/unit/test_realtime_unit.py tests/unit/test_permissions.py tests/unit/test_upload_streaming.py tests/unit/test_storage_cancellation.py tests/unit/test_presence_typing_faults.py tests/unit/test_media_unit.py -q",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "notatka w test-evidence.json",
      "reason": "Pierwszy start obrazu z jego domyślnym UID 10001 nie miał dostępu do katalogu mount UID 1000. Próba testów nie rozpoczęła się; ponowiono jako root w izolowanym kontenerze z read-only source."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 0 --network orbitchat-audit-net --mount type=bind,src=/workspace/work/orbitchat-audit/server,dst=/audit,readonly --mount type=bind,src=/workspace/work/audit-probes,dst=/probes,readonly --workdir /audit -e PYTHONPATH=/audit/src -e PYTHONDONTWRITEBYTECODE=1 orbitchat-integration-backend-test:latest python /probes/extra.py (pierwsza wersja extra.py)",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "notatka w test-evidence.json",
      "reason": "Overflow wystąpił zgodnie z oczekiwaniem, ale próbny skrypt oczekiwał zbyt wąskiej klasy sqlalchemy.exc.DataError. Adapter asyncpg opakował go w DBAPIError. Poprawiono jedynie skrypt poza repo; końcowa próba PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest — pełny zestaw",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Zakres użytkownika: ukierunkowana walidacja, bez pełnego powtarzania niezmienionych funkcji."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Wyraźny zakaz użytkownika."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "End-to-end RTC i MinIO, pełny load test",
      "environment": "Linux, Docker w izolowanym środowisku audytu; Python 3.12.13, PostgreSQL 17.10; source mount read-only. Istotne biblioteki zgodne z uv.lock.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Walidacja kontrolerów SFU/storage używała mocków; brak testów na działającym serwerze i długich obciążeń."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest / lokalne próby backendu na Windows",
      "environment": "Brak wykonania na Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Ta sesja udostępniała Linux; nie ekstrapoluję wykonania na Windows."
    }
  ],
  "limitations": [
    "Analiza statyczna wybranych najważniejszych ścieżek; nie każdy plik i każda kombinacja uprawnień zostały przebadane jednakowo.",
    "Główne próby DB korzystały ze schematu Base.metadata.create_all; migracje na osobnej pustej bazie zweryfikowano niezależnie. Nie badano migracji starej rzeczywistej produkcyjnej bazy.",
    "MinIO, Redis i LiveKit w próbach kontrolerów zastąpiono mockami lub małym magazynem; nie badano transmisji RTC, TLS, NAT/TURN ani reconnect prawdziwej usługi Redis.",
    "Nie mierzono produkcyjnych p95/p99, RSS/CPU, WAL, liczby użytkowników ani przepustowości. Liczby w raporcie to wyniki lokalnych prób lub jawne zależności algebraiczne.",
    "Nie sprawdzano sekretów, aktualnej konfiguracji działającego serwera, backup/restore ani bieżącej bazy CVE. Przegląd produkcji dotyczy wyłącznie przykładów w repo.",
    "Context7 nie był udostępniony; zachowanie serializacji i drivera potwierdzono z zainstalowanymi bibliotekami zgodnymi z lockfile. GitHub MCP nie był potrzebny.",
    "Pełna formalna procedura codex-security:security-scan nie została uruchomiona: referencje scan-prologue/core-scan nie były dostępne z pakietu. Ten dokument jest lokalnym audytem technicznym, nie raportem ukończonego skanu Codex Security."
  ],
  "probe_results": {
    "first_read_state_race": [
      "IntegrityError",
      "success"
    ],
    "stale_fanout_after_access_revoke": {
      "rest_denies_viewer": true,
      "new_message_enqueued_for_viewer": true
    },
    "concurrent_role_move_deadlock": [
      "40P01",
      "success"
    ],
    "member_list_n_plus_one": {
      "members": 2,
      "queries": 9
    },
    "retention_replay_internal_gap": {
      "deleted": 1,
      "sequences": [
        1,
        3
      ],
      "resync": null
    },
    "two_websockets_same_session_presence": "offline",
    "typing_timer_replacement_erased": true,
    "channel_delete_storage_orphan": {
      "state": "ready",
      "links": 0,
      "cleanup_count": 0
    },
    "livekit_revoked_session_and_publish_permissions": {
      "queued_evictions": 0,
      "remove_calls": 0
    },
    "lost_channel_access_notification": {
      "events_for_former_viewer": 0
    },
    "deleted_channel_message_replay": {
      "snapshot_still_returned": true
    },
    "multipart_inspection_event_loop": true,
    "invalid_ack_error_serialization": {
      "exception": "PydanticSerializationError",
      "frames_sent": 0
    },
    "outbox_retry_smallint_overflow": {
      "exception": "DBAPIError / asyncpg DataError",
      "value": 32768,
      "reason": "value out of int16 range",
      "redis_publish_calls": 0
    }
  }
}
```

<a id="zalacznik-2-zachowane-skrypty-i-logi-prob"></a>

## Załącznik 2 — zachowane skrypty i logi prób

Treści poniżej pochodzą z wcześniejszego pakietu dowodów. Nie były uruchamiane ponownie. Skrypt `probe.py` resetuje wyłącznie własny izolowany schemat audytu; nie należy kierować go do istniejącej bazy z danymi użytkowników. Jawne hasło w poleceniach jest syntetycznym hasłem jednorazowej infrastruktury testowej, nie sekretem produkcyjnym.

### metadata.json

```json
{
  "branch": "integration",
  "commit": "6e922008589deda3c8d8dbf97d18ec378219cdf6",
  "commit_time_warsaw": "2026-10-14 19:50:48 +02:00",
  "schema_head": "20261013_0016",
  "python": "3.12.13",
  "postgresql": "17.10",
  "lock_versions_verified": [
    "fastapi 0.138.2",
    "sqlalchemy 2.0.51",
    "redis 8.0.1",
    "minio 7.2.20",
    "livekit-api 1.2.0",
    "pydantic 2.13.4",
    "pytest 9.1.1",
    "asyncpg 0.31.0"
  ],
  "unit_tests_passed": 72,
  "probes_passed": 14,
  "source_unmodified": true
}
```

### README.txt

```text
Audyt read-only aktualnego integration. Skrypty używają wyłącznie izolowanej bazy audit na orbitchat-audit-postgres. probe.py resetuje jej schemat; nigdy nie kierować go do bazy produkcyjnej ani danych użytkownika. Hasło audit-only-disposable jest jawne, syntetyczne, wyłącznie testowe. Dokładne polecenia i ograniczenia znajdują się w test-evidence.json. Biblioteki były już dostępne w istniejącym obrazie; nie dodawano zależności. Wyniki są local-process/self-reported, nie CI-produced.
```

### probe.py

```python
"""Read-only source audit: isolated synthetic DB and deterministic interleavings."""
import asyncio
import io
import json
import time
from datetime import UTC, datetime, timedelta
from types import SimpleNamespace
from unittest.mock import AsyncMock

from sqlalchemy import select, text, func
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.exc import IntegrityError

from orbitchat.auth.security import issue_access_token, decode_access_token, hash_refresh_token
from orbitchat.auth.service import AuthContext, AuthService
from orbitchat.communities.server_service import ServerService
from orbitchat.communities.channel_service import ChannelService
from orbitchat.communities.schemas import ServerCreate, ChannelCreate, PermissionOverrideRequest
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.base import Base
from orbitchat.db.models import *
from orbitchat.db.session import Database
from orbitchat.messages.service import MessageService, MessageScope
from orbitchat.messages.schemas import MessageCreate
from orbitchat.realtime.outbox import enqueue_event
from orbitchat.realtime.gateway import load_replay, RealtimeConnection
from orbitchat.maintenance.service import RetentionService
from orbitchat.presence.service import PresenceService
from orbitchat.realtime.schemas import PresenceStatus, ClientCommand
from orbitchat.moderation.evictions import reconcile_voice_participants
from orbitchat.media.rooms import voice_channel_room, participant_identity
from orbitchat.uploads.service import UploadService
from orbitchat.uploads.worker import MultipartWorker

settings = Settings(environment='test', database_url='postgresql+asyncpg://audit:audit-only-disposable@orbitchat-audit-postgres:5432/audit')
db = Database(settings)
results = {}

async def account(name):
    now = datetime.now(UTC)
    async with db.sessions() as session:
        user = User(id=uuid7(), username=name, normalized_username=name, display_name=name,
                    password_hash='synthetic', state=AccountState.ACTIVE, created_at=now, updated_at=now)
        session.add(user)
        await session.flush()
        device = DeviceSession(id=uuid7(), user_id=user.id, token_family_id=uuid7(), device_name='audit',
                               created_at=now, last_used_at=now, expires_at=now+timedelta(days=1), suspicious_reuse=False)
        session.add_all([device, UserProfile(user_id=user.id), EventSequence(user_id=user.id, last_sequence=0)])
        await session.commit()
        claims = decode_access_token(issue_access_token(user.id, device.id, settings).token, settings)
        return AuthContext(user=user, session=device, claims=claims)

class PresenceRedis:
    def __init__(self): self.values = {}
    async def set_presence(self, key, value, ttl): self.values[key] = value
    async def delete(self, key): self.values.pop(key, None)
    async def values_for_pattern(self, pattern):
        return [v for k,v in self.values.items() if k.startswith(pattern[:-1])]
    async def publish(self, channel, payload): return 1

async def main():
    async with db.engine.begin() as connection:
        await connection.execute(text('CREATE EXTENSION IF NOT EXISTS pg_trgm'))
        await connection.run_sync(Base.metadata.drop_all)
        await connection.run_sync(Base.metadata.create_all)
    owner = await account('audit_owner')
    viewer = await account('audit_viewer')
    async with db.sessions() as session:
        server = await ServerService(session).create(owner, ServerCreate(name='Synthetic audit'), 'audit-probe')
        channel = await ChannelService(session).create(owner, server.id, ChannelCreate(name='audit-text', type=ChannelType.TEXT), 'audit-probe')
        voice = await ChannelService(session).create(owner, server.id, ChannelCreate(name='audit-voice', type=ChannelType.VOICE), 'audit-probe')
        member = ServerMember(server_id=server.id, user_id=viewer.user.id, joined_at=datetime.now(UTC), state=MembershipState.ACTIVE)
        session.add(member)
        await session.commit()
        member_id = member.id
        scope = await MessageService(session, settings).channel_scope(owner.user.id, channel.id, interactive=True)
        created = await MessageService(session, settings).create(owner, scope, MessageCreate(content='Synthetic message'), 'audit-msg', 'audit-probe')
        message_id = created.message.id
    # 1: Two first read markers see no row before either inserts; execute real service code.
    barrier = asyncio.Barrier(2)
    class GatedSession(AsyncSession):
        async def scalar(self, statement, *args, **kwargs):
            result = await super().scalar(statement, *args, **kwargs)
            if 'FROM read_states' in str(statement) and result is None:
                await barrier.wait()
            return result
    async def read_marker():
        async with GatedSession(db.engine, expire_on_commit=False) as session:
            try:
                service = MessageService(session, settings)
                scope = MessageScope(key=f'c:{channel.id}', channel=channel, conversation=None, recipients=frozenset())
                await service.update_read_state(viewer, scope, message_id, 'audit-probe')
                return 'success'
            except IntegrityError:
                await session.rollback()
                return 'IntegrityError'
    outcomes = await asyncio.gather(read_marker(), read_marker())
    assert sorted(outcomes) == ['IntegrityError', 'success']
    results['first_read_state_race'] = outcomes
    # 10: Recipients calculated before a concurrent access revoke are reused after revoke.
    async with db.sessions() as session:
        stale_scope = await MessageService(session,settings).channel_scope(owner.user.id,channel.id,interactive=True)
        await session.close()
        await ChannelService(session).set_override(owner,channel.id,OverrideTargetType.MEMBER,member_id,PermissionOverrideRequest(deny_permissions=int(Permission.VIEW_CHANNEL)), 'audit-probe')
        denied = False
        try: await MessageService(session,settings).channel_scope(viewer.user.id,channel.id,interactive=False)
        except Exception as error:
            from orbitchat.core.errors import ApiError
            assert isinstance(error,ApiError) and error.status_code == 404
            denied = True
        await session.close()
        fresh_message = await MessageService(session,settings).create(owner,stale_scope,MessageCreate(content='Created after access was revoked'),'audit-after-revoke','audit-probe')
        leaked = await session.scalar(select(OutboxEvent.id).where(OutboxEvent.recipient_user_id==viewer.user.id,OutboxEvent.event_type=='message.created',OutboxEvent.data['message']['id'].as_string()==str(fresh_message.message.id)))
        assert denied and leaked is not None
        results['stale_fanout_after_access_revoke']={'rest_denies_viewer':denied,'new_message_enqueued_for_viewer':True}
        await session.close()
        await ChannelService(session).delete_override(owner,channel.id,OverrideTargetType.MEMBER,member_id,'audit-probe')
    # 11: Two role moves lock different rows before their shared ordering updates.
    from orbitchat.communities.role_service import RoleService
    from orbitchat.communities.schemas import RoleCreate,RoleUpdate
    from sqlalchemy.exc import DBAPIError
    async with db.sessions() as session:
        roles=[await RoleService(session).create(owner,server.id,RoleCreate(name=name),'audit-probe') for name in ('Audit A','Audit B','Audit C')]
    role_barrier=asyncio.Barrier(2)
    class GatedRoles(RoleService):
        async def _role_for_update(self,role_id):
            result=await super()._role_for_update(role_id)
            await role_barrier.wait()
            return result
    async def move(role_id,position):
        async with db.sessions() as session:
            try:
                await GatedRoles(session).update(owner,role_id,RoleUpdate(position=position),'audit-probe')
                return 'success'
            except DBAPIError as error:
                await session.rollback()
                return getattr(error.orig,'sqlstate',None)
    moved=await asyncio.wait_for(asyncio.gather(move(roles[0].id,3),move(roles[1].id,1)),timeout=10)
    assert '40P01' in moved
    results['concurrent_role_move_deadlock']=moved
    # 12: Count database queries on the actual list_members path for two members.
    from sqlalchemy import event as sql_event
    query_count=[0]
    def count(*args): query_count[0]+=1
    sql_event.listen(db.engine.sync_engine,'before_cursor_execute',count)
    try:
        async with db.sessions() as session:
            listed=await ServerService(session).list_members(owner.user.id,server.id)
    finally: sql_event.remove(db.engine.sync_engine,'before_cursor_execute',count)
    assert len(listed)==2 and query_count[0]==9
    results['member_list_n_plus_one']={'members':len(listed),'queries':query_count[0]}
    # 2: Retention deletes an old occurred_at event in the middle of a newer sequence.
    replay_user = await account('audit_replay')
    now = datetime.now(UTC)
    async with db.sessions() as session:
        for age in (0,10,0):
            event = await enqueue_event(session, recipient_user_id=replay_user.user.id, event_type='server.updated', occurred_at=now-timedelta(days=age), data={})
            event.published_at = now
        await session.commit()
        cleanup = await RetentionService(session, settings).cleanup()
    replay = await load_replay(SimpleNamespace(database=db), replay_user.user.id, after=0, limit=10)
    assert [e.sequence for e in replay.events] == [1,3] and replay.resync_reason is None
    results['retention_replay_internal_gap'] = {'deleted':cleanup.outbox_events,'sequences':[e.sequence for e in replay.events],'resync':replay.resync_reason}
    # 3: Disconnect one connection while a second shares the same device-session key.
    redis = PresenceRedis()
    service = PresenceService(None, redis, settings)
    service._publish = AsyncMock()
    await service.set(viewer, PresenceStatus.ONLINE)
    await service.set(viewer, PresenceStatus.ONLINE)
    aggregate = await service.disconnect(viewer)
    assert aggregate == PresenceStatus.OFFLINE
    results['two_websockets_same_session_presence'] = aggregate.value
    # 4: A timer cancelled during replacement clears the new timer's dictionaries.
    connection = RealtimeConnection(None, SimpleNamespace(database=db), settings, viewer, after=0)
    key = 'synthetic-target'
    old = asyncio.create_task(connection._typing_timeout(key))
    connection.typing_timers[key] = old
    connection.typing_targets[key] = SimpleNamespace()
    await asyncio.sleep(0)
    connection.typing_timers.pop(key).cancel()
    replacement = asyncio.create_task(asyncio.sleep(60))
    connection.typing_timers[key] = replacement
    connection.typing_targets[key] = SimpleNamespace()
    await asyncio.gather(old, return_exceptions=True)
    assert key not in connection.typing_timers and key not in connection.typing_targets
    replacement.cancel()
    await asyncio.gather(replacement, return_exceptions=True)
    results['typing_timer_replacement_erased'] = True
    # 5: Channel cascade deletes attachment link but leaves storage READY and cleanup-ineligible.
    async with db.sessions() as session:
        upload = StorageObject(id=uuid7(), owner_id=owner.user.id, server_id=server.id, scope_key=f'c:{channel.id}', bucket='audit', object_key='synthetic-no-real-object', display_filename='audit.bin', claimed_content_type='application/octet-stream', detected_content_type='application/octet-stream', expected_size=1, actual_size=1, expected_checksum_sha256='0'*64, actual_checksum_sha256='0'*64, state=UploadState.READY, purpose=UploadPurpose.ATTACHMENT, created_at=now, expires_at=now+timedelta(hours=1), completed_at=now)
        session.add(upload)
        await session.flush()
        session.add(MessageAttachment(message_id=message_id, storage_object_id=upload.id, file_name='audit.bin', content_type='application/octet-stream', size=1, checksum_sha256='0'*64, position=0))
        await session.commit()
        await ChannelService(session).delete(owner, channel.id, 'audit-probe')
    async with db.sessions() as session:
        stored = await session.get(StorageObject, upload.id)
        links = await session.scalar(select(func.count()).select_from(MessageAttachment).where(MessageAttachment.storage_object_id==upload.id))
        storage = AsyncMock()
        removed = await UploadService(session, storage, None, settings).cleanup_abandoned()
        assert stored.state == UploadState.READY and links == 0 and removed == 0
        results['channel_delete_storage_orphan'] = {'state':stored.state.value,'links':links,'cleanup_count':removed}
    # 6: LiveKit reconciliation ignores revoked device session and revoked publish grants.
    livekit = AsyncMock()
    livekit.list_room_participants.return_value=[(voice_channel_room(server.id,voice.id),participant_identity(viewer.user.id,viewer.session.id))]
    async with db.sessions() as session:
        await ChannelService(session).set_override(owner,voice.id,OverrideTargetType.MEMBER,member_id,PermissionOverrideRequest(deny_permissions=int(Permission.SPEAK|Permission.STREAM)), 'audit-probe')
        device = await session.get(DeviceSession,viewer.session.id)
        device.revoked_at=datetime.now(UTC)
        await session.commit()
        queued=await reconcile_voice_participants(session,livekit)
        assert queued == 0 and livekit.remove_participant.await_count == 0
    results['livekit_revoked_session_and_publish_permissions'] = {'queued_evictions':queued,'remove_calls':livekit.remove_participant.await_count}
    # 7: Turning a public channel private does not notify users who lost access.
    async with db.sessions() as session:
        before=await session.scalar(select(func.max(OutboxEvent.sequence)).where(OutboxEvent.recipient_user_id==viewer.user.id)) or 0
        from orbitchat.communities.schemas import ChannelUpdate
        await ChannelService(session).update(owner,voice.id,ChannelUpdate(is_private=True),'audit-probe')
        events=list(await session.scalars(select(OutboxEvent).where(OutboxEvent.recipient_user_id==viewer.user.id,OutboxEvent.sequence>before)))
        assert not events
    results['lost_channel_access_notification'] = {'events_for_former_viewer':0}
    # 8: Replay carries full message snapshots after channel deletion.
    replay=await load_replay(SimpleNamespace(database=db),viewer.user.id,after=0,limit=500)
    leaked=[e for e in replay.events if e.type=='message.created' and e.data.get('message',{}).get('id')==str(message_id)]
    assert len(leaked)==1 and leaked[0].data['message']['content']=='Synthetic message'
    results['deleted_channel_message_replay'] = {'snapshot_still_returned':True}
    # 9: Multipart worker executes the attachment inspection synchronously on event loop.
    import orbitchat.uploads.worker as worker_module
    from minio.datatypes import Object
    payload=b'Synthetic inspection body'
    import hashlib
    upload_stub=SimpleNamespace(id=uuid7(),object_key='audit',expected_size=len(payload),expected_checksum_sha256=hashlib.sha256(payload).hexdigest(),claimed_content_type='text/plain')
    transfer_stub=SimpleNamespace(finalized_at=now)
    storage=SimpleNamespace(metrics=None,stat=AsyncMock(return_value=SimpleNamespace(size=len(payload))),get=AsyncMock())
    class Body(io.BytesIO):
        def release_conn(self): pass
    storage.get.return_value=Body(payload)
    worker=MultipartWorker(db,storage,settings)
    worker.claim=AsyncMock(return_value=(upload_stub,transfer_stub,uuid7()))
    worker.renew=AsyncMock(side_effect=RuntimeError('end probe before publication'))
    worker._failed=AsyncMock()
    original=worker_module.inspect_upload_file
    loop_thread=[]
    import threading
    def inspect(*args):
        loop_thread.append(threading.get_ident()==main_thread)
        return original(*args)
    main_thread=threading.get_ident()
    worker_module.inspect_upload_file=inspect
    try: await worker.run_once()
    finally: worker_module.inspect_upload_file=original
    assert loop_thread==[True]
    results['multipart_inspection_event_loop'] = True
    await db.close()
    print(json.dumps(results,indent=2))

asyncio.run(main())
```

### extra.py

```python
import asyncio
import json
from datetime import UTC,datetime
from types import SimpleNamespace
from unittest.mock import AsyncMock
from sqlalchemy import select
from sqlalchemy.exc import DBAPIError
from pydantic_core import PydanticSerializationError
from orbitchat.config import Settings
from orbitchat.db.session import Database
from orbitchat.db.models import User
from orbitchat.realtime.outbox import enqueue_event
from orbitchat.realtime.publisher import OutboxPublisher
from orbitchat.realtime.gateway import RealtimeConnection
from orbitchat.core.ids import uuid7

async def main():
    settings=Settings(environment='test',database_url='postgresql+asyncpg://audit:audit-only-disposable@orbitchat-audit-postgres:5432/audit')
    db=Database(settings)
    results={}
    ws=SimpleNamespace(receive_json=AsyncMock(return_value={'op':'ack'}),send_json=AsyncMock())
    conn=RealtimeConnection(ws,SimpleNamespace(database=db),settings,SimpleNamespace(user=SimpleNamespace(id=uuid7())),after=0)
    try:
        await conn._receiver()
    except PydanticSerializationError:
        results['invalid_ack_error_serialization']={'exception':'PydanticSerializationError','frames_sent':ws.send_json.await_count}
    else:
        raise AssertionError('invalid ack unexpectedly serialized')
    async with db.sessions() as session:
        user=await session.scalar(select(User).where(User.normalized_username=='audit_replay'))
        row=await enqueue_event(session,recipient_user_id=user.id,event_type='server.updated',occurred_at=datetime.now(UTC),data={})
        row.publish_attempts=32767
        await session.commit()
        user_id=user.id
    redis=SimpleNamespace(publish_batch=AsyncMock())
    publisher=OutboxPublisher(db,redis,poll_seconds=0.1)
    try:
        await publisher._publish_recipient(user_id,100)
    except DBAPIError as error:
        assert 'value out of int16 range' in str(error.orig)
        results['outbox_retry_smallint_overflow']={'exception':'DBAPIError / asyncpg DataError','value':32768,'reason':'value out of int16 range','redis_publish_calls':redis.publish_batch.await_count}
    else:
        raise AssertionError('counter overflow unexpectedly allowed')
    await db.close()
    print(json.dumps(results,indent=2))

asyncio.run(main())
```

### probe-results.json

```json
{
  "first_read_state_race": [
    "IntegrityError",
    "success"
  ],
  "stale_fanout_after_access_revoke": {
    "rest_denies_viewer": true,
    "new_message_enqueued_for_viewer": true
  },
  "concurrent_role_move_deadlock": [
    "40P01",
    "success"
  ],
  "member_list_n_plus_one": {
    "members": 2,
    "queries": 9
  },
  "retention_replay_internal_gap": {
    "deleted": 1,
    "sequences": [
      1,
      3
    ],
    "resync": null
  },
  "two_websockets_same_session_presence": "offline",
  "typing_timer_replacement_erased": true,
  "channel_delete_storage_orphan": {
    "state": "ready",
    "links": 0,
    "cleanup_count": 0
  },
  "livekit_revoked_session_and_publish_permissions": {
    "queued_evictions": 0,
    "remove_calls": 0
  },
  "lost_channel_access_notification": {
    "events_for_former_viewer": 0
  },
  "deleted_channel_message_replay": {
    "snapshot_still_returned": true
  },
  "multipart_inspection_event_loop": true
}
```

### extra-results.json

```json
{
  "invalid_ack_error_serialization": {
    "exception": "PydanticSerializationError",
    "frames_sent": 0
  },
  "outbox_retry_smallint_overflow": {
    "exception": "DBAPIError / asyncpg DataError",
    "value": 32768,
    "reason": "value out of int16 range",
    "redis_publish_calls": 0
  }
}
```

### unit-tests.log

```text
........................................................................ [100%]
72 passed in 1.28s
```

### migrations.log

```text
INFO  [alembic.runtime.migration] Context impl PostgresqlImpl.
INFO  [alembic.runtime.migration] Will assume transactional DDL.
INFO  [alembic.runtime.migration] Running upgrade  -> 20260713_0001, initial backend schema
INFO  [alembic.runtime.migration] Running upgrade 20260713_0001 -> 20260713_0002, add upload inspection metadata and attachment ordering
INFO  [alembic.runtime.migration] Running upgrade 20260713_0002 -> 20260713_0003, add LiveKit media grants and webhook state
INFO  [alembic.runtime.migration] Running upgrade 20260713_0003 -> 20260905_0004, Persist direct call invitations and atomic state transitions.
INFO  [alembic.runtime.migration] Running upgrade 20260905_0004 -> 20260909_0005, Version reaction snapshots and index paginated reactions and reply references.
INFO  [alembic.runtime.migration] Running upgrade 20260909_0005 -> 20260926_0006, Index accessible message search by text, scope, author and time.
INFO  [alembic.runtime.migration] Running upgrade 20260926_0006 -> 20260928_0007, Persist server bans, member timeouts and durable voice evictions for moderation.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0007 -> 20260928_0008, Add authoritative per-channel slowmode and index last channel message per author.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0008 -> 20260928_0009, Scope existing audit entries to servers and index authorized timeline filters.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0009 -> 20260928_0010, Index active server bans for stable cursor pagination.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0010 -> 20260928_0011, Retain ban-target hierarchy for later unban authorization.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0011 -> 20260928_0012, Persist scope-authorized pinned messages.
INFO  [alembic.runtime.migration] Running upgrade 20260928_0012 -> 20261009_0013, Allow zero-byte attachment objects without modifying existing rows.
INFO  [alembic.runtime.migration] Running upgrade 20261009_0013 -> 20261012_0014, Public profile pill appearance; existing users retain unset server preferences.
INFO  [alembic.runtime.migration] Running upgrade 20261012_0014 -> 20261013_0015, Persist resumable multipart sessions and recoverable verification leases.
INFO  [alembic.runtime.migration] Running upgrade 20261013_0015 -> 20261013_0016, Share legacy spool reservations across API instances.
```
