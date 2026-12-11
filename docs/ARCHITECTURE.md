# Architecture

The existing backend is a modular FastAPI monolith. Domain services are separated
from HTTP/WebSocket, SQLAlchemy/PostgreSQL, Redis, MinIO and LiveKit adapters.
LiveKit owns the SFU; the server authorizes scoped room tokens. Shared schemas
and permission contracts remain in `contracts/`. Flint has active Windows, Linux and Android clients. Desktop clients share Rust and Slint, while Android uses Kotlin and the shared native integrations.

ScreenShare in `screenshare/` uses Rust/Slint, Tokio/reqwest and authenticated
WebSocket workers, a session-epoch-bound backend Hub and native LiveKit RTC.
The supplied UI is connected through AuthAdapter/ChatAdapter. Credentials use
the OS vault; private downloads are streamed and verified on request. An
independent signed updater/helper retains existing installed-client identities.
See [client implementation and limitations](../screenshare/README.md).
Backend source, migrations, contracts and deployment remain unchanged.

Current backend and infrastructure audit remediation is tracked in
[the local remediation report](audits/backend-remediation-4dffeb9.md). The report distinguishes
source commits and pinned build inputs from deployed artifacts.
