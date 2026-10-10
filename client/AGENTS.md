# Replacement client ownership

Own `client/**`, replacement client CI and client coordination documentation.
No runtime/framework has been selected. Read `../docs/NEW_CLIENT.md` and the
root agent guide before implementing. Use existing contracts and backend.
Record necessary contract requests in
`../docs/coordination/client-contract-requests.md` before backend changes.

Use headless tests and owned synthetic fixtures; set `DISABLE_TELEMETRY=1`.
Do not access host camera, microphone, audio, screen, notifications or display
sockets, or launch visible host GUIs. Keep credentials outside the repository.
Do not revive the previous client build/release pipelines implicitly.

Report actual process exits and structured Test Evidence, including Windows,
Linux and limitations. Do not force-push, rewrite history, delete worktrees
or merge to main.
