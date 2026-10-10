# Docker development

Keep an existing `.env`; copy `.env.example` only when configuration is absent.
Choose a unique Compose project/ports for each worktree. Use `scripts/doctor.ps1`,
`scripts/dev-up.ps1` and `scripts/test-all.ps1` (Linux: corresponding `.sh`).
`compose.yaml` retains development volumes; `compose.test.yaml` isolates tests.
The retired client E2E overlay has been removed. Services use internal DNS and
host ports bind to 127.0.0.1. Production examples retain their existing scope.
