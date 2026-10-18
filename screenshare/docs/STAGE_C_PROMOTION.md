# PR #221 — przeniesienie sprawdzonych poprawek A+C

Kod promowany: **`8e8f288efaa7541896580503c24be2056c3b9ae0`**.
Tymczasowa integracja z #225: `5d54c97c9b88c63d0cc5828c5d24cc8d9a275a8c`,
wyłącznie lokalna; jedyna dodatkowa zmiana źródłowa to `backend/stage_b_tests.rs`.
Weryfikacja lokalna zakończona. Aktualizacja wyłącznie istniejącej gałęzi #221
normalnym fast-forward push jest uzależniona od ponownego sprawdzenia HEAD.
Stan po aktualizacji oraz SHA commitu dokumentacji podaje opis PR.

## Zakres i historia

Baza C: `36c8fce1c4addab0303dd6a673e93c1a1a858dc7`.
Oryginalne commity C: `16f216376f06eb2182089e40060ef2858c21e6a7`
i `13a8b9140739524abf6c4fadf27e58a95c9ea1a4`.
Integration: `14a5b5a46886976b5ee0e4697225d6ee0758ccfb`.
Trial kod: `ba97a75aac9dd52e789f1a8326a9e80faf2ca5a2`.
#225: `38df381e17f217371e45e32d84ab5afa29591ef9`, otwarty.
#218–#220 są scalone; #221–#225 pozostają otwarte. Nie nastąpiły dalsze merge.

Osobny worktree, merge aktualnego integration do potomka oryginalnego C.
Rodzice merge: `13a8b91` i `14a5b5a`; żaden oryginalny commit nie został przepisany.
[Manifest dokładnych numstat pomiędzy wszystkimi czterema bazami](evidence/stage-c-promotion/diff-scope.json).
Diff względem integration zachowuje oryginalne C oraz wąskie poprawki A+C.
Kontrola porównania bajtowego potwierdza 22 niezmienione pliki C poza scalanym
chat/UI: cache, scheduler, procesy, loader oryginału, media, JNI i Java thumbnail.
Android chat.slint jest identyczny z przypiętym trial; rozszerzenia testów i
wydzielenie istniejącego dispatchera służą regresjom, bez zmiany pozostałych etapów.
Zachowane pełne historie obu rodziców. Konflikty rozstrzygnięte semantycznie:
unia zależności preview, pełne lockfile i wpisy koordynacyjne A/B/C;
zbieranie kandydatów C, sortowanie widoczne/prefetch i limit czterech
żądań. Preload używa `or_insert(AttachmentIntent::Preload)` i pozostawia jawne
Preview/Save. Indexed callbacks A pozostają. Regresje wykonują rzeczywisty
produkcyjny dispatcher, łącznie z synchronicznym callbackiem, indeksem >30,
izolacją rozmów, priorytetami 0/1/2 i odłożonymi żądaniami powyżej limitu.

Android AttachmentCard otrzymał dokładnie geometrię/interest/ratio z trial,
bez kopiowania reszty implementacji A–F. Każda dodatkowa karta zgłasza indeks,
widoczność i prefetch. Test Slint obejmuje 40 dodatkowych kart także na Androidzie,
100/500 wiadomości, eviction pikseli przy zachowanych proporcjach landscape,
scroll, draft, zmianę rozmowy/konta i zwalnianie referencji.

## Zachowane OC-05 / OC-14

LRU RGBA 32 MiB desktop / 16 MiB Android, limit metadanych 1024; usuwanie
referencji Slint także extra/draft. Jeden aktywny decoder, kolejka ≤16,
completion ≤1, cancellation i generation fencing; bounded oryginał ma osobną
linię pracy. FFprobe 5 s, miniatura 8 s, oryginał 12 s; RAII kill+wait,
limit outputu i `-protocol_whitelist file,pipe`. Budżet miniatur nie jest
limitem RSS/GPU ani pamięci oryginału. Android ma native scaling i fallback
Rust z limitem scratch 96 MiB; retriever miniatury jest per job i finally-release.
Nie przeniesiono D/E/F ani poprawki testowej #225 do zakresu C.

## Kontrakty JNI dla następnej integracji

- C zachowuje instancyjne Activity `thumbnailImage` / `thumbnailVideo`,
  oba `(Ljava/lang/String;JII)[B`, odrębne od playback `frame`.
  Rust sprawdza długość RGBA, zwalnia JNI locals i odrzuca anulowane/stare wyniki.
- E ma przenieść RTC/frame/request do właściciela procesowego CallSession/Hub;
  nie wolno przy tym zgubić metod miniatur C ani kierować ich do retrievera playback.
- F wymaga statycznego importRequest i Class GlobalRef dostępnego po Activity
  destroy; właściciel importów nie może utrzymywać starej Activity. E/F muszą
  zachować detach/FGS oraz lease ImportStore, zamiast przywracać rtc.destroy.
- Przy integracji F zachować callback E `set_muted_explicit` obok nowego Back;
  timer/reconnect nie uzyskuje prawa do unmute.

## Dalsza kolejność

1. #225 osobno: fixture ACK B, poza zakresem C; normalny review/bramki.
2. #222 D po C: capture phases i izolacja źródeł połączone z C cache/viewport
   oraz bounded preload; zachować indexed attachments A.
3. #223 E po D: FGS/CallSession i procesowy JNI/Hub z zachowanymi dekoderami C.
4. #224 F po E: ImportStore/lease i native lifecycle E/F, hierarchia Back oraz
   zachowane explicit mute. Żadna z gałęzi D/E/F nie jest aktualizowana tutaj.

Nie wykonano merge PR do integration, deploymentu, release, zmiany wersji ani CI.

## Granice weryfikacji

Testy lokalne są headless na Linux x86_64, Rust 1.98.0, FFmpeg 7.1.5;
Android: Slint 1.18.1, SDK35 / NDK27.2 / JDK17 / Gradle8.11.1.
Gradle kompiluje rzeczywistą Javę/Kotlin. JUnit ma `NO-SOURCE` w tym zakresie;
nie kopiowano testów ani zależności D/E/F, aby stworzyć pozorną walidację C.
Dodatkowo javap sprawdza deskryptory skompilowanych metod thumbnailImage/Video
przeciw sygnaturze Rust JNI. Dispatch na urządzeniu pozostaje NOT RUN.
Brak natywnego Windows i fizycznego Androida; brak deklaracji akceptacji
RTP/SAF/FGS/MediaProjection ani pomiarów RSS telefonu. Nie zbudowano wydania.

Format nowych testów, zmienionego shared viewport i wydzielonego dispatchera
jest sprawdzany przez rustfmt. Osobna ekstrakcja bloku preload najpierw utraciła
poziom wcięcia produkcji (exit 1, inne zawijanie linii); ekstrakcja zachowująca
kontekst produkcyjny ma exit 0, bez zmiany kodu. Oba receipts zachowano.
Nie deklaruje się globalnego rustfmt PASS ani hosted CI na podstawie tych kontroli.

## Wyniki wykonanych kontroli

| Kontrola | Wynik | Exit |
|---|---|---:|
| Rust workspace lib/bins/tests, synthetic-media-tests, serial/no-fail-fast | **354 PASS, 0 FAIL; 17 ignored; 33 suites** | 0 |
| Nowe priorytety żądań, produkcyjny dispatcher | **3/3 PASS**, także w pełnym Rust | 0 |
| Android preview, rzeczywisty Slint i adaptery | **15 PASS, 0 FAIL** | 0 |
| 40 dodatkowych kart, późne indeksy >30, proporcje po eviction | **PASS desktop i Android** w powyższych suitach | 0 |
| 100/500 obrazów, cache budget, reference release, generation/cancel | **PASS**, cache/shared UI/media runtime | 0 |
| A indexed attachments / Hub+HTTP+verified download / fake SAF / jawny save | **PASS**, test android_attachment_save_flow w pełnym Rust | 0 |
| FFmpeg/ffprobe cancellation/deadline/kill/reap oraz file,pipe | **PASS**, rzeczywiste procesy, owned fixtures | 0 |
| ARM64 cargo check, rzeczywisty JNI | **PASS** | 0 |
| Gradle Java/Kotlin compile | **PASS** | 0 |
| Gradle JUnit | **SKIPPED / NO-SOURCE**, 0 testów JVM | — |
| javap: oba deskryptory thumbnail przeciw Rust JNI | **PASS** | 0 |
| Clippy Linux workspace lib/bins/tests i Android ARM64 | **PASS**, domyślna polityka istniejących ostrzeżeń | 0 |
| Format nowych/zmienionych Rust fragmentów i testów | **PASS**; wcześniejszy błędny kontekst ekstrakcji zachowany | 0 |
| Tymczasowa integracja C+#225, pełne testy aplikacji | **118 PASS, 0 FAIL** | 0 |
| Scope i nienaruszone 241 źródeł/build po testach | **PASS**, oryginalne SHA C oraz integration są przodkami | 0 |
| Natywny Windows / fizyczny Android | **NOT RUN** | — |
| Hosted CI nowego HEAD | **NOT RUN w chwili przygotowania raportu**; bieżący stan w opisie PR | — |

[Receipts, dokładne komendy i Test Evidence](evidence/stage-c-promotion/TEST_EVIDENCE.json),
[czasy wygenerowane przez task-report.py](evidence/stage-c-promotion/timings.md),
[liczniki przypadków](evidence/stage-c-promotion/test-counts.json),
[raw logi i kontrolowane skrypty odtworzenia](evidence/stage-c-promotion/raw-evidence.zip).
Suity niewymagające testów mogą mieć 0 cases; nie liczy się ich jako testów PASS.
Domyślnie ignored nie zostały zmienione ani uruchomione; wymagają konfiguracji
usług/SFU, własnych fixture audio, Qt lub izolowanych instalatorów.

W tym pojedynczym pełnym uruchomieniu C przechodzi również fixture ACK z bazy.
Nie oznacza to usunięcia znanego niedeterministycznego błędu fixture. Osobna
lokalna integracja #225 kompiluje i uruchamia całą aplikację z poprawionym fixture,
w tym jego standard/load/overlap. Reszta workspace była wykonana na C; źródłowy
delta C+#225 obejmuje tylko stage_b_tests.rs. Nie cherry-pickowano poprawki do C.

## Test Evidence

Poniższe wpisy są SELF-REPORTED. Receipts zapisują rzeczywiste exit procesów
lokalnych; nie dowodzą wykonania hosted CI ani natywnej akceptacji urządzeń.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-android-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--check\", \"screenshare/src/chat_preload_tests.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"/workspace/OrbitChat/work/promote-c/helper.rs\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-format-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--check\", \"/workspace/OrbitChat/work/promote-c/preload_fragment.rs\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-format-preload-context.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--check\", \"/workspace/OrbitChat/work/promote-c/preload_fragment.rs\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-format-preload-fragment.json",
      "reason": "Temporary fragment extraction removed production nesting and changed rustfmt wrapping. Correct-context extraction passes; production code was unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/OrbitChat/work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \":app:compileReleaseJavaWithJavac\", \":app:testReleaseUnitTest\", \"--no-daemon\", \"--max-workers=2\", \"--console=plain\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures. Java/Kotlin compile PASS; JUnit task NO-SOURCE, zero JVM tests executed.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-gradle-jvm.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-c/verify-jni.py\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"chat::preload_tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-preload-regressions.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-c/verify-source.py\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-source-after-checks.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-c/verify-source.py\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-source-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-c/verify-promotion.py\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-source-scope.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Linux x86_64, Rust 1.98.0 / Slint 1.18.1 / FFmpeg 7.1.5; Android SDK35, NDK27.2, JDK17, Gradle8.11.1; owned synthetic headless fixtures. Temporary C+#225 SHA 5d54c97; no change to PR221 fixture.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-with-225-main.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --features synthetic-media-tests --lib --bins --tests",
      "environment": "Native Windows runner unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_C_PROMOTION.md",
      "reason": "No Windows executor; no execution claimed."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": ":app:testReleaseUnitTest",
      "environment": "JDK17 / Gradle8.11.1, promoted C scope",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c-promotion/c-gradle-jvm.json",
      "reason": "Gradle task executed but reports NO-SOURCE; there are no JVM unit tests in A+C. D/E/F tests and dependencies were not imported."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Install exact-SHA Android build; verify JNI dispatch, SAF, 40 attachments and 100/500 images on device.",
      "environment": "Physical Android/emulator unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "screenshare/docs/STAGE_C_PROMOTION.md",
      "reason": "No device/emulator/USB supplied. Slint software rendering and ARM64 checks do not certify device behavior."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions for promoted PR #221 HEAD",
      "environment": "Hosted GitHub Actions, before branch update",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/pull/221/checks",
      "reason": "Report prepared before push. Current hosted result is recorded in the updated PR description; no hosted success is inferred from local receipts."
    }
  ],
  "limitations": [
    "Local process receipts and PR text are self-reported, not hosted CI authority.",
    "17 default ignored Rust cases are not PASS; they require services/SFU/hardware/Qt/install fixtures.",
    "Physical Android and native Windows acceptance NOT RUN. Gradle JUnit NO-SOURCE.",
    "One formatting extraction probe exited 1; corrected production-context extraction and changed/new Rust fragments pass without source changes. No global rustfmt PASS claim.",
    "The known fixture race in integration belongs to #225; its fixture remains outside PR221. A single passing run on C does not prove fixture stabilization.",
    "Cache bounds cover thumbnail pixels, not total RSS/GPU/original media."
  ]
}
```
