# Bootstrap report

Checked 2026-07-13 on Windows 11 Pro 64-bit (10.0.26200), PowerShell 7.6.3. Workspace was empty and not a Git repository; no user changes, commits, branches, remotes, tags or ignored files existed. Local Git repository initialized with `main`, then `integration` created.

Detected: Git 2.49.0.windows.1; Docker 29.6.1 (daemon 29.6.1); Compose v5.2.0; Node 22.16.0/npm 11.6.3; Python 3.12.1 (also 3.11/3.10); Codex CLI 0.144.1. pnpm/yarn unavailable. Ports 3000, 5173, 5432, 6379, 7880, 7881, 9000, 9001 had no listeners. I: had ~123.5 GiB free.

Initial scripted inspection required escalation because the Windows sandbox helper executable was unavailable; no sandbox bypass flag was used.
