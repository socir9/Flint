# Flint 0.2.38

Lokalne wydanie z integration 6cc130487b14fc8882d5298697fb771481fdc9bd. Android 20238 dodaje odbieranie tekstu i plików przez systemowe udostępnianie do szkicu rozmowy. Wysyłka wymaga potwierdzenia w edytorze. Desktop obejmuje zmiany 0f2df783 dotyczące wyświetlania multimediów, odtwarzania i zaznaczania tekstu. Bez zmian backendu.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradle -p screenshare/android/kotlin --offline --max-workers=3 :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin",
      "environment": "Gradle 8.11.1, JDK 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-test.log and JUnit XML, 42 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "GitHub check 151058580332",
      "reason": "Account billing restriction prevented runner startup."
    }
  ],
  "limitations": [
    "Wyniki podpisania, pakowania i odczytu HTTPS powstają oddzielnie po przypięciu SHA wydania.",
    "Bez instalacji na urządzeniu użytkownika. Próby emulatora kodu udostępniania opisuje flint-android-incoming-share.md."
  ]
}
```
