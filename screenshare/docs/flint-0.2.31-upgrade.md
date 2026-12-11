# Flint 0.2.31 — zgodność aktualizacji

Lokalny kandydat w `work/flint-cross-platform-integration-20261210`, na podstawie kodu z PR #249 `c53b2439a10617dc73b37832838be0b00e38727e`. Pełna historia audytów pozostaje w lokalnym worktree. Publiczna gałąź PR odpowiada wyjściowemu kandydatowi 0.2.30.

## Changelog

- Windows uruchamia odłączony helper metadanych także w pakiecie ze statycznym CRT, zachowując weryfikację podpisanych plików.
- Windows i Arch Linux mają wersję 0.2.31. Most aktualizacji Arch przechodzi z `orbitchat-rust 0.2.30-22` na `0.2.31-21`. Odrębny pakiet `flint-chat` do instalacji bezpośredniej ma wersję `0.2.31-1`.
- Linux dzieli regułę wyznaczania katalogu aktualizatora między aplikacją i helperem. Ścieżka uwzględnia nazwę profilu oraz adres API przy przygotowaniu transakcji i potwierdzaniu gotowości po starcie.
- Wydanie Android Kotlin/Compose zachowuje identyfikator Slinta `dev.flint` i zwiększa kod do 20231. Wydanie debug zachowuje osobną tożsamość `dev.flint.kotlin`.
- Kotlin odczytuje istniejący sejf sesji i zapisuje po odświeżeniu format zgodny ze Slintem. Błędy przejściowe dostępu pozostawiają sejf. Znany uszkodzony format i definitywne wygaśnięcie wymagają nowego logowania.
- Pierwszy start importuje motyw, obsługiwane preferencje przechwytywania i audio oraz zapamiętaną nazwę i wybór zapamiętywania. Każdy jawny wybór Kotlin ma pierwszeństwo, a znacznik i ustawienia są zapisywane jedną transakcją. Oryginalne pliki aplikacji pozostają dostępne przy odzyskaniu Slinta.
- Ekran aktualizacji Compose używa kanału Android ARM64 wraz z walidacją pakietu, wersji, SHA-256 i podpisu oraz systemowym potwierdzeniem instalacji.

## Preflight

Publiczne podpisane manifesty natywne stable i 0.2.30 odpowiadały tej samej wersji i sumie. Publiczna wersja Android to 0.2.29, kod 20229. Wersjonowane adresy 0.2.31 zwróciły HTTP 404. Na origin i lokalnie brakowało tagu 0.2.31. Android 0.2.30 użyty jako wejście w próbach pochodzi z zachowanego archiwum lokalnego, a nie z aktualnego kanału publicznego. [Manifest natywny](https://ghostdrive.zapto.org/native/native-update-manifest.json) · [Manifest Android](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json)

Podczas zmiany APK Android zachowuje UID i katalog aplikacji, jeśli zgadza się identyfikator i podpis. Próba migracji ma sprawdzić również odczyt przez ten sam alias Android Keystore po wymianie pakietu. [Reguły aktualizacji Androida](https://developer.android.com/google/play/app-updates) · [Android Keystore](https://developer.android.com/privacy-and-security/keystore)

## Zakres danych i odzyskiwania

Sejf `no_backup/session.enc` pozostaje w swoim miejscu. Ustawienia i pliki Slinta pozostają źródłem do cofnięcia. Kotlin mapuje także pięć kolorów własnego motywu oraz FPS 24 i 120. Wybór urządzeń, niestandardowe dźwięki, ustawienia geometrii połączenia i styl układu wiadomości Slinta pozostają w przechowywanych plikach. Kotlin stosuje własne kontrolki, ustawienia domyślne i odtwarza dane konta z serwera.

Android PackageManager chroni dane po odrzuconej aktualizacji. Dla zatwierdzonej wersji produkcyjnej plan odzyskania to podpisane wydanie naprawcze z tym samym identyfikatorem i wyższym kodem lub odtworzenie całej odtwarzalnej instalacji testowej.

## Wyniki wyjściowego kandydata `233fa0c`

Kod produkcyjny wszystkich końcowych pakietów pochodzi z `233fa0c9930288a08cf6ffdf1c4cd5de6360cd7d`. Weryfikacja obejmuje podpis Authenticode klienta, helpera, instalatora i deinstalatora Windows, podpis Ed25519 manifestu obejmującego ZIP Windows oraz most Arch i dotychczasowy podpis wydania Android. Odmiana `flint-chat` do bezpośredniej instalacji ma sprawdzoną sumę SHA-256. Manifest Androida określa wersję, rozmiar, SHA-256 i tożsamość podpisanego APK. Szablon obecnego kanału Android nie stosuje osobnego podpisu Ed25519 dla JSON.

| Scenariusz | Stan | Dowód i granice |
| --- | --- | --- |
| Windows 0.2.30 → 0.2.31 | VERIFIED | Stary podpisany helper wykrył aktualizację i zweryfikował pobieranie przez izolowany HTTPS. Nowy podpisany klient zgłosił gotowość z nonce. Syntetyczny profil pozostał bajtowo zgodny. |
| Windows awaria startu 0.2.31 → 0.2.30 | VERIFIED | Wymuszono niedostępność katalogu profilu nowego procesu. Helper odtworzył oryginalny runtime, a starszy klient ponownie uruchomił się w prywatnym pulpicie. |
| Aktualizacja Arch przez zwykły przycisk 0.2.30 | FAILED | Stary klient podaje `profiles/default`, stary helper wymaga ścieżki z hashem API. Próba zatrzymała się przed instalacją. Dostępny i zweryfikowany pozostaje ręczny cykl pakietów. |
| Zarządzana aktualizacja Arch z katalogiem wskazanym przez operatora | VERIFIED | Stary helper wykrył i zweryfikował oba podpisane pobrania. Po controlled handoff rzeczywisty pacman i uruchomiony 0.2.31 potwierdziły wynik `complete`. |
| Arch ręczny upgrade i rollback | VERIFIED | `pacman -U` z normalną polityką, 0.2.30-22 → 0.2.31-21 → 0.2.30-22. Zgodne binaria, restart i zachowane trzy pliki kontrolne profilu. Wykonano również test odrzucenia symlinków przez końcowy klient. |
| Android 0.2.30 → 0.2.31 | VERIFIED | Android PackageManager przyjął podpisane APK ARM64 jako nadpisanie tego samego `dev.flint`. Ten sam UID i data instalacji, rzeczywisty odczyt starego szyfrowania Keystore, dwa uruchomienia Kotlin, zachowane źródłowe pliki i zmiana preferencji po migracji. |
| Android błędna aktualizacja i downgrade | VERIFIED | Niekompletny APK odrzucony z zachowaniem klienta i danych Slinta. Zwykła próba obniżenia 20231 → 20230 została odrzucona po udanej aktualizacji. |
| Android oferta przez stary UI i przywrócenie już zainstalowanego APK po awarii startu | NOT RUN | Stary klient używa publicznego URL, a 0.2.31 pozostał lokalny. Archiwalny ARM64 Slint kończył start SIGABRT w x86_64 AVD. Instrumentacja z jego istniejącym signerem uruchomiła rzeczywisty stary `SessionStore` do przygotowania danych. Odzyskanie na urządzeniu po zakończonej aktualizacji wymaga podpisanego wydania o wyższym kodzie. |

Test Android APK działał offline i nie odświeżał tokenu prawdziwego konta. Dwie regresje jednostkowe odtworzyły niezgodny schemat zapisu i skasowanie przy przejściowym błędzie odczytu. Po zmianie wszystkie 32 testy Kotlin, 131 testów wspólnych i test instrumentacyjny preferencji przeszły. Sesja używa istniejącego aliasu Keystore, bez wyprowadzania klucza. Trzy podpisane APK są identyczne bajtowo między próbą i końcowym buildem.

Windows sprawdzono na prywatnym, nieprzełączanym pulpicie z przenośnym runtime i kontrolowanym profilem. Instalator został zbudowany i zweryfikowany podpisem. Ścieżka rejestrowanej instalacji i rzeczywista sesja na telefonie fizycznym pozostają poza tym przebiegiem. Linux działał w izolowanych kontenerach Arch i Xvfb.

Niezależny przegląd zaakceptował migrację i walidację APK. Przegląd Linuksa wykrył możliwość otwarcia blokady przez dowiązanie katalogu nadrzędnego. Po poprawce blokada jest otwierana względem sprawdzonego katalogu z regułą no-follow. Końcowy odczyt PR #249 potwierdził dotychczasowy zdalny commit i otwarty stan. Podpisane wydanie jest lokalne.

Dowody, podpisane pliki, SHA-256 i plan znajdują się w `I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts`. Inwentarz wydania to `release-inventory-0.2.31.json`, a opis wdrożenia i odzyskania to `PLAN-wdrozenia-i-rollbacku-0.2.31.md`.

## Końcowe bramy aktualizacji

Windows przebudowano z `0145597cc2f4bc76786f06a765cf86a9d8f3b163`. Arch i Android zachowują podpisane artefakty kodu `233fa0c9930288a08cf6ffdf1c4cd5de6360cd7d`. Nowy manifest natywny Ed25519 ma SHA-256 `75bee74c8fd611250782a6ef4914cb34592274ecef5520d29cea862169fc970b`. Podpis i pola pakietu Arch zweryfikowano w odizolowanym środowisku. Dokładne pliki, SHA-256 i źródła platform ujęto w inwentarzu końcowym.

- **Arch, stary klient.** Podpisany 0.2.30 przez własny timer pobrał 0.2.31 i pakiet cofnięcia. Przygotowanie z rzeczywistym katalogiem starego klienta odmówiło przed zmianą zainstalowanego pakietu. Bezpieczna aktualizacja wymaga jawnego wskazania przez operatora katalogu przypisanego do API albo sprawdzonego ręcznego `pacman -U`. Procedurę wykonano w kontrolowanym Arch dla instalacji i cofnięcia.
- **Arch, nowy klient.** Podpisany klient 0.2.31 sam uruchomił timer, odczytał prawidłowy manifest, a jego helper zwrócił `up-to-date` z API-scoped profilem. Wcześniejsza zarządzana transakcja z 0.2.30 do dokładnie tych samych linuksowych bajtów osiągnęła `complete`. Próba automatycznej instalacji następnej wersji nie została wykonana, ponieważ brak podpisanego następcy.
- **Android, inicjacja w GUI.** Archiwalny kod Slinta z `05eadb9b37b1aa0f900f2960be1b8e0ff60fef16` zbudowano jako oznaczony `testOnly` wariant x86_64. Poza architekturą zmieniono wyłącznie warunki testu: adresy loopback i lokalne zaufanie TLS do źródła aktualizacji. Stare GUI odczytało ofertę, pobrało dokładny podpisany Kotlin ARM64 i przekazało go do systemowego potwierdzenia. PackageManager zachował UID oraz datę pierwszej instalacji. Odczyt po starcie potwierdził starszy sejf i zapamiętane konto. Oryginalny wydany APK ARM64 Slinta nie utrzymał aktywnego okna na dwóch rendererach użytego emulatora.
- **Android, prawdziwa sesja lokalna.** W osobnej izolowanej instalacji dokładny APK Slinta ARM64 zapisał token zwrócony przez miejscowy backend OrbitChat. Po aktualizacji przez PackageManager rzeczywisty klient `OrbitApi` podpisanego Kotlin dwukrotnie odświeżył token, zapisał obrócone wartości w zgodnym formacie i odczytał konto oraz rozmowy z HTTP 200. Transport TLS miał zaufanie ograniczone do instrumentacji. Żadne testy nie użyły prywatnego telefonu ani konta produkcyjnego.
- **Windows, instalacja rejestrowana.** PASS w izolowanym Windows Server 2022 Desktop Experience, build 20348. Oryginalny podpisany Inno Setup 0.2.30 utworzył rzeczywisty wpis deinstalacji i oba skróty. Wymuszona awaria startu przywróciła 0.2.30, a kolejna transakcja uruchomiła 0.2.31. Profil i rejestr zgadzały się po obu przejściach. Odczyt potwierdził uruchomienie kandydata i zakończenie odłączonego helpera metadanych. Do próby Windows użyto podpisanych pakietów wystawionych w lokalnym katalogu etapowym. Próba automatycznego zamknięcia okna po udanej aktualizacji przekroczyła limit czasu. Stan instalacji potwierdził osobny odczyt wykonany w działającym gościu.
- **Windows, poprawka pomocnika.** RED wykazał `Metadata helper dependency missing` dla statycznego binarium. Green zachowuje wymagany helper i weryfikację wszystkich deklarowanych zależności, pomijając wyłącznie DLL nieobecne w inwentarzu. 104 testy aktualizatora i wydania przeszły. Na nowym podpisanym ZIP próba portable potwierdziła faktyczne uruchomienie pomocnika metadanych. Niezależny przegląd potwierdził zachowanie Authenticode, no-follow oraz kontroli rozmiarów i skrótów.

Próby wykonano lokalnie. Certyfikat wydawcy dodano wyłącznie w Windows gościa, a certyfikat serwera testowego zaufano tylko w izolowanych transportach. Powiązania SHA-256, ABI, logi i opis operacyjny zawiera katalog `I:/OrbitChat-worktrees/flint-0.2.31-final-gates`. PR #249 nadal wskazuje poprzedni commit, a publiczne kanały pozostały na 0.2.30 native i 0.2.29 Android.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Stary helper check/download; prepare-windows; apply-windows; odczyt nonce",
      "environment": "Windows x86_64, prywatny pulpit, podpisane ZIP 0.2.30 i 0.2.31",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/windows-final-upgrade.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "apply-windows z wymuszoną awarią katalogu przy pierwszym starcie",
      "environment": "Prywatny profil i rzeczywista transakcja na podpisanych runtime",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/windows-final-rollback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-update -p orbitchat-release",
      "environment": "Windows x86_64, przebieg przed linuksową poprawką ścieżki",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/windows-updater-regression.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Stary helper prepare-arch z katalogiem generowanym przez stare GUI",
      "environment": "Arch Linux, publiczny pakiet 0.2.30-22, izolowany HTTPS",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/linux-upgrade/output/upgrade-r2.log",
      "reason": "Niezgodna ścieżka profilu w starym kliencie blokuje przygotowanie transakcji."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Stary helper check/download i controlled handoff z katalogiem przypisanym do API",
      "environment": "Arch Linux x86_64, rzeczywisty pacman, odłączony kontener, Qt/Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/linux-upgrade/output/final-managed-r1.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "pacman -U 0.2.31-21 następnie pacman -U 0.2.30-22, test no-follow",
      "environment": "Arch Linux x86_64, podpisane hashe pakietów i rzeczywisty restart",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/linux-upgrade/output/final-package-cycle-r1.log"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "adb install -r APK, instrumentacja rzeczywistego SessionStore i preferencji przed i po",
      "environment": "Android API 36 AVD offline, podpisana migracja ARM64 kod 20230 → 20231",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/android-real-upgrade.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Gradle :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest",
      "environment": "JDK 17 i Android SDK 35, 32 testy Kotlin",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/android-kotlin-unit-and-debug.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Gradle :app:testReleaseUnitTest",
      "environment": "JDK 17 i Android SDK 35, 131 testów wspólnych",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/evidence/android-legacy-shared-tests.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.LegacyPreferencesTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Własny AVD API 36, test atomowej migracji i idempotencji",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/android-preferences-instrumentation.log"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "Stary ekran aktualizacji Android odbiera ofertę publicznego 0.2.31 i uruchamia instalację",
      "environment": "Android Slint 0.2.30, publiczny stały adres manifestu",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-preparation-artifacts/android-probe/baseline-runtime-error.log",
      "reason": "Publikacja pozostaje poza zakresem. Natywne UI starego ARM64 APK przerwało start pod translacją."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Uruchomienie dokładnych podpisanych aplikacji 0.2.30 i 0.2.31, timer GUI i weryfikacja helpera",
      "environment": "Arch x86_64, Xvfb, izolowany HTTPS",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/linux/auto-scan-r1.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Stary helper prepare-arch z katalogiem przekazanym przez aplikację",
      "environment": "Arch, dokładny stary klient i zweryfikowane pobrania",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/linux/auto-scan-r1.log",
      "reason": "Ścieżka używana przez 0.2.30 nie odpowiada zakresowi API wymaganemu przez helper."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Weryfikacja Ed25519 i pacman -U dla 0.2.31-21 oraz rollback 0.2.30-22",
      "environment": "Arch x86_64, odłączony kontener, lokalne kopie podpisanych plików",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/linux/manual-runbook-check-r2.log"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "GUI Updates → standardowy instalator Androida → porównanie UID, SHA-256 i danych sejfu",
      "environment": "Archiwalny testowy Slint x86_64 i dokładny podpisany Kotlin ARM64, lokalny feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/evidence/android-legacy-gui-upgrade-verification.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "Oryginalny sejf Slint → PackageManager → rzeczywisty OrbitApi, dwa odświeżenia i odczyt danych",
      "environment": "Podpisane APK ARM64 i osobny backend OrbitChat z PostgreSQL i Redis",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/evidence/android-real-session-verification.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Intencjonalny RED metadata_worker_stages_statically_linked_helper",
      "environment": "Windows x64, aktualizator bez opcjonalnych CRT",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/evidence/windows-standalone-metadata-worker-red.json",
      "reason": "Pomocnik bez deklarowanych CRT był odrzucany przed uruchomieniem."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update-core -p orbitchat-update -p orbitchat-release",
      "environment": "Windows x64, 104 zaliczone testy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/evidence/windows-standalone-metadata-worker-green.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Podpisany Inno Setup 0.2.30 → podpisana aktualizacja, wymuszona awaria, odczyt rejestru i profilu",
      "environment": "Windows Server 2022 Desktop Experience, offline, QEMU",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/windows/guest-vhd-r1-serial.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Prywatny pulpit portable, prawdziwe uruchomienie poprawionego odłączonego pomocnika",
      "environment": "Windows 11 x64, finalny podpisany ZIP",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/evidence/windows-final-metadata-portable.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Dodatkowa próba zamknięcia okna po zakończonej aktualizacji",
      "environment": "Windows Server 2022 Desktop Experience, osobno od pokwitowań instalacji",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-worktrees/flint-0.2.31-final-gates/windows/guest-vhd-r1-serial.log",
      "reason": "Skrypt sprzątania przekroczył limit czasu zamykania okna. Odczyt instalacji wykonano osobno."
    }
  ],
  "limitations": [
    "Windows używał podpisanego przenośnego runtime i prywatnego pulpitu. Instalator pozostaje sprawdzony pod względem podpisu.",
    "Arch potwierdził zarządzaną instalację ze ścieżką operatora i ręczne przywrócenie. Stare GUI nadal wymaga ręcznego kroku.",
    "Sesja Android była syntetyczna i offline. Wydanie naprawcze o wyższym kodzie wymaga własnej próby po decyzji operatora.",
    "Test GUI Androida używa testowego wariantu x86_64 Slinta i dokładnego APK Kotlin. Test sesji na oryginalnym Slincie ARM64 rozpoczyna PackageManager.",
    "Nowy klient Arch sprawdził kanał automatycznie. Pełny auto-upgrade do przyszłej podpisanej wersji nie był w zakresie udowodnionej próby."
  ]
}
```
