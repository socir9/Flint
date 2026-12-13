## Flint Android 0.2.37 (20237) — odbiór wiadomości po zminimalizowaniu

Punkt wyjścia 7a6ba892. Testowy Android 16 API 36 x86_64, sieć lokalna, debug bez produkcyjnego konta. Po przejściu do drugiej aplikacji system oznaczał proces jako CACHED_ACTIVITY i isFrozen=true. Wiadomość tuż po zminimalizowaniu pojawiała się, dwie następne (po zmianie aplikacji i po wygaszeniu ekranu) nie uzyskały potwierdzenia ani powiadomienia.

Po zalogowaniu i uzyskaniu zgody na alerty widoczna aplikacja rozpoczyna usługę remoteMessaging. Obsługuje ona czas życia odbioru wiadomości przez istniejącą sesję. Ustawienia zawierają przełącznik Background messages i przejście do ustawień kanału. Usługa kończy się po wylogowaniu, wyłączeniu, zamknięciu zadania lub zniszczeniu modelu. Nie wymusza wyjątków baterii. Kanał nowych instalacji ma ważność HIGH. Zachowano dotychczasowe wybory Androida przy aktualizacji.

## Wyniki

Na emulatorze Androida 16 test zakończył się wynikiem 1/3 przed zmianą i 3/3 po zmianie. Sprawdzono potwierdzenia odbioru i wpisy w panelu powiadomień po zminimalizowaniu, przejściu do innej aplikacji i wyłączeniu ekranu. Po odmowie zgody usługa się nie uruchomiła. Dotychczasowy kanał zachował ważność 3, nowy miał ważność 4.

## Ryzyko i wycofanie

Domyślne działanie w tle oznacza stałe powiadomienie i możliwy wzrost zużycia baterii. Użytkownik może wyłączyć je w ustawieniach Flinta. Dotyczy tylko Androida. Nie wdrażamy dostawcy push ani zmian API. Powrót na już zaktualizowanym telefonie wymaga podpisanego wydania z wyższym kodem.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "environment": "Windows, Gradle 8.11.1, Android Kotlin 0.2.37",
      "command": "gradle --offline --max-workers=3 :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "version37.log and local JUnit XML, 42 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "gradle --offline --max-workers=3 -PflintLocalStack=true -PflintLocalApi=http://127.0.0.1:39137/api/v1/ :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest",
      "environment": "Android 16 headless emulator, isolated debug build on Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "final-debug.log, JVM 42/42"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "adb -s emulator-5590 shell am instrument -w -e class dev.flint.MessageLifecycleTest,dev.flint.MessageNotifierTest,dev.flint.IncomingCallLifecycleTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android 16 headless emulator, isolated debug build on Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "final-device.txt, 3/3"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python verify.py",
      "environment": "Android 16 headless emulator, isolated debug build on Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "final-cached.txt, 3/3 message acknowledgements and notification tags"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python denied.py",
      "environment": "Android 16 headless emulator, isolated debug build on Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "denied.txt, permission denied, no service or alert"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Android emulator validation on Linux",
      "environment": "Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Android change tested on Windows host."
    }
  ],
  "limitations": [
    "No physical phone, long Doze, killed-process delivery or vendor power manager verification. No cloud push.",
    "Initial red: channel importance 3, 1/3 background alerts. One setup failure when the loopback port was reserved by adb reverse. Released the test port and repeated successfully.",
    "Emulator tests ran before the version bump. verify.py and denied.py are local lab scripts outside the repository."
  ]
}
```
