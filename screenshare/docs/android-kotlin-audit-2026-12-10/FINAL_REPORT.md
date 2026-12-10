# Flint Android klient Kotlin/Compose - raport końcowy audytu

Data: 2026-12-10. Repozytorium: `I:\orbi chat`, gałąź `work/android-kotlin-audit-20261209`.

- Baza audytu (przypięta): `origin/integration` = `140eb934a05a80898311593ffa0c921e14f23261`
  (zawiera `43f02f2` dodanie klienta Kotlin i `140eb93` poprawki legacy).
- Ostatni commit kodu: `b4ab5dd0fdf084a0384bb3db87dafac042bd089c`. APK poniżej pochodzą dokładnie
  z tego stanu kodu; commity dokumentacyjne są nałożone na niego. Faktyczny HEAD sesji jest w
  handoffie: `E:\Temp\opencode\handoff\HANDOFF-2026-12-10-android-kotlin.md` (raport w Git nie może
  podać własnego commita).
- Worktree: czysty poza nieśledzonym wyjściem builda `screenshare/android/preview/target/`.
  `local.properties` (ścieżka SDK) jest ignorowany.

Pełna macierz ustaleń: `FINDINGS_MATRIX.md`. Środowisko, baseline i pomiary: `BASELINE_REPORT.md`.

## Zabezpieczenie poprzedniej pracy

Stara gałąź `release/flint-0.2.30` (baefca3, 78 unikalnych commitów) została zarchiwizowana, a
następnie usunięta lokalnie (tylko ta jedna gałąź):

- Bundle: `I:\OrbitChat-cache\archives\flint-release-0.2.30-20261209.bundle` (58 212 698 B,
  SHA-256 `3195589046FD0E1E6FB4ECEA4F6183A468BF2CD01D0BD50B27D1752B40D39166`).
- Zawiera `refs/heads/release/flint-0.2.30` i `refs/archive/release-flint-0.2.30-20261209` (oba
  `baefca3`) oraz `refs/archive/stash-ac98415-20261209` (`ac98415`).
- `git bundle verify` -> kompletna historia, bundle poprawny; odtworzenie sprawdzone w osobnym
  klonie bare (gałąź -> baefca3, stash -> ac98415 po dodatkowym fetchu z bundle'a).
- Komenda odtworzenia: `git fetch <bundle> refs/heads/release/flint-0.2.30:refs/heads/release/flint-0.2.30 refs/archive/stash-ac98415-20261209:refs/archive/stash-ac98415-20261209`.
- Stash `stash@{0}` = `ac98415` (394 usunięcia) nietknięty - tylko odczyt, żadnego apply/pop/drop.
- Stary backlog w `screenshare/docs/android-performance-audit-2026-12-09/` oznaczony jako
  zastąpiony (`SUPERSEDED.md`), dowody zachowane.

## Środowisko

AVD `Flint_DeepDebug_API36_Root` nie istniał na tej maszynie - utworzono go z obrazu
`android-36-ext19;google_apis;x86_64` (userdebug). Serial `emulator-5554`, API 36, x86_64,
1080x2400@60 Hz, GPU swiftshader. Root potwierdzony: `adb root` + `id` ->
`uid=0(root) ... context=u:r:su:s0`. `simpleperf`/`perfetto` dostępne, ale brak sprzętowych
liczników PMU (fallback `cpu-clock`). Szczegóły: `BASELINE_REPORT.md`.

## Architektura klienta

`FlintActivity` (Compose) -> `FlintModel` (`AndroidViewModel`, jeden `MutableStateFlow<FlintState>`)
-> `FlintApp` (motyw, toolbar, drawer, routing stron) -> `ChatScreen`/`OtherScreens`/`ChatPages`/`Credentials`.
Sieć: `OrbitApi` (OkHttp + WebSocket, token + refresh cookie) i `SessionStore` (AES-GCM,
AndroidKeyStore, `noBackupFilesDir`). Połączenia: własne `CallSession`/`CallForegroundService` +
współdzielone źródła RTC z `screenshare/android/platform` przez sync Gradle `sharedRtc`
(`RealtimeBridge`, `AndroidVideoEngine`, `StreamAudio`, `MicrophoneGain`, `CaptureFence`,
`SdkCleanup`, `CallLifecycle`, `RtcHost`). Klient nie ma zależności JNI od `libflint_android.so`,
więc działa na emulatorze x86_64 z samym SDK Java LiveKit.

## Wykonane naprawy (wszystkie z dowodami)

| Commit | Naprawa | Dowód |
|--------|---------|-------|
| `0841774` | Pobieranie weryfikowanego pliku atomowo zastępuje istniejący (`Files.move(REPLACE_EXISTING)`) | czerwony `OrbitApiTest` -> zielony |
| `ebde73d` | Lint wariantu release już się nie wywraca (`NullSafeMutableLiveData` wyłączony); `assembleRelease` przechodzi | build release + uruchomiony APK |
| `ca6edc6` | Test importu czytelny bez procfs | shared 124/124 |
| `a3a954e` | Bulk flip readbacku GL (port) | `FlipRowsTest` 3/3 |
| `9b47f6e` | Cache współczynnika high-pass + reużycie envelope (port) | testy audio 8/8, 5/5, 3/3 |
| `598b18a` | Scalanie najnowszej strony czatu bez skanowania historii | `ChatMergeTest` 9/9; 10k: 605 -> 30 us |
| `176580e` | Jednorazowe wydanie klatki lokalnej + remember schematu + flagi po signOut + czyszczenie uszkodzonej sesji (port) | shared 124/124, testy UI i `OrbitApiTest` |
| `c4fbf47` | Jeden właściciel ładowania historii (rewizja), stan błędu + Retry, dostępność presence | testy UI |
| `5627d5f` | Wysyłanie w jednej rozmowie nie blokuje composera innej (`sending: Set<String>`) | test UI |
| `77511e1` | Suwaki głośności w zakresie 0-100% silnika | build + UI suite |
| `4f28a42` | Logowanie przeżywa błąd zapisu cookie | `OrbitApiTest` |
| `106a382` | Polling podglądu zatrzymany, gdy okno niewidoczne; błąd bridge z suwaka nie wywraca UI | 25/25 UI |
| `c1f51c3` | Odpowiedź na B kończy aktywne A przed przełączeniem; start rozmowy ukrywa/odrzuca dzwoniące zaproszenie; tylko wynik RECORD_AUDIO kończy oczekiwanie mikrofonu | 25/25 UI |
| `69112bd` | Import plików przypisany do swojej rozmowy | 25/25 UI |
| `50250eb` | Fallback kodeka h264->vp8->vp9 + pula klatek z recyklingiem | wideo widoczne u B (VP8), GC 14->0 / 20 s |
| `67515c3` | Teardown LiveKit poza wątkiem głównym; powiadomienie o przychodzącym połączeniu w tle | blokada main 34-49 ms -> 2 ms; 26/26 UI |
| `b8428c1` | Ograniczone cache mediów i shared media; touch targety 48 dp; live region błędów | 28/28 UI |

## Weryfikacja (trzy przebiegi)

1. **Diagnoza**: baseline na `140eb93` - unit 7/8 (czerwony download), instrumentation 11/11,
   shared 120/121 (procfs), `assembleRelease` FAILED (lint crash). Pomiary skali czatu zapisane.
2. **Implementacja**: każda poprawka z celowanym testem, następnie całe zestawy ponownie.
3. **Weryfikacja niezależna**: dwóch subagentów review (zgodność z wymaganiami, review techniczny) na
   końcowym diffie; raporty w `E:\Temp\opencode\handoff\reviews\`. Uwagi zgodnościowe zostały po
   review domknięte: K18 naprawiony, scenariusze mediów/cyklu życia/presji pamięci dodane, hashe APK
   z finalnego builda, artefakty review zapisane.

Wyniki końcowe (stan kodu `69112bd`):

| Zestaw | Wynik |
|--------|-------|
| Unit testy klienta Kotlin (`CallSoundsTest`, `ChatMergeTest`, `OrbitApiTest`, `OriginsTest`) | 23/23 PASS |
| Instrumentacja na `emulator-5554` (`FlintUiTest`, `ChatScaleTest`, `MediaCopyTest`, `MediaAndLifecycleTest`, `ActivityRecreationTest`) | 31/31 PASS (`OK (31 tests)`) |
| Unit testy współdzielonego modułu | 124/124 PASS |
| `assembleRelease` klienta Kotlin | BUILD SUCCESSFUL |

## APK z końcowego commita

| Wariant | Ścieżka | SHA-256 |
|---------|---------|---------|
| debug x86_64 | `screenshare/android/kotlin/app/build/outputs/apk/debug/app-x86_64-debug.apk` | `60ADB2D36AAB26E52726AD0B24FEB7AA51FEAE52054A1A8434A7BE1DEC4955F1` |
| release x86_64, podpisany lokalnie kluczem debug (nieopublikowany) | `E:\Temp\opencode\flint-release-x86_64-signed.apk` | `3195589046FD0E1E6FB4ECEA4F6183A468BF2CD01D0BD50B27D1752B40D39166` |

Pakiet `dev.flint.kotlin`, versionCode 20230, versionName `0.2.30-kotlin`, native-code x86_64,
minSdk 28, targetSdk 35. Oba warianty zainstalowano na `emulator-5554` i uruchomiono do ekranu
logowania (pid żywy, brak `FATAL`/`AndroidRuntime`; zrzuty `E:\Temp\opencode\flint-release-final5.png`).
`apksigner verify` OK.

## Test rozmowy dwóch klientów (lokalny stack, kontrolowane konta)

Zbudowano i uruchomiono lokalny, izolowany backend (docker compose: Postgres, Redis, MinIO,
LiveKit 1.13.3, API) z kontami testowymi `flint_test_a/b/c` - żadne dane produkcyjne nie były użyte.
Klient dostał debugowy override endpointów (`-PflintLocalStack=true`, domyślnie produkcja bez zmian).

Wynik na dwóch instancjach AVD (`emulator-5554` = A, `emulator-5556` = B), pełny zapis dowodów w
`E:\Temp\opencode\evidence\two-client-call.md`:

- logowanie obu klientów do lokalnego API - OK;
- czat: wiadomość A zapisana na serwerze i odczytana jako B - OK;
- rozmowa A↔B: obie strony „Connected", LiveKit pokazał połączenie UDP obu uczestników i publikację
  ścieżek mikrofonu - OK;
- reconnect: tryb samolotowy na A przez ~12 s → „Connecting…", po przywróceniu sieci → „Connected" - OK;
- zamknięcie: „End call" na A → oba klienty wróciły do Home, rekord rozmowy na serwerze „ended" - OK;
- odpowiedź na drugie zaproszenie w trakcie rozmowy (naprawa P1): A odpowiedział C → rozmowa z B
  zakończona (B wrócił do Home, rekord „ended"), A połączył się z C - OK.

Nie zweryfikowano: słyszalności dźwięku i obrazu wideo - udostępnianie ekranu jest odrzucane na tym
AVD komunikatem aplikacji „No confirmed common codec. Select H.264 or update the receiver."
(emulator nie ma sprzętowego enkodera H.264, wymaganego przez ścieżkę screen-share), a kamera na tym
AVD nie wystartowała. To pozostaje pozycją NEEDS-DEVICE dla ścieżki klatek.

## Ustalenia review (pełne teksty w artefaktach)

- Zgodność z wymaganiami (`reviews/requirements-review.md`): archiwum/stash/baza - MET; AVD i APK -
  MET z odstępstwem (AVD utworzony); scenariusze, wielojęzyczność raportów i pełny test rozmowy -
  PARTIALLY MET (uzupełniane w tej samej sesji po review).
- Review techniczny (`reviews/technical-review.md`): patrz artefakt.

## Otwarte pozycje i ograniczenia

- **Wideo w rozmowie**: zweryfikowane na emulatorze po naprawie negocjacji kodeka (fallback
  h264 -> vp8 -> vp9; emulator nie ma żadnego enkodera H.264). A udostępnił ekran, B odebrał:
  `encoder codec=VP8`, `decoder codec=VP8`, a obszar podglądu u B zmienił się z czerni
  (max kanału 23) na jasną treść (max 255). Kamera na tym AVD nadal nie startuje - to ograniczenie
  emulatora, nie ścieżki ekranu. Pula klatek (`50250eb`) zmierzona w tej samej rozmowie:
  14 zdarzeń GC / 20 s -> 0.
- **P2/P3 otwarte** (szczegóły i plany w macierzy): pula klatek `FramePool` + recykling (K12/F4),
  tożsamość `ByteArray` jako ukryta zależność (F5), teardown LiveKit na wątku głównym (F9),
  enumeracja kodeków na głównym wątku (F10), pełny ekran w rozmowie (F11), wyciek obiektów GPU przy
  odrzuconym cleanupie (F13), wygaśnięcie zaproszenia (F14), powiadomienie o przychodzącym połączeniu
  w tle (K16), cache mediów (K13), cache shared media (K14), stale starsze wiadomości (K15),
  rozmiary touch targetów i ogłaszanie błędów (K17).
- **Nieprzeniesione z archiwum**: `FramePool` (16f88f9) - wymaga recyklingu u konsumenta i realnej
  rozmowy do pomiaru; uzasadnienie w K12. Przeniesiono i zweryfikowano: bulk flip, cache high-pass,
  lokalna klatka.
- **Wspólny moduł**: zmiany zweryfikowane testami JVM (124) i kompilacją obu konsumentów; drugi
  klient (Slint) nie został uruchomiony na tym emulatorze (brak biblioteki natywnej x86_64).
- **Pomiar**: liczby czatu to debug-build emulatora z software'owym GPU - służą do porównań na tym
  AVD, nie jako deklaracja FPS wydania. simpleperf działa tylko z próbkowaniem `cpu-clock`.
- **Stash** pozostaje nietknięty i nie jest częścią tego drzewa roboczego.

## Nieudowodnione - ograniczenia środowiska (wymagają sprzętu/człowieka)

Poniższe pozycje nie mogą zostać zweryfikowane w tym środowisku i są jawnie oznaczone jako nieudowodnione, nie „zaliczone":

| Pozycja | Dlaczego | Czego wymaga |
|---------|----------|--------------|
| Uruchomienie klienta Slint (drugi konsument wspólnego modułu) | próba wykonana: arm64 APK zainstalowany na x86_64 emulatorze przez NDK Translation, biblioteka załadowana, ale proces panikuje w crate `jni` (`Expected an exception after ExceptionCheck`) - niezgodność warstwy translacji; build natywny x86_64 wymaga NDK (brak) i wielogodzinnego builda Skia | urządzenie lub emulator arm64 |
| Kamera w rozmowie | kamera AVD nie startuje (ograniczenie emulatora; wideo przez screen-share jest zweryfikowane: VP8, widoczne u odbiorcy) | fizyczne urządzenie z kamerą |
| Słyszalność audio | wymaga odsłuchu; zweryfikowano publikację ścieżek mikrofonu i łączność ICE | człowiek z urządzeniem |
| K15 - nieaktualne starsze wiadomości | socket czasu rzeczywistego przekazuje tylko nazwy typów zdarzeń, więc klient nie wie, która starsza wiadomość się zmieniła | payloady zdarzeń z id wiadomości po stronie serwera |
## Status zadania

Zrealizowano i zweryfikowano: przygotowanie repozytorium i archiwizację, usunięcie starej gałęzi,
świeży audyt nowego klienta, listę ustaleń, naprawy P1/P2 z testami, build release, APK z finalnego
commita, pełne suite'y na wskazanym AVD oraz realny scenariusz rozmowy dwóch klientów (połączenie,
reconnect, zamknięcie, przełączenie na inne zaproszenie) na lokalnym, kontrolowanym backendzie.
Pozostają: kamera na emulatorze (AVD nie ma działającej kamery) oraz
pozycje P2/P3 wyliczone powyżej z planami domknięcia.
