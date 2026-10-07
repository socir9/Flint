# Aktualizacje OrbitChat

OrbitChat używa przypiętego feedu `https://ghostdrive.zapto.org/native/`.
Panel „About & updates” pokazuje wersję uruchomionego programu z
`CARGO_PKG_VERSION`, niezależnie od wersji oferowanej przez serwer.
Od 0.1.3 pobieranie pokazuje rzeczywiste odebrane bajty i procent podpisanego
rozmiaru. Weryfikacja podpisów i przygotowanie mają osobny wskaźnik bez
udawanego procentu. Odebranie 100% bajtów nie oznacza poprawnej weryfikacji.

## Windows

1. Check pobiera `native-update-manifest.json` przez HTTPS.
2. Verifier sprawdza Ed25519, podpisany schema/channel/version, publishedAt i
   expiresAt oraz przypięty origin i ścieżkę. Expiry i podpis są obowiązkowe.
3. Nowa wersja jest pobierana jako runtime ZIP, nie Setup.exe.
4. Size, SHA256/SHA512 i bezpieczna zawartość ZIP są weryfikowane. Przed stanem
   „ready to install” helper dodatkowo weryfikuje OS Authenticode app/helper,
   oczekiwanego publishera i dozwolony certyfikat. Niczego z ZIP nie uruchamia.
5. „Install” rozpakowuje i weryfikuje osobną transakcję. Aplikacja pozostaje
   otwarta i wyświetla „Restart now” oraz „Later”. Nowa wersja nie jest jeszcze
   aktywna. „Later” zamyka ustawienia i pozostawia przygotowaną aktualizację.
6. Dopiero „Restart now” ponownie weryfikuje transakcję i uruchamia niezależny
   helper. App zamyka się po potwierdzonym handoff.
7. Transakcja zachowuje poprzedni runtime, wymienia całe zweryfikowane drzewo
   i uruchamia nową aplikację.
   Gdy handoff rozpoczął starszy helper 0.1.0, nowy runtime uruchamia własny
   zweryfikowany metadata-only worker. Kopia helpera/dependencies jest odrębna
   od wymienianego runtime; worker czeka na ten sam installation lock i zapisuje
   metadata dopiero po terminalnym Complete/RolledBack.
8. Potwierdzenie startupu wiąże PID, nonce, wersję, trust identity i gotowość
   Slint/profilu. Nieudany startup powoduje rollback; przerwana transakcja ma
   recovery przed następnym startem.
9. Dopiero po zakończeniu transakcji DisplayVersion istniejącego wpisu Inno
   jest synchronizowany z wersją zweryfikowanego bieżącego runtime. Rollback i
   idempotentne recovery odczytują bieżące drzewo, nie wersję starego journalu.

Jedyny klucz to 64-bitowy HKCU:
`Software\Microsoft\Windows\CurrentVersion\Uninstall\{06A61DE5-408C-46E3-8688-98F6C342A80A}_is1`.
Sprawdzane są DisplayName, Publisher, InstallLocation, UninstallString i
jednoznaczny własny uninstaller. Zmieniany jest tylko DisplayVersion. Brak
wpisu oznacza portable/no-write; obcy lub uszkodzony wpis jest zachowany.
Błąd samych metadata jest jawnie raportowany i nie cofa działającego już
potwierdzonego procesu. Nie powstaje nowa pozycja Installed Apps.
Wynik trafia do `metadata-sync.json`; osobny worker zachowuje także
`result.json`/`error.json` we własnym katalogu transakcji. Weryfikacja podpisu
przed stanem Ready trzyma plik tylko do odczytu, blokuje jego podmianę
i porównuje hash z wcześniej zweryfikowanym ZIP-em.

Setup.exe jest bootstrap installerem. Normalna aktualizacja nie reinstaluje
Setup ani uninstallera; właściwym artefaktem updatera pozostaje ZIP.

## Arch Linux

Check i Ed25519/time/origin działają tak samo. Helper pobiera `.pkg.tar.zst`,
weryfikuje rozmiar, SHA256/SHA512 i namespace paczki. Przed instalacją potrzebne
są także podpisane aktualne rollback metadata i poprzednia paczka.

Przygotowanie i późniejszy restart wywołują zainstalowany
`/usr/bin/orbitchat-update` przez `pkexec`. Przygotowanie zachowuje zweryfikowane
paczki kandydata/rollbacku oraz kontekst użytkownika; nie zmienia instalacji.
Po wybraniu restartu pacman wykonuje transakcję; restart wraca do uwierzytelnionego wywołującego
UID/GID/HOME/XDG/profilu. Nieudany health/startup przywraca poprzednią paczkę,
a journal pozwala odzyskać przerwaną transakcję. Updater nie omija pacmana.
Nie zapisuje sudo password, nie dodaje NOPASSWD i nie osłabia polkit.

Wymagane rollback metadata również muszą być świeże. Refresh `current` nie
odnawia historycznych metadata rollbacku. Użyj istniejącej procedury
`refresh-manifest`/`publish-rollback` z [operacji release](verification/rust-production-release.md),
z kluczem pozostającym na signing host i atomic/CAS publication.
Aktualną ważność należy odczytać z podpisanego manifestu, także dla wersji
zainstalowanej przez użytkownika.

## Po tej zmianie kodu

| Poziom | Windows | Arch |
|---|---|---|
| 1: automatic check | YES | YES |
| 2: download + verification | YES | YES |
| 3: przygotowanie | „Install”, bez zamykania aplikacji | „Install” i polkit, bez zamykania aplikacji |
| 4: aktywacja/restart | Osobne „Restart now” | Osobne „Restart now” i polkit |

Pierwszy check działa w tle po 25 sekundach; potem co 6 godzin. Startup nie
czeka na sieć. Busy/ready updater nie uruchamia duplikatów. Dostępna wersja jest
pobierana przez ten sam helper; dopiero zweryfikowany staging otrzymuje status
gotowości do przygotowania instalacji w panelu About.
Automatyka nie otwiera modali ani nie uruchamia host notification. Failure
zostawia aplikację działającą, zapisuje diagnostykę i ponawia dopiero przy
następnym okresowym checku. Ręczne sterowanie nadal działa.

Instalacja i restart pozostają oddzielnymi decyzjami użytkownika. Call/direct call, recording,
upload, draft/attachments, media preview, screen sharing oraz busy dialog
blokują restart. Nawet idle nie oznacza zgody na silent forced restart.
Arch bez już udzielonej polityką autoryzacji wymaga polkit authentication przy
przygotowaniu/aktywowaniu, a nie przy check/download. Nie ma unattended install.

## Nieudany restart i katalog roboczy Windows

Helper pracuje poza wymienianym `runtime`. Skróty nowego Setup ustawiają katalog
roboczy na katalog aplikacji, a procesy updatera jawnie wybierają bezpieczny
katalog. Chroni to przed blokadą przeniesienia `runtime` przez odziedziczony
Windows current directory. Testy rzeczywistego updatera uruchamiają właściciela
z `cwd=runtime`, aby odtworzyć także stare skróty.

Po rollbacku About pokazuje, że aktualizacja nie została zainstalowana, oraz
wersję nadal działającej aplikacji. Dla tego stanu automatyczne ponawianie jest
wstrzymane do ręcznego „Retry update”. Raport jest odczytywany z ograniczonych,
podpisem powiązanych metadanych transakcji; nie ujawnia surowych ścieżek/logów.
Przygotowana transakcja bez uruchomionego helpera nie wymusza restartu przy
następnym otwarciu aplikacji. Samo zamknięcie po „Later” nie aktywuje aktualizacji.

Przed uruchomieniem transakcji helper czeka na osobny sygnał commit. Ostatnia
kontrola aktywnej pracy i blokada interakcji UI poprzedzają ten sygnał.
Odwołanie lub zerwanie połączenia przed commit zatrzymuje wyłącznie własny
oczekujący proces i potwierdza jego zakończenie. Utrata odpowiedzi po commit
nie przywraca przycisku ponowienia: aplikacja kończy zatwierdzony restart.
Odłożona transakcja jest ponownie sprawdzana pod kątem ważności obu manifestów.

Aktualizacja kodu helpera nie zmienia wstecz helperów już zainstalowanych.
Jeżeli stara wersja utknęła przy `moving-old`, jednorazowy Setup 0.1.3 naprawia
bootstrap i skróty, zachowując profil. Historyczne testy uruchamiające proces
spoza `runtime` nie stanowiły dowodu działania starego skrótu.

## Ważność i odnowienie metadata

Private stable default wynosi 720 godzin (30 dni). Verifier akceptuje dokładnie
30 dni; większy okres odrzuca. Public production/fixture default pozostaje
24 godziny. Expired, bezterminowe, >30d i niepodpisane metadata nadal odpadają.

Refresh to ten sam releaseVersion i te same immutable URL/size/hashes; zmienia
publishedAt/expiresAt i podpis. Nie wymaga buildu klienta ani uploadu binaries.
Canonical helper na zaufanym Windows signing host:

```powershell
python client/native/scripts/refresh-native-manifest.py `
  --public-trust <public-trust.json> `
  --authority-tool <orbitchat-release.exe> `
  --private-key-provider "$env:LOCALAPPDATA/OrbitChat/PrivateRelease/20261006" `
  --expected-sha <reviewed-clean-HEAD> `
  --output <client/native/artifacts/new-refresh-directory> `
  --ssh-target scr@192.168.1.16
```

Bez `--ssh-target` powstają tylko signed metadata i receipt. Publikacja używa
znanego SSH host key, podpisuje lokalnie, wysyła wyłącznie publiczne signed
bytes, sprawdza poprzedni hash i niezmienne pola, zachowuje historyczną kopię
i atomowo/CAS wymienia current. Publiczna kopia jest ponownie pobierana i
weryfikowana. Nie zmienia historycznych release directories ani Caddy.

Domyślny SSH jest unattended/key-based i wymaga istniejącego uprawnionego
publishera po stronie serwera. Skrypt nie instaluje sudo rules. Ręczny operator
może użyć `--ssh-password-prompt` z lokalnym Paramiko: SSH/sudo password pozostaje
w pamięci, nigdy w argv/config/logach. Ed25519 key jest CurrentUser-DPAPI poza
Git i wchodzi do release authority przez anonimowy stdin; nie trafia na serwer.

## Co operator musi utrzymywać

- Dostępny HTTPS feed i current, który nie jest expired.
- Poprawny Ed25519 podpis oraz pinned public key/config w kliencie.
- Artefakty w trusted feed path, z identycznymi size/SHA256/SHA512.
- Windows OS trust i dokładny private Authenticode publisher/certificate pin.
- Poprawne paczki pacman i dostępne rollback metadata/packages na Arch.
- Bezpieczny signing key/provider oraz plan odnowienia/rotacji certyfikatów.

Aby feed działał miesiącami: preferowany wariant A to Task Scheduler na
istniejącym zaufanym Windows signing host, np. cotygodniowy refresh 720h pod
tym samym kontem mającym DPAPI/provider. Host musi być uruchomiony, źródło
reviewed/clean, a SSH i wąskie uprawnienia publication skonfigurowane wcześniej.
Nie zakładamy, że obecny password-only dostęp daje unattended publisher.
Monitoruj nieudane zadania i alertuj przed expiry; po ponad 30 dniach wyłączenia
hosta feed może wygasnąć. Ten PR dostarcza helper, nie rejestruje zadania ani nie
przechowuje credentials. Wariant B na przyszłość to oddzielny bezpieczny signing
service/key storage z audytem i wąską autoryzacją metadata-only publication.
