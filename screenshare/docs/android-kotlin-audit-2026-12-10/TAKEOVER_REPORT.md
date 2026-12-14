# Flint Android — przejęcie i końcowa walidacja

Istniejący worktree `I:/orbi chat`, gałąź `work/android-kotlin-audit-20261209`. Stan przejęcia `7bac8b1cbb7d11799d77744dd356258de30c0cb1`, kod builda `9df3f93de0771af0ce87c26986d7b2aa5f1bd328`. Przejęcie nie wymagało drugiego worktree. Niezarejestrowany `screenshare/android/preview/target/` istniał przed przejęciem i został zachowany.

## Diagnoza i poprawki

| Ustalenie | Wynik |
| --- | --- |
| Przełączenie kamery | **VERIFIED**. Na SM-S938B stary APK po przełączeniu pozostawał na przedniej kamerze `1 → 1`. Zmiana domyślnych opcji LiveKit i ponowne włączenie kamery wznawiały istniejący track. `8e76344` zmienia pozycję na aktywnym tracku, z kontrolą generacji, transportu i widoczności. Regresja przeszła po nieudanej próbie RED. Fizyczny HAL `1 FRONT → 0 BACK → 1 FRONT`. |
| Odbiór wideo po zmianie kamery | Odbiorca `emulator-5554` wyświetlił zmiany treści w obszarze wideo, zgodne z sekwencją HAL. Średnia jasność kontrolowanej próbki obszaru wyniosła 20,3 bez kamery, następnie 95,32, 3,25 i 95,51. Po przełączeniu na tył kadr był ciemny. Próba niezależnego odbiornika zliczyła 29 klatek przed zmianą, lecz druga faza zakończyła się timeoutem oczekiwania na sygnał koordynatora. Dowód po zmianie pochodzi z emulatora. |
| Aktywna rozmowa w tle | **VERIFIED** na SM-S938B dla rozmowy głosowej. Podczas Home przez 14 s telefon utrzymał usługę pierwszoplanową typu microphone, peer pozostał `Connected`, a po powrocie ta sama rozmowa i stan mikrofonu były zachowane. Test nie obejmował dalszego nadawania kamery w tle. |
| F12, klatki z kończącej się rozmowy | **IMPLEMENTED** w `2679bd8` i `9df3f93`. Publikacja i odłączenie silnika używają tego samego krótkiego locka. Callbacki trzymają silnik źródłowy, więc opóźniona klatka starej rozmowy nie trafia do nowego silnika. Niezależny przegląd sprawdził oba przeploty. Osobny deterministyczny wyścig na sprzęcie pozostaje NOT RUN. |
| C8, odsłuch | **NOT VERIFIED**. Kontrolowany peer wysłał trzy półsekundowe impulsy 1 kHz w rzeczywistej rozmowie. Publikacja zakończyła się kodem 0. Odpowiedź słuchacza nie została odnotowana. |
| FFT kontrolowanego tonu | **VERIFIED** dla klienta Compose na emulatorze udostępniającego ekran i dźwięk. Zewnętrzny peer LiveKit zdekodował `SCREENSHARE_AUDIO` bez tokenu gRPC emulatora. Po 96 000 próbek na fazę, cisza RMS 0, ton RMS 5 659,83 z szczytem 1001,95 Hz i 99,97% energii w paśmie tonu. Osobny syntetyczny test transportu przeszedł. Próba źródła fizycznego zakończyła się anulowaniem zgody Android MediaProjection, więc świeży FFT z Samsunga pozostaje **NOT VERIFIED**. Historyczne dowody potwierdzają publikację jego ścieżki audio. |
| K15, starszy wiersz po zdarzeniu realtime | Poprzedni E2E `3dd3f8f` potwierdza uzgodnienie pojedynczego starszego wiersza według ID. Potencjalna utrata różnych ID w serii zdarzeń przy `conflate()` pozostaje hipotezą z review, bez reprodukcji w tej sesji. |
| F10, F13, F17–F20 | F10 ma cache dekodera, pozostaje koszt pierwszej enumeracji kodera. F13 i F18 pozostają udokumentowanymi ograniczeniami. F17 to odroczony wybór urządzenia wejściowego. F19 i F20 mają już poprawki i regresje Savanta. Szczegóły znajdują się w [historycznej macierzy](FINDINGS_MATRIX.md). |

Przegląd miał dwa cele. Sprawdził kontrakt z LiveKit i kryteria sprzętowe, a następnie kod zmiany, kolejność wyłączenia silnika, izolację diagnostyki i pliki wspólne z desktopem. Znalazł brak przełączenia capturera i drugi wyścig F12 przy wejściu klatki do zastąpionego silnika. Obie uwagi uwzględniono. [LiveKit 2.29.0 — publikacja kamery](https://github.com/livekit/client-sdk-android/blob/v2.29.0/livekit-android-sdk/src/main/java/io/livekit/android/room/participant/LocalParticipant.kt#L338-L425) · [Przełączanie aktywnego tracku](https://github.com/livekit/client-sdk-android/blob/v2.29.0/livekit-android-sdk/src/main/java/io/livekit/android/room/track/LocalVideoTrack.kt#L166-L242)

Wcześniejsze dowody Savanta obejmują dostarczanie zaproszeń WebSocket, H.264 i VP8 w obu kierunkach, publikację obu mikrofonów oraz ekranu z dźwiękiem, reconnect i obrót. CSV stabilności ma próbki z 15 minut, ale kolumna PSS jest uszkodzona. Temperaturę i jank można z niego odczytać. Prób z tego przebiegu nie powtórzono w całości. Poprzednie APK i dowody zachowano pod odrębnymi nazwami.

## Testy i wydanie

- Shared **130/130**, Kotlin **28/28**, instrumentacja **32/32** na kontrolowanym `emulator-5556`. Build standardowego Kotlin/Compose oraz release przeszedł na przypiętym commicie.
- Podpisane APK dla arm64-v8a, armeabi-v7a i x86_64 mają zweryfikowany podpis oraz zgodny pakiet `dev.flint.kotlin`. Użyto istniejącego lokalnego certyfikatu debug. To artefakty do walidacji, podpis dystrybucyjny pozostaje poza zakresem. Sumy i certyfikat w `E:/Temp/opencode/android-takeover-20261210/release-9df3f93de077/artifact.json`.
- Sprawdzono manifesty i DEX wszystkich trzech wariantów. Cleartext jest wyłączony, originy release są poprawne. Znacznik debugowego tonu, log diagnostyczny `FlintEvents` i sprawdzane lokalne endpointy są nieobecne w DEX release. Pakiet x86_64 o SHA-256 `a8c3fe995dce0b4a94689e2e19db07d342a9238ed47f19bc70892128cc06eda2` wystartował offline. Weryfikacja uruchomienia dotyczy x86_64. Scenariusze fizyczne wykonano na wersji debug LAN z poprawką `8e76344`.
- Surowe logi, potwierdzenia procesów i skrypty są w `E:/Temp/opencode/android-takeover-20261210`. Zachowano nieudane starty narzędzi, próbę RED i próby z niezgodną konfiguracją sygnalizacji.

## Integracja i odtworzenie środowiska

Desktop `work/desktop-audit-20261210`, kod release `c8e4a0de7728e959cd34a35ff2348d86bbe24b95`. Wspólna baza `140eb934a05a80898311593ffa0c921e14f23261`. Od niej Android zmienił 39 ścieżek, desktop 20, przecięcie plików wynosi 0. Pozostają zależności wykonawcze przez wspólne kontrakty serwera, w tym zdarzenia wiadomości i sygnalizację. Przy integracji odczytać aktualne HEAD, porównać diff od wspólnej bazy i zweryfikować zestaw shared/Kotlin/instrumentację oraz rozmowę Android–desktop na lokalnym backendzie. Włączyć osobno commity desktopu i Androida do wybranego przez właściciela procesu integracji.

Przywrócono wiązania lokalnego LiveKit do loopback, mapowania ADB reverse obu urządzeń, wyjściowy APK emulatora 5554 i dwa tymczasowo zmienione ustawienia jego klienta. Wyłączono drugi AVD uruchomiony na potrzeby zadania. API lokalne zwróciło readiness 200. Oryginalne konfiguracje sieciowe mają te same hashe. Stash `ac98415d31f7ea4e16e901b46343188b4877bbae` i bundle o SHA-256 `56ece303f51529cfa2abae8d951fe7c7d542b1951fc775345c5260da6f384162` zachowano.


## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\",\"--tests\",\"dev.flint.MediaIsolationTest.switchingUsesThePublishedCameraAndRejectsAnOldGeneration\"]",
      "environment": "Gradle shared, bazowy kod Savanta",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/switch-red.json",
      "reason": "Oczekiwane RED. Stary bridge nie obsługiwał przełączenia aktywnego tracku."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\",\"--tests\",\"dev.flint.MediaIsolationTest.switchingUsesThePublishedCameraAndRejectsAnOldGeneration\"]",
      "environment": "Gradle shared, celowana regresja 8e76344",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/switch-green.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/platform\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testReleaseUnitTest\"]",
      "environment": "JDK 17, Gradle offline, 130 testów na 9df3f93",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/exact-shared.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cmd.exe\",\"/d\",\"/c\",\"I:\\\\OrbitChat-cache\\\\tools\\\\gradle-8.11.1\\\\bin\\\\gradle.bat\",\"-p\",\"screenshare/android/kotlin\",\"--offline\",\"--no-daemon\",\"--console=plain\",\"--max-workers=3\",\":app:testDebugUnitTest\",\":app:assembleDebug\",\":app:assembleDebugAndroidTest\",\":app:assembleRelease\"]",
      "environment": "Gradle Kotlin/Compose, 28 testów i build release na 9df3f93",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/exact-kotlin-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\sign-release.ps1\"]",
      "environment": "apksigner, trzy ABI, manifest i DEX",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/release-sign-and-verify.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\emulator-final.ps1\"]",
      "environment": "Android API 36, emulator-5556 offline",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/exact-instrumentation-and-release-smoke.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"-B\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\camera_trial.py\"]",
      "environment": "SM-S938B i emulator-5554, lokalny LiveKit, debug 8e76344",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/phone-camera-switch-live.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\run-receiver.ps1\",\"fft\",\"-EmulatorSender\"]",
      "environment": "Android emulator-5554 i odbiornik LiveKit",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/fft-virtual-source.json",
      "reason": "Aktywna była ścieżka wideo; ustawienie przechwytywania dźwięku było wyłączone."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\run-receiver.ps1\",\"fft\",\"-EmulatorSender\"]",
      "environment": "Android emulator-5554 i odbiornik PCM LiveKit bez gRPC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/fft-virtual-source-retry.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Program Files\\\\PowerShell\\\\7\\\\pwsh.exe\",\"-NoProfile\",\"-File\",\"E:\\\\Temp\\\\opencode\\\\android-takeover-20261210\\\\restore-test-environment.ps1\"]",
      "environment": "Lokalny Docker Compose, ADB i kontrola readiness",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/evidence/test-network-restore.json"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "ADB Home podczas aktywnej rozmowy, 14 s tła, readback FGS i obu UI, powrót",
      "environment": "Fizyczny SM-S938B, lokalny LiveKit, drugi klient Android",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/opencode/android-takeover-20261210/phone-background.txt"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Wykonanie builda Android na hoście Linux",
      "environment": "Walidacja Androida na hoście Windows",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux desktop ma osobne artefakty i raport. Android zweryfikowano z ADB i AVD na Windows."
    }
  ],
  "limitations": [
    "Scenariusze fizyczne wykonano na wersji debug LAN z poprawką kamery. Finalne APK weryfikowano oddzielnie.",
    "Odbiorczy FFT sprawdza PCM po dekodowaniu. Słyszalność wymaga potwierdzenia słuchacza.",
    "Wydanie lokalnie podpisane certyfikatem debug. Brak operacji dystrybucyjnych."
  ]
}
```
