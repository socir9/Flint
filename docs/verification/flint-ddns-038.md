## Summary

Synchronizacja GitHuba z wydaniem Flint 0.2.38 i poprawką VC. Numery desktopu oraz Androida (20238) odpowiadają pakietom z commitu ced1ef5c, już opublikowanym na stabilnych kanałach. Bez zmiany protokołu, nowych binariów i zmian API.

```text
ghostdrive.zapto.org → porównanie z adresem LiveKit z chwili uruchomienia
  zgodny → bez zmian
  powtarzalna różnica → sprawdzenie HTTPS, rozmów i stanu kontenera
    brak aktywności → restart wyłącznie LiveKit Flinta i ponowna kontrola
```

## Evidence

Wcześniejszy adres rozgłaszany przez LiveKit różnił się od DDNS. Po odświeżeniu oba testowe połączenia odebrały dźwięk w przeciwnych kierunkach (440 i 660 Hz) i serwer ogłaszał bieżący adres. Próba z jednego komputera działała również przed odświeżeniem, co ogranicza wnioski o pierwotnej awarii. Publiczny odczyt HTTPS potwierdził sumy trzech pakietów, dwóch manifestów wersjonowanych i dwóch aktywnych.

## Merge Danger

Monitor działa na hoście z Dockerem i Pythonem 3.11+. Nie zmienia DNS, firewalla, Matrix ani kodu aplikacji. Wykorzystuje istniejące automatyczne wykrywanie STUN. Zakłada jeden publiczny rekord IPv4 i dostępność wpisu startowego LiveKit. Odstęp prób restartu wynosi minimum 30 minut. Między sprawdzeniem bezczynności i restartem może rozpocząć się nowa rozmowa. Nie jest to mechanizm TURN.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python3 -B -m unittest discover -s deploy/livekit-ddns -v",
      "environment": "Isolated Linux container without network",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "7 tests, mocked LiveKit, Docker, HTTPS and DNS"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -File check-ddns/verify.ps1",
      "environment": "Local release staging with published HTTPS URLs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "readback-versioned.json, 5 SHA-256 matches"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -File check-ddns/verify.ps1 -Stable",
      "environment": "Local release staging with published HTTPS URLs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "readback-stable.json, 2 SHA-256 matches"
    }
  ],
  "limitations": [
    "Local release scripts and raw receipts are outside Git. Hosted Actions have been blocked by account billing.",
    "No independent two-network voice test. No physical device or new client release required for the DDNS monitor."
  ]
}
```
