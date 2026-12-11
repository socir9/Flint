# Flint 0.2.31 · Remediacja niezależnego review

Baza `2bc1c1cbca542cef16cf5969a3caca2bd06f0184`. Kod i testy RC `725917a4bd87fd79563fb62704779133e340f50e`. Gałąź `work/flint-cross-platform-integration-20261210`. Raport niezależny obejmował FL-01–FL-11. Dowody bieżącego przebiegu są w `E:/Temp/opencode/flint-0231-remediation` oraz `E:/Temp/opencode/reviews/flint-0231-remediation-desktop`.

## Macierz FL-01–FL-11

| ID | Priorytet | RED na bazie | GREEN i status |
|---|---|---|---|
| FL-01 | P2 | Odczyt po zdarzeniach zachowywał stare dane A. Po sygnale utraty zdarzeń starsze wiadomości zostawały nieaktualne. `fl01-review-red.log`, `android-device-red.log`. | **VERIFIED**. Grupowanie zachowuje wszystkie ID. Nadmiar zdarzeń wymusza ponowne połączenie, a resynchronizacja obejmuje również starsze wczytane wiersze. Test zatrzymuje odczyt edycji do czasu stronicowania. `d3bae79`, `ef65d60`, `0f65234`. |
| FL-02 | P1 | Ten sam scenariusz na poprzednim podpisanym Arch kończył się kodem 1, `Invalid updater profile path`. `fl02-red.json`. | **VERIFIED**. Zwykły start działa przy niedostępnym magazynie aktualizacji. Ścieżki XDG pusta i względna używają tego samego katalogu domyślnego. Kontrolowany restart odrzuca dowiązanie i pozostawia jego cel nietknięty. `540d178`, `fl02-green.json`, `arch-package-cycle.log`. |
| FL-03 | P2 | Po symulowanym zatrzymaniu model zamykał WebSocket i nie odbierał późnego zaproszenia. `android-device-red.log`. | **VERIFIED** dla działającego procesu. Po zatrzymaniu modelu lokalny WebSocket dostarcza nowe zaproszenie, które tworzy rzeczywiste powiadomienie systemowe. Prośba o uprawnienie pojawia się na pierwszym planie. **BLOCKED** dla zawieszonego lub zakończonego procesu bez kanału push. `d3bae79`, `ef65d60`. |
| FL-04 | P3 | Statyczny test kontraktu wykazał, że Answer używa tej samej akcji otwarcia co dotknięcie powiadomienia. `FL-04-red.json`. | **VERIFIED**. Emulator wykonał faktyczny `PendingIntent`, a serwer kontrolny odebrał `accept` z właściwym ID. Test zatrzymuje się przed dostępem do urządzeń i LiveKit. `d3bae79`, `FL-04-green.json`. |
| FL-05 | P2 | Po zmianie indeksów miniatura pozostawała przy oryginalnym wierszu poza zakresem. `fl05-red.json`. | **VERIFIED**. Eksmisja odszukuje właściciela po ID, nawet gdy podpowiedź indeksu jest nieaktualna. Test sprawdza poprzedni i zastępczy wiersz. `fa1d6ab`, `desktop-green.json`. |
| FL-06 | P3 | Zmiana treści wiersza poza oknem zachowywała jego poprzednią wysokość. `fl06-red.json`. | **VERIFIED**. Zmiana treści unieważnia stary pomiar i przelicza pozycję z zachowaniem kotwicy. Delegaty pozostają ograniczone do viewportu. Aktualizacja rewizji treści nadal przegląda wszystkie wczytane wiersze. `fa1d6ab`, `desktop-green.json`. |
| FL-07 | P3 | Usunięty załącznik spoza wczytanej historii pozostawał w cache. `android-device-red.log`. Kolejne review wykazało mylenie błędu przejściowego z brakiem pliku. | **VERIFIED**. Test sprawdza HTTP 503, ponowienie, eksmisję po usunięciu oraz HTTP 404. Poprawka rozróżnia brak danych od pustej listy. Usunięcie unieważnia także stan otwartej siatki i wynik wyszukania. `d3bae79`, `ef65d60`, `0f65234`, `725917a`. |
| FL-08 | P2 | Zatrzymanie blokowało wywołującego i zwalniało zasób po dawnym limicie mimo trwającego callbacku. Obie asercje na bazie zakończyły się błędem. `fl08-red.json`. | **VERIFIED** w kontrolowanym teście callbacku. Właściciel zamyka przyjmowanie nowych danych i przenosi zwalnianie zasobów oraz pokoju na wątek roboczy po ostatnim callbacku. Próba fizycznego screenshare audio pozostaje **NOT RUN** w tym przebiegu. `6ea9a63`, `fl08-green-platform.json`. |
| FL-09 | P3 | Syntetyczny lokalny AC-3 odtwarzany przez właściwą ścieżkę był odrzucany. `fl09-red-actual.json`. | **VERIFIED**. Lokalny demukser AC-3 działa. Lista protokołów pozostaje ograniczona i próba playlisty nadal jest odrzucana. `fa1d6ab`, `desktop-green.json`. |
| FL-10 | P3 | Statyczny test wykazał, że akcja Decline przechodzi przez eksportowany launcher. `FL-10-red.json`. | **VERIFIED**. Prywatny, jawny i niezmienny `PendingIntent` dociera do nieeksportowanego odbiornika. Emulator wykonał akcję, a serwer dostał właściwe `decline` po walidacji zaproszenia. Launcher nie przetwarza dawnych danych Decline. `d3bae79`, `FL-10-green.json`. |
| FL-11 | P2 | Ponowne żądanie podglądu nie używało już posiadanego pliku i próbowało go ponownie pobrać. `android-device-red.log`. | **VERIFIED** dla własności pliku w modelu. Test ponownego wejścia w podgląd potwierdza użycie istniejącego pliku i usunięcie kopii przy zamknięciu. Wiązanie z odtworzeniem Compose sprawdzono w review. Fizyczny restart procesu z otwartym wideo pozostaje **NOT RUN**. `d3bae79`. |

Androidowe wyniki GREEN obejmują 34 testy Kotlin, 39 testów instrumentacyjnych w kontrolowanym AVD oraz 132 testy modułu platformowego. W pierwszej szerokiej próbie test dyktafonu przerwał dialog systemowy. Po nadaniu uprawnienia wyłącznie w AVD test przeszedł samodzielnie i w zestawie 39/39. Wcześniejszy harness akcji powiadomień przekroczył limit przy zamykaniu `ActivityScenario`. W wersji końcowej rzeczywisty `PendingIntent` został wykonany, a oba żądania zweryfikowane bez timeoutu. Windows zaliczył 126 testów klienta, osiem wirtualizacji historii i dwa miniaturek. Ręcznie uruchamiany benchmark był pominięty w standardowym przebiegu i wykonany osobno. CI dla lokalnych commitów **NOT RUN**.

## Pomiary wirtualizacji

Windows x64, debug, renderowanie programowe, trzy pomiary na wariant dla każdej długości historii. Poniżej mediany od otwarcia operacji do renderowania w ms. Surowe próby `baseline-*.json` i `greenbench-*.json` są w katalogu przeglądu desktopowego.

| Wiadomości | Otwarcie przed → po | Dopisanie przed → po | Przewijanie przed → po | Edycja przed → po | Aktywne wiersze w scenariuszach |
|---:|---:|---:|---:|---:|---:|
| 100 | 256,29 → 351,56 | 220,30 → 290,15 | 403,29 → 515,59 | 267,00 → 311,03 | 11–17 |
| 1 000 | 270,87 → 336,19 | 228,68 → 295,77 | 493,52 → 614,12 | 261,50 → 324,09 | 12–17 |
| 10 000 | 291,79 → 386,61 | 253,01 → 338,50 | 534,09 → 618,72 | 276,36 → 372,01 | 10–17 |

Liczba delegatów nie zmieniła się. Czasy po zmianie wzrosły również w operacjach przewijania i skoku. Ostatnie próby nakładały się z kompilacją Gradle, więc nie przypisuję różnicy FL-06. Niezależne review potwierdziło pełny skan geometrii po zmianie rewizji. Porównanie CPU, GPU i frame time na sprzęcie przy równym obciążeniu **NOT RUN**.

## Aktualizacja i odzyskiwanie

- **Windows x64** · autentyczny ZIP 0.2.30 pobrał podpisaną ofertę przez izolowany TLS i uruchomił 0.2.31 na prywatnym pulpicie. Osobna próba wymuszonej awarii startu przywróciła 0.2.30 i zachowała profil. `evidence/windows-portable-upgrade.json`, `evidence/windows-portable-rollback.json`. Setup i uninstaller 0.2.31 podpisano istniejącym certyfikatem. Ponowna próba instalacji Inno na tym RC **BLOCKED**. Gość QEMU odtworzył ekran blokady, lecz dostępne artefakty nie zawierały poświadczenia tego syntetycznego konta Administrator. Próby instalacyjnej nie zastępuję wcześniejszym wynikiem z innego wydania.
- **Arch x86_64** · realny `pacman -U` przeszedł 0.2.30-22 → 0.2.31-21 → 0.2.30-22. Oba binaria uruchomiły się w Xvfb, a pliki kontrolne profilu zachowały SHA-256. Dotychczasowy klient widzi i pobiera ofertę, lecz zatrzymuje instalację z powodu rozbieżności katalogu zakresu API. Nowe GUI sprawdziło podpisany feed po 25,09 s i zwróciło up-to-date w prawidłowym zakresie. Wcześniejsza próba testowa bez mapowania DNS na loopback przekroczyła limit. Należy użyć wcześniej zweryfikowanego [runbooka Arch](I:/OrbitChat-worktrees/flint-0.2.31-final-gates/linux/ARCH-UPGRADE-0.2.30-0.2.31.md). `evidence/arch-package-cycle.log`, `evidence/arch-auto-scan-r2.log`.
- **Android** · rzeczywista aktualizacja podpisanego Slinta 0.2.30 na podpisany Kotlin ARM64 0.2.31, `dev.flint`, versionCode 20231. Zachowano UID, czas pierwszej instalacji, stare pliki i sesję z testowego Android Keystore. Ustawienia zaimportowały się bez nadpisania po kolejnym starcie. Odrzucony niepełny plik pozostawił działające 0.2.30. Android odrzucił downgrade. Odzyskanie po poprawnej instalacji wymaga naprawczego APK z tym samym certyfikatem i wyższym versionCode. `android-package-upgrade/upgrade.json`. Inicjacja ze starego GUI, odświeżanie na pełnym backendzie oraz fizyczny Samsung **NOT RUN** z tym pakietem.

## Pochodzenie wydania i ograniczenia

| Artefakt | SHA-256 |
|---|---|
| ZIP Windows x86_64 | `33cfba898e2e591b364911931da01a2ff244cab106eb620239349861be8c234e` |
| Setup Windows x86_64 | `a430b3ff1d9a08fb92214b4b939453194a4b100707bdaf0e7c5d70b73465bd5a` |
| Pakiet aktualizatora Arch x86_64 | `833c4c8ba7e27651535aa3250b249a3e2ca66fbd8082ca93894a7fe726c80de0` |
| APK ARM64 | `8bc9ac92026c5ee6fd1f1f8e54f4d9cf8124befa0b1afdb1cbf7852c09c79275` |
| APK ARMv7 | `1b3e95be675527a316ffc1b0851e520f5c6a7766434bad60c09db25c0fcce74c` |
| APK x86_64 | `4f91732208ced0f996a7f18bb05b4a1f8cd755d313ae28ae4fbd2c32fc5ae2c1` |
| Manifest natywny | `592ecc4dd20c80664fc75c0938cfccb0c50ef0fb1050002fcb56d6b9e00c946d` |
| Manifest Android ARM64 | `28b118afaf4bac9ae478c438750495cc41b53f8b85fd4a0ea70969081e2e026b` |

APK zbudowano z `725917a4bd87fd79563fb62704779133e340f50e`. Windows z `ef65d602405f13779a70ff93b492997e6a131cfb`, Arch z `d3bae793d352bc0e14e792850f6b09913d5247a3`. Walidator inwentarza sprawdził wspólną linię historii i zerową różnicę plików poza `screenshare/android/**` między tymi commitami a źródłem RC. Istniejące podpisy Authenticode i APK zweryfikowano wraz z ABI, wersją i konfiguracją produkcyjną. Ed25519 zatwierdza manifest natywny, a jego SHA-256 i SHA-512 wiążą ZIP i pakiet mostu Arch. Dodatkowy pakiet `flint-chat` ma sumę kontrolną w inwentarzu. Manifest mobilny wiąże podpisany APK, a jego format nie przewiduje osobnego podpisu Ed25519. Pełne ścieżki i ponownie odczytane hashe są w `SHA256SUMS.txt` i `release-725917a4bd87-manifests-r1/artifact-manifest.json`.

**FL-03 przed produkcją.** Lokalnego adaptera WebSocket użyto na kontrolowanym backendzie. Dostawa po uśpieniu procesu wymaga zatwierdzonego dostawcy push. Adapter produkcyjny powinien wiązać token z sesją i urządzeniem, usuwać token po wylogowaniu lub unieważnieniu i przesyłać krótko ważny identyfikator zaproszenia bez danych rozmowy. Odczyt szczegółów i akcja użytkownika muszą przejść istniejącą autoryzację i sprawdzić ważność zaproszenia. Test integracyjny powinien objąć zaproszenie po zatrzymaniu aktywności, Doze i zakończeniu procesu, unieważnienie tokenu oraz wygaśnięcie zaproszenia. Mikrofon i pokój uruchamiają się przez dotychczasową ścieżkę akcji użytkownika. [Priorytety wiadomości FCM](https://firebase.google.com/docs/cloud-messaging/android/message-priority) · [Ograniczenia usług pierwszoplanowych Androida](https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start)

## Przegląd, changelog i retro

- Niezależny przegląd sprawdził jedenaście ścieżek. Pierwsza runda wykryła kolizję stronicowania z edycją, aktualizowanie otwartej siatki po unieważnieniu cache i brak inicjacji uprawnienia. Druga wykryła utratę kafelka po 503. Ponowne review `0f65234` nie wskazało blokującej usterki produktu. Poprawkę kolejności asercji z tego review zapisano w `725917a` i zweryfikowano w AVD.
- Changelog 0.2.31 obejmuje spójną historię po reconnect i podczas stronicowania, zdarzenia połączeń w systemowym powiadomieniu, odświeżanie załączników, sprzątanie plików podglądu i przechwytywania audio, geometrię edycji i eksmisję miniaturek, odtwarzanie lokalnego AC-3 oraz odporność startu Linuksa na konfigurację XDG i błędy magazynu aktualizacji.
- Retro · przed pakowaniem zamrozić SHA dla obu wrapperów z rygorem czystego worktree. Przed zestawem instrumentacji jawnie ustawić uprawnienia własnego AVD. Benchmarki z blokadą zasobów prowadzić osobno od kompilacji. Przy odtwarzaniu próby Inno zaczynać od odblokowanego, dedykowanego gościa. Szczegóły architektury są w lokalnym `architecture-review-remediation.html`.
- [PR #249](https://github.com/socir9/OrbitChat/pull/249) pozostaje otwarty i niescalony na `c53b2439a10617dc73b37832838be0b00e38727e`. Gałęzie źródłowe, worktrees, stash `ac98415d31f7ea4e16e901b46343188b4877bbae`, bundle i poprzednie artefakty zachowano. Wszystkie nowe artefakty są lokalne.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test — screenshare bin, chat-history-scale, thumbnail_viewport",
      "environment": "Windows x64, debug, programowy renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/reviews/flint-0231-remediation-desktop/desktop-green.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python -B windows_portable.py z lokalnym feedem TLS, osobno z --fail-start",
      "environment": "Windows x64, podpisane archiwa, prywatny pulpit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/windows-portable-rollback.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Uruchom kopię offline w QEMU i uruchom installed-gate.ps1 z podpisaną ofertą",
      "environment": "Windows Server 2022, zasób wyłącznie testowy, WHPX",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/windows-installed-vm/guest-q35-screen.png",
      "reason": "Logowanie przykładowego Administratora z poprzedniego gościa wymaga poświadczenia, którego nie było w dostępnych danych testowych."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python fl02-smoke.py z podpisanym klientem 0.2.31 w Docker --network none",
      "environment": "Arch x86_64, XDG względny, pusty i dowiązanie",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/fl02-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python fl02-smoke.py z poprzednim podpisanym klientem w Docker --network none",
      "environment": "Arch x86_64, przypięty wcześniejszy binarny klient",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/fl02-red.json",
      "reason": "Oczekiwany RED. Invalid updater profile path przy względnej ścieżce."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "run.ps1 -Mode final-package-cycle -Run r110 oraz automatic-scan.py auto-scan z mapą loopback",
      "environment": "Arch x86_64, kontener bez sieci zewnętrznej, Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/arch-auto-scan-r2.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "gradle :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest",
      "environment": "Android Kotlin, Gradle 8.11.1 offline i JDK 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/kotlin-regression-final-build-725917a.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "adb -s emulator-5566 shell am instrument -w -e class dev.flint.RealtimeRecoveryTest,dev.flint.FlintUiTest,dev.flint.MediaAndLifecycleTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Własny AVD, testowe wejście audio, radio wyłączone, lokalny WebSocket",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/evidence/android-device-all-725917a.log"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "adb install -r niepełnego APK, podpisany upgrade, am instrument fazy legacy/edited/restarted, próba downgrade",
      "environment": "Własny AVD, oryginalny Slint i podpisane Kotlin ARM64, offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-remediation/android-package-upgrade/upgrade.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "gradle :app:testReleaseUnitTest dla modułu Android platform",
      "environment": "Android Platform, deterministyczny callback PCM i syntetyczna własność zasobów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/reviews/flint-0231-remediation-desktop/fl08-green-platform.json"
    }
  ],
  "limitations": [
    "CI dla lokalnych commitów NOT RUN.",
    "Windows używał podpisanego runtime w trybie portable. Test Inno tego RC nie osiągnął środowiska zalogowanego gościa.",
    "Porównanie CPU, GPU oraz frame time pod kontrolowanym obciążeniem NOT RUN.",
    "FL-03 po wstrzymaniu lub zakończeniu procesu wymaga działającego kanału push.",
    "Test podpisanej migracji jest offline. Powtórzenie starego GUI, odświeżenia sesji na backendzie i pomiary fizycznego telefonu NOT RUN.",
    "Nowe GUI Arch sprawdza ofertę w zakresie API. Pełny auto-upgrade do przyszłej podpisanej wersji NOT RUN."
  ]
}
```
