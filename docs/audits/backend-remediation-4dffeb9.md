# Remediacja backendu OrbitChat / Flint

Baza audytu i prac: `4dffeb9afb1155222f80433ee3dff7d59f22b981`. Prace lokalne. Hosted CI: NOT RUN. Dowody wykonania są przechowywane poza Git w katalogu `../evidence/` względem worktree.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p oc-remediation-baseline-4dffeb9 -f compose.test.yaml pull minio-test minio-init-test",
      "environment": "Docker Desktop Linux, Compose bazy",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/baseline-minio-pull.txt",
      "reason": "Brak dostępu do przypiętego minio/mc."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose -p oc-remediation-candidate-4dffeb9 -f compose.test.yaml --profile test up -d --build --wait --wait-timeout 60 api-test",
      "environment": "Docker Desktop Linux, odrębny projekt testowy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/candidate-p1-up2.txt"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Natywne uruchomienie pakietu Flint",
      "environment": "Windows host",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Remediacja backendu w Docker Linux, bez uruchamiania natywnych klientów."
    }
  ],
  "limitations": [
    "Pierwsze potwierdzenie rozruchu, końcowa weryfikacja i macierz będą uzupełnione w trakcie tej remediacji."
  ]
}
```
