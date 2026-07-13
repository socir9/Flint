# Docker development

Copy `.env.example` to `.env` and choose a unique `COMPOSE_PROJECT_NAME` and ports per worktree (for example `orbitchat-backend`/8100 and `orbitchat-client`/8200). Run `./scripts/doctor.ps1`, `./scripts/dev-up.ps1`, and `./scripts/test-all.ps1`. `compose.yaml` uses persistent development volumes; test/e2e overlays use isolated project names and disposable volumes. Services use internal DNS. Bind host ports to 127.0.0.1. `compose.production.example.yaml` is educational only: production needs managed secrets, TLS/DNS, backups, monitoring, TURN and firewall/UDP design.
