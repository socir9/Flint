# Flint 0.2.31 · Druga remediacja niezależnego review

Punkt odniesienia `725917a4bd87fd79563fb62704779133e340f50e`. Kod lokalnego RC `5c491e774fb336aa30c5c391d952b12ad9eb0712`. Wejście wydania Windows i Arch `318ca57730855153d9fee92843ad2f7f77936b3e`, przed zmianami ograniczonymi do Androida. Raport wejściowy `E:/Temp/opencode/reviews/FLINT-0.2.31-INDEPENDENT-RE-REVIEW.md`. Dowody, polecenia i surowe pomiary w `E:/Temp/opencode/flint-0231-second-review`.

## Macierz FL-01–FL-11

| ID | Stan | Reprodukcja i regresje |
|---|---|---|
| FL-01 | VERIFIED | RED 4/4 na przypiętej bazie. Opóźniona strona nadpisywała edycję i wskrzeszała usunięcie, długi GET wpisywał starszą treść, a odpowiedź PATCH zastępowała nowszą edycję. Kolejny RED wykazał czwarte żądanie pod ciągłymi zmianami. GREEN obejmuje wszystkie cztery wyścigi, limit trzech prób, zachowanie kursora, ponowienie ręczne i porzucenie strony poprzedniej rozmowy. Numer zdarzenia jest odnotowany przed umieszczeniem w kolejce lub ACK. Scalenie porównuje `edited_at`, zachowuje tombstone i najnowszą rewizję reakcji. Wspólny licznik konta jest potrzebny, bo zdarzenia edycji i usunięcia nie gwarantują ID rozmowy. `cba5caa`, `6695ee2`. |
| FL-02 | VERIFIED | Zaktualizowane binarium Arch uruchomiło się przy pustym i względnym XDG. Uruchomienie kontrolowane odrzuciło dowiązanie bez zapisu w celu. `evidence/fl02-final.json`. |
| FL-03 | VERIFIED dla procesu działającego, BLOCKED dla dostawy push | Prawdziwa aktywność przechodzi w STOPPED. Uwierzytelniony WebSocket dostarcza `call.state_changed`, system Android pokazuje powiadomienie, a po przywróceniu aktywności jej własny model wykonuje Answer na kontrolowanym REST. Stany Doze i utrata procesu wymagają osobnego adaptera dostawy. `18cf883`. |
| FL-04 | VERIFIED | Statyczny kontrakt osobnej akcji i test faktycznego `PendingIntent` z własnym modelem aktywności. REST odbiera `accept` z ID zaproszenia. Serwer testowy zwraca 409 przed LiveKit i dostępem do urządzeń. |
| FL-05 | VERIFIED | Dwie regresje viewportu uruchomiono ponownie na zachowanym zestawie testowym. Własność miniatury po przesunięciu indeksów i opróżnienie zakresu po zmianie rozmowy. Źródło testowanego modułu eksmisji pozostaje zgodne z tym zestawem. |
| FL-06 | VERIFIED | Początkowy RED przywracał estymatę 9 968 px po przyjęciu 10 075 px. Drugi RED na `bcce8ed` tracił zmierzoną wysokość po małym przewinięciu z równoczesną edycją. Zachowano pomiary rzeczywiście zatrzymanych delegatów. Wiersz wyłączony z projekcji po edycji wraca do estymaty przy następnym przeliczeniu z kotwicą. Dopisanie i edycja aktualizują wskazane indeksy i nowy ogon. Publikacja miniatur aktualizuje tylko projekcję. `bcce8ed`, `318ca57`. |
| FL-07 | VERIFIED | Próby sieciowe Androida pokrywają usunięcie oryginału, HTTP 503 z zachowaniem możliwości ponowienia oraz potwierdzony HTTP 404. |
| FL-08 | VERIFIED w testach SDK/PCM | RED Stop i End przy wstrzymanym PCM oraz End podczas zawieszonej publikacji audio zastępczego ekranu. GREEN potwierdza wczesne zakończenie publikacji wideo, gotowość stanu ekranu, zamknięcie przyjmowania callbacków, anulowanie zawieszonej publikacji i kolejność zwolnienia capturera oraz pokoju. Drenaż PCM nie trzyma blokady operacji mediów. Testy używają kontrolowanego SDK i syntetycznego PCM. `478ceff`, `5c491e7`. |
| FL-09 | VERIFIED | Przeszedł test lokalnego AC-3 na zachowanym binarium niezmienionego modułu dźwięku. Fizyczne urządzenia pozostawały wyłączone. Zmiany FL-06 zachowują dotychczasowe listy protokołów i demukserów. |
| FL-10 | VERIFIED | Statyczny kontrakt nieeksportowanego odbiornika i niezmiennego `PendingIntent`. AVD wykonał Decline i zweryfikował właściwe żądanie REST. |
| FL-11 | VERIFIED dla modelu | Instrumentacja sprawdziła użycie istniejącej kopii wideo i zwolnienie jej przy zamknięciu. Fizyczna rekreacja urządzenia podczas oglądania pozostaje NOT RUN. |

## FL-03 · warunki dostawy

Serwer zapisuje `call.state_changed` w outboxie. Inwentaryzacja `server/`, `infra/`, `deploy/` i projektu Gradle Androida wykazała brak zarejestrowanego dostawcy push, rejestracji urządzeń, wysyłki i powiązania rejestracji z autoryzacją. Lokalna fixture przechodzi przez istniejący uwierzytelniony WebSocket, proces i rzeczywiste powiadomienie. Próba Answer uruchamia istniejącą ścieżkę po wznowieniu tej samej aktywności. Pełne uruchomienie z samego powiadomienia po zakończeniu procesu pozostaje osobną bramą.

| Stan | Wymaganie i dowód |
|---|---|
| Zatrzymana aktywność, wykonywalny proces | Uwierzytelniona dostawa, akcja i termin zaproszenia w AVD. |
| Doze | System ogranicza zwykłą sieć do okien konserwacji. Brakuje dostawcy dostawy pilnego powiadomienia. E2E BLOCKED. |
| Proces zwyczajnie zakończony | Potrzebny systemowy odbiorca wiadomości dostawcy, powiązany z konkretną instalacją i sesją. E2E BLOCKED. |
| Force-stop użytkownika | Oczekiwany przypadek negatywny. Android 15 utrzymuje stan zatrzymania do interakcji użytkownika i anuluje oczekujące `PendingIntent`. Aplikacja ma ponownie odczytać stan po zwykłym uruchomieniu. |

Próba push wymaga osobnego projektu testowego dostawcy i wariantu APK z działającą rejestracją urządzenia. Backend musi autoryzować rejestrację, wiązać ją z kontem, sesją i instalacją oraz unieważniać po wylogowaniu lub wygaśnięciu. Adapter outboxa powinien nadawać krótkie TTL, deduplikować zaproszenia, obsługiwać nieważne rejestracje i przesyłać minimum danych. Uwierzytelniony odczyt zaproszenia sprawdza jego ID, uprawnienie i ważność. Kamera, mikrofon i LiveKit uruchamiają się przez dotychczasowe zgody i akcję użytkownika. Próba dodatnia osobno dla Doze i zakończonego procesu, próba ujemna dla force-stop, wygasłego zaproszenia i unieważnionej sesji. [Doze i App Standby](https://developer.android.com/training/monitoring-device-state/doze-standby) · [Dostawa FCM](https://firebase.google.com/docs/cloud-messaging/android-message-priority) · [Rejestracje FCM](https://firebase.google.com/docs/cloud-messaging/manage-tokens) · [Stan zatrzymania Android 15](https://developer.android.com/about/versions/15/behavior-changes-all#stopped-state)

## Wydajność

Windows x64, zoptymalizowany Rust `opt-level=3`, ThinLTO i statyczny CRT, Slint 1.18.1, renderer programowy, 1000 × 740. Każda komórka ścienna to mediana/P95 w ms dla 12 świeżych procesów na wariant i długość. Kolejność trzech wariantów była rotowana. Kompilatory zakończyły pracę. Własny gość QEMU miał stan `paused`, emulator Android był zakończony. Aktywność pozostałych procesów hosta zmieniała się w trakcie prób. Windowsowy czas CPU dotyczy całego scenariusza, a RAM to szczytowy working set. Każda operacja renderowała sześć klatek.

| Wiadomości | Otwarcie | Dopisanie | Edycja | Przewijanie | CPU procesu [ms] | RAM [MiB] |
|---:|---:|---:|---:|---:|---:|---:|
| 100 | 11,91/13,57 → 11,84/12,66 | 8,82/11,19 → 8,71/9,48 | 9,24/10,75 → 9,15/10,60 | 14,56/18,43 → 14,84/15,49 | 78,13 → 78,13 | 22,85 → 22,89 |
| 1000 | 12,14/15,43 → 12,16/12,99 | 9,12/11,18 → 8,99/10,78 | 9,45/10,71 → 9,15/9,77 | 17,29/19,54 → 17,57/21,31 | 78,13 → 78,13 | 23,33 → 23,42 |
| 10000 | 14,98/16,23 → 14,52/15,90 | 11,52/12,14 → 9,96/10,62 | 12,54/13,91 → 9,92/10,81 | 17,54/19,84 → 17,48/20,57 | 93,75 → 93,75 | 29,71 → 29,81 |

Przy 10 000 wiadomości zmiana zmniejszyła medianę edycji o 20,9% i dopisania o 13,5%. Mediana przewijania była stabilna. Sam P95 przewijania wzrósł o 1,77 ms dla 1 000 i 0,73 ms dla 10 000. Zestaw z bazy sprzed pierwszej remediacji dał przy 10 000 odpowiednio 9,55 ms dla edycji, 10,75 ms dla dopisania i 18,79 ms dla przewijania. Wynik potwierdza dodatkowy koszt przeliczania geometrii po edycji. W bieżącej serii wcześniejszy wzrost o 24% dla samego przewijania się nie powtórzył.

Projekcja poprzedniego RC czytała i haszowała cały model po rewizji treści. Teraz wykorzystuje indeksy znane publikującemu i tylko nowy ogon. Zastąpienie modelu lub zmiana jego kolejności nadal wymaga pełnego uzgodnienia. Pomiar obejmuje projekcję i programowe klatki Slint. Próbki P95 klatki dla edycji przy 10 000 wyniosły 1,48 → 1,53 ms, a dla przewijania 4,57 → 5,03 ms. We wszystkich wariantach utrzymano 10–17 delegatów. Osobny pomiar całego klienta z GPU jest NOT RUN. Surowe klatki, odchylenia i SHA-256 binariów są w `perf/final/release-benchmark.json`. Pierwszy pomiar po poprawce, zapisany w `perf/release-benchmark.json`, zawiera wcześniejszy wariant `bcce8ed` i większe obciążenie hosta.


## Weryfikacja wydania

- **Windows x64.** Dziewięć testów historii w zoptymalizowanym buildzie, dwa testy miniaturek i lokalny AC-3. Nowy podpisany ZIP przeszedł aktualizację portable 0.2.30 → 0.2.31 przez izolowany lokalny HTTPS oraz rollback po wymuszonym błędzie startu. Profil zachowany w obu próbach. W odłączonym gościu Windows Server 2022 podpisany Inno 0.2.30 zainstalował prawdziwy runtime. Z tej instalacji wykonano oba scenariusze z podpisanym archiwum 0.2.31. Wymuszony błąd zakończył się `rolled-back`, a zwykłe przejście `complete`. Oba zachowały profil i spójny wpis `DisplayVersion`. Przy 0.2.31 zweryfikowano nonce startu, proces właściwego klienta, podpisy, hash pliku i potwierdzenie odłączonego workera metadanych. Pierwszą próbę przerwano w preflight gościa. Następna użyła rejestru i listy interfejsów do weryfikacji izolacji oraz zakończyła się `installed-mode-gate PASS`.
- **Arch x86_64.** Podpisany pakiet aktualizatora przeszedł rzeczywisty `pacman -U` 0.2.30-22 → 0.2.31-21 → 0.2.30-22 z zachowaniem plików profilu i z uruchomieniem w Xvfb. Stare GUI pobrało oba pakiety, po czym helper odrzucił rozbieżność zakresu API przed utworzeniem transakcji. Aktualizacja z 0.2.30 wymaga ręcznego `pacman -U` po weryfikacji podpisanego manifestu i skrótu nowego pakietu. Nowe GUI sprawdziło podpisany feed w izolacji po 25,09 s i zwróciło `up-to-date` w prawidłowym katalogu zakresu. Pełne automatyczne przejście do późniejszej podpisanej wersji pozostaje NOT RUN.
- **Android.** 36 Kotlin, 46 instrumentacji oraz 134 testy modułu platformowego. Wznowienie scenariusza FL-01 po trzech zmianach doszło do rzeczywistego odczytu strony. Podpisany Kotlin ARM64 20231 z zachowanym UID, Keystore, pierwszą datą instalacji i ustawieniami zastąpił podpisany Slint ARM64 20230. Android odrzucił niepełny plik i downgrade. Sesja testowa była offline. Dostępny był wyłącznie izolowany AVD. Kontrolowany proces potwierdził `IDLE` w Doze, zakończenie bez flagi stopped, ustawienie flagi przez force-stop i jej usunięcie po normalnym starcie. Fizyczny telefon i rozmowa przez działający kanał push pozostają bez bieżącego testu.
- **Ślady prób.** Pierwszy GREEN testu opóźnionej publikacji audio trafił w wyścig samego harnessu przed wejściem do mocka SDK. W finalnej próbie synchronizacja przez latch dała 134/134. Próba linkowania testu FL-06 bez ThinLTO wykazała niezgodność z rlib Slinta. Powtórzenie zachowało ThinLTO i wykazało oczekiwany RED 101. Ostateczny GREEN release ma kod 0. Narzędzia pakowania wykonano na końcowym drzewie. Osobny etap budowy Inno połączył podpisany ZIP z dokładnym końcowym commitem instalatora.

Źródło APK i instalatora Windows to `5c491e774fb336aa30c5c391d952b12ad9eb0712`. ZIP Windows i pakiety Arch zbudowano ze wskazanego wcześniej `318ca57730855153d9fee92843ad2f7f77936b3e`. Weryfikator potwierdził przodka, czyste natywne wejścia i zerową różnicę źródła poza `screenshare/android/**`. Certyfikat Authenticode i certyfikat podpisu APK są zgodne z przypiętą polityką wydania. Manifest Ed25519 wiąże ZIP i pakiet mostu Arch przez SHA-256, SHA-512 i rozmiar. Dodatkowy pakiet Arch `flint-chat` ma sumę inwentarza. Manifest mobilny wiąże podpisany ARM64 przez metadane aktualizatora i SHA-256.

| Plik | SHA-256 |
|---|---|
| `OrbitChat-Rust-0.2.31-native-runtime-windows-x86_64.zip` | `304f6cce70815bb755db2ef59aecdcbba796bb80e181474a001ce56f2f1ae34d` |
| `OrbitChat-Setup-0.2.31-x86_64.exe` | `fb71541d1dac4b4a95b051f76540a0d75fed2ff507aa346b175a8c6018929992` |
| `orbitchat-rust-0.2.31-21-x86_64.pkg.tar.zst` | `d1393174540ecbd63f6da7c3f4fe8fcfc0496f1f96c634707440487777ed4d82` |
| `Flint-Kotlin-0.2.31-arm64-v8a.apk` | `0f1d3ae2dcd8c6adba3228bad94a2a2c99ef52d4a7f0fd8c4ff4223b39c10f9f` |
| `Flint-Kotlin-0.2.31-armeabi-v7a.apk` | `6618959ac5f0e15d3176be62aa711798be8c346b52c0c5ecd7ef602363a71736` |
| `Flint-Kotlin-0.2.31-x86_64.apk` | `ca428f384ca9ad1d4db7e043bfad2971011cc0940f3a956860befd5e07bd9a7b` |
| `native-update-manifest.json` | `be3572d79123e2459ccbbff61c0cdab9e5ac8d2dfa92752d6b59a3c1b9ea880a` |
| `mobile-update-manifest.json` | `b41498932e95d17aca18bd68f0cea0374adda76947ac51f069010e0fa7e11da8` |

Weryfikacja obejmuje 16 eksportów. Pełny inwentarz `release-5c491e774fb3-manifests-r1/artifact-manifest.json`. Lista `SHA256SUMS.txt` jest w katalogu dowodów.


Przegląd niezależny zgłosił trzy przypadki brzegowe. Ponowne review `5c491e7` potwierdziło anulowanie korutyny zastępczego audio, zachowanie zmierzonych delegatów i ograniczenie ponowień historii. Weryfikacja standardów potwierdziła `git diff --check` i nowe trailery `Test-Evidence`. Starsza historia commitów pozostała zachowana. Dodatkowy raport architektury `architecture-second-review.html` znajduje się poza repozytorium.

[PR #249](https://github.com/socir9/OrbitChat/pull/249) pozostaje otwarty i niescalony. Wszystkie commity i artefakty tej remediacji są lokalne. CI dla lokalnego kodu ma stan NOT RUN. Gałęzie źródłowe, worktrees, stash, bundle i poprzednie artefakty zachowano.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "E:/Temp/opencode/flint-0231-second-review/perf/rc-final.exe --test-threads=1 --nocapture",
      "environment": "Windows x64, zoptymalizowany Slint z rendererem programowym",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/desktop-final-tests.json"
    },
    {
      "platform": "Windows",
      "area": "visual",
      "kind": "automated",
      "command": "python -B E:/Temp/opencode/flint-0231-second-review/perf/final/measure-release.py E:/Temp/opencode/flint-0231-second-review/perf/original.exe E:/Temp/opencode/flint-0231-second-review/perf/rc-before.exe E:/Temp/opencode/flint-0231-second-review/perf/rc-final.exe",
      "environment": "Windows x64, trzy warianty, 108 procesów, bez kompilatorów",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/perf-final.json"
    },
    {
      "platform": "Linux",
      "area": "client",
      "kind": "automated",
      "command": "docker run --rm --network none --mount type=bind,src=E:/Temp/opencode/flint-0231-second-review,dst=/audit,readonly --entrypoint /usr/bin/python flint-0231-arch-signed-validation:local /audit/fl02-smoke.py /audit/release-318ca5773085-linux-r1/linux-release/screenshare",
      "environment": "Arch x86_64, finalne binarium i izolowany XDG",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/fl02-final.json"
    },
    {
      "platform": "Linux",
      "area": "integration",
      "kind": "automated",
      "command": "pwsh -NoProfile -File E:/Temp/opencode/flint-0231-second-review/arch-upgrade/harness/run.ps1 -Mode final-package-cycle -Run r210",
      "environment": "Arch x86_64, sieć wyłączona, podpisany manifest i kontrolne profile",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/arch-package-cycle.log"
    },
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "I:\\fdt-w1210\\debug\\deps\\thumbnail_viewport-77d5334b3c542d2a.exe --test-threads=1 --nocapture",
      "environment": "Windows x64, zachowane binarium niezmienionego modułu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/fl05-retained-suite.json"
    },
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "command": "I:\\fdt-w1210\\debug\\deps\\screenshare-977292c2a72eef5c.exe --exact call_sounds::settings::tests::validates_a_local_ac3_sound --nocapture",
      "environment": "Windows x64, niezmieniona ścieżka lokalnego AC-3",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/fl09-ac3-actual.json"
    },
    {
      "platform": "Other",
      "area": "integration",
      "kind": "automated",
      "command": "adb -s emulator-5568 shell am instrument -w -e class dev.flint.RealtimeRecoveryTest,dev.flint.FlintUiTest,dev.flint.MediaAndLifecycleTest,dev.flint.IncomingCallLifecycleTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Własny AVD API 36, lokalny backend kontrolny, świat odłączony",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/android-device-final.log"
    },
    {
      "platform": "Other",
      "area": "client",
      "kind": "automated",
      "command": "I:\\OrbitChat-cache\\tools\\gradle-8.11.1\\bin\\gradle.bat -p screenshare/android/platform --offline --no-daemon --max-workers=1 -Pkotlin.compiler.execution.strategy=in-process -Dorg.gradle.jvmargs=-Xmx1280m :app:testReleaseUnitTest",
      "environment": "JDK17 i symulowane SDK LiveKit, 134 testy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/fl08-final-platform-r2.json"
    },
    {
      "platform": "Other",
      "area": "integration",
      "kind": "automated",
      "command": "pwsh -NoProfile -File E:/Temp/opencode/flint-0231-second-review/android-package-upgrade/upgrade.ps1",
      "environment": "Własny AVD, test podpisanych APK ARM64 i testowy Android Keystore",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/android-package-upgrade/upgrade.json"
    },
    {
      "platform": "Windows",
      "area": "integration",
      "kind": "automated",
      "command": "python -B I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/windows-upgrade/windows_portable.py E:/Temp/opencode/flint-0231-second-review/windows-portable-rollback I:/OrbitChat-worktrees/flint-rc-closure-artifacts/pr-readback/windows-live.zip I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/previous.json E:/Temp/opencode/flint-0231-second-review/release-318ca5773085-windows-r1/OrbitChat-Rust-0.2.31-native-runtime-windows-x86_64.zip E:/Temp/opencode/flint-0231-second-review/release-5c491e774fb3-manifests-r1/native-update-manifest.json --tls-harness I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/linux-upgrade/harness --fail-start",
      "environment": "Prywatny pulpit Windows x64, lokalna certyfikowana oferta i celowy błąd startu",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/windows-portable-rollback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cmd.exe /k D:\\run.cmd",
      "environment": "Windows Server 2022, odłączony gość QEMU, rzeczywisty Inno i podpisane archiwum",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/windows-inno-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:/Temp/opencode/flint-0231-second-review/perf/scroll-edit-red/probe.exe --test-threads=1 --exact same_geometry_visible_edit_retains_an_accepted_measurement --nocapture",
      "environment": "Windows x64, źródło bcce8ed i regresja równoczesnej edycji z przewijaniem",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/fl06-scroll-red.json",
      "reason": "Oczekiwany RED. Przewinięcie zmieniło przyjętą wysokość nadal zamontowanego delegata."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "Sprawdź urządzenia przez adb devices -l, następnie wykonaj fizyczną próbę Stop i End ze współdzielonym ekranem",
      "environment": "Samsung i kontrolowany peer LiveKit",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/flint-0231-second-review/evidence/devices-final.txt",
      "reason": "W bieżącym przebiegu wykryto wyłącznie izolowany emulator. Telefon fizyczny był niedostępny."
    }
  ],
  "limitations": [
    "Hosted CI dla lokalnych commitów NOT RUN.",
    "FL-03 dla Doze i zakończonego procesu jest BLOCKED przez brak uwierzytelnionego dostawcy push. AVD potwierdził stany systemowe i zachowanie force-stop.",
    "Pomiary release obejmują programowe klatki Slint i spójne scenariusze modelu. Pełny klient z GPU NOT RUN.",
    "Na Androidzie migracja używała podpisanych APK i syntetycznej sesji offline. Ponowne odświeżenie na pełnym backendzie oraz fizyczne media NOT RUN.",
    "Arch 0.2.30 wymaga ręcznego pacman -U. Nowe GUI potwierdziło podpisany kanał. Automatyczna instalacja kolejnej podpisanej wersji NOT RUN."
  ]
}
```
