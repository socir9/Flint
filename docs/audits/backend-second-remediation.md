# Druga remediacja backendu OrbitChat

Baza `da314e91e5f91c1562ae4c32dc4e0e51765fe8c0`. Kod wraz z ostatnim pinem narzędziowym `03b50aa698b6bd267d360119f1e5c4264836ae69`. Kandydat lokalny do ponownego niezależnego review.

Zabezpieczono kwalifikację shardów, readiness Alembic, budżet mutacji, cleanup i uzgadnianie multipart. Regresje końcowej bramki ujawniły także wyścig WebSocket podczas zamknięcia i pośredni stan po odmowie downgrade. Przeszło 519 unikatowych przypadków JUnit. Pokrycie łączne linii i gałęzi wyniosło 94.67%, pokrycie linii 96.06%, gałęzi 88.87%.

Pełny raport, macierz 19 ustaleń i nowe pozycje, surowe pomiary, inwentarz oraz odtworzenie są w `E:/Temp/orbitchat-backend-second-remediation`. Nie wykonano publikacji ani zmian produkcji.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "& \"E:/Temp/orbitchat-backend-second-remediation/probes/run-qualification.ps1\"",
      "environment": "PowerShell 7 z Docker Desktop, czysty checkout, pięć izolowanych projektów Compose",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-backend-second-remediation\\evidence\\final-03b50aa698b6\\qualification-5baa8fe1b0d649a8825912f101bcbc08"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "& \"E:/Temp/orbitchat-backend-second-remediation/probes/run-static-and-migrations.ps1\"",
      "environment": "Kontenery Linux amd64, Ruff, Pyright, OpenAPI, kontrakty sieci, migracje i rollback",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-backend-second-remediation\\evidence\\final-03b50aa698b6\\gates"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "& \"E:/Temp/orbitchat-backend-second-remediation/probes/run-perf-final.ps1\"",
      "environment": "Linux amd64, czyste snapshoty A i C, bez równoległych kompilacji",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-backend-second-remediation\\evidence\\perf-final"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "& \"E:/Temp/orbitchat-backend-second-remediation/probes/run-scans.ps1\" -ApplicationOnly",
      "environment": "Trivy 0.71.1 i pip-audit dla dokładnych obrazów i obecnego lockfile. PASS oznacza wykonanie",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-backend-second-remediation\\evidence\\scans"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python server/scripts/backend_audit/run_shards.py (wywołanie zapisane w probes/run-qualification.ps1)",
      "environment": "Wcześniejszy stan 599c12a, własne shardy Docker Desktop",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-backend-second-remediation\\evidence\\final-599c12ad8448\\qualification.txt",
      "reason": "Wyścig zapisu po WebSocket close oraz odmowa wielorewizyjnego downgrade. Zachowany dowód RED."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Workflow Backend (.github/workflows/backend.yml)",
      "environment": "GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Brak zdalnego przebiegu",
      "reason": "Zadanie ogranicza się do lokalnych commitów."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Natywny Flint i jego LiveKit SDK na urządzeniu",
      "environment": "Desktop i Android",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Brak przebiegu urządzeń",
      "reason": "Sondy klienta wykonano na izolowanym SDK Python."
    }
  ],
  "limitations": [
    "Syntetyczny ruch Docker Desktop, bez SLO produkcji",
    "TURN UDP i reconnect dwóch klientów SDK Python. TURN/TLS i natywne klienty pozostają niezweryfikowane",
    "Wzrost P95 GET C8 względem bazy wykazano w laboratorium. Brak przypisania różnicy do konkretnej zmiany",
    "Uzgadnianie niepewnego Complete multipart może okresowo powtarzać HEAD bez ostatecznego horyzontu",
    "Resztkowe alerty obrazów opisuje oddzielny inwentarz. Hosted CI NOT RUN"
  ]
}
```

## Kwalifikacja

Rozróżniono lokalną gotowość do ponownego review od warunków wdrożenia. Podsumowanie wydajności i zakresu bezpieczeństwa pozostaje w katalogu dowodów.
