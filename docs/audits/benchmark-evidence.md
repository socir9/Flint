# M01 — ścisły odczyt danych benchmarku

Baza 49c95b2f16d9d67824953885184a2ff1d1c8d5be. Zweryfikowany kod 72d34173bb3c07aee5ec4deee62608abe87cbdf4.
Wyniki lokalne w E:/Temp/orbitchat-benchmark-evidence. Przeliczono 12 archiwów, ponowiono niezależne mutacje oraz wykonano nowe sondy REST i WS. Bramka potwierdziła 527 unikatowych zaliczeń i 94.78% łącznego pokrycia.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -B -m unittest discover -s server/scripts/backend_audit",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\green.txt",
      "environment": "PowerShell 7 i Python",
      "result": "PASS"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -B probes/archive.py",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\archive-final.log",
      "environment": "PowerShell 7 i Python",
      "result": "PASS"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -B probes/mutate.py",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\mutate-final.log",
      "environment": "PowerShell 7 i Python",
      "result": "PASS"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -B probes/recheck.py",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\standards-resolution.md",
      "environment": "PowerShell 7 i Python",
      "result": "PASS"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -B probes/spec-recheck.py work",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\spec-resolution.md",
      "environment": "PowerShell 7 i Python",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pwsh -File probes/live.ps1",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\live.log",
      "environment": "Docker Desktop Linux amd64",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -File probes/qualification.ps1 -Tag closure",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\72d34173bb3c07aee5ec4deee62608abe87cbdf4\\qualification.log",
      "environment": "Docker Desktop Linux amd64",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pwsh -File probes/static-gates.ps1 -EvidenceName static-gates-72d34173bb3c07aee5ec4deee62608abe87cbdf4",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\72d34173bb3c07aee5ec4deee62608abe87cbdf4\\static-gates.log",
      "environment": "Docker Desktop Linux amd64",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "pwsh -File probes/exact-scans.ps1 -EvidenceName exact-scans-72d34173bb3c07aee5ec4deee62608abe87cbdf4",
      "source": "self-reported",
      "artifact": "E:\\Temp\\orbitchat-benchmark-evidence\\evidence\\72d34173bb3c07aee5ec4deee62608abe87cbdf4\\exact-scans.log",
      "environment": "Docker Desktop Linux amd64",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions Backend",
      "source": "self-reported",
      "artifact": "Brak przebiegu",
      "environment": "Hosted CI",
      "result": "NOT RUN",
      "reason": "Zakres wyłącznie lokalny."
    }
  ],
  "limitations": [
    "Zaufany lokalny host i Docker. Sumy nie są podpisami.",
    "V1 nie rejestrował liczby paczek ani rzeczywistych limitów sondy.",
    "Produkcja poza zakresem."
  ]
}
```
