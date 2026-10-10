# Architecture

The existing backend is a modular FastAPI monolith. Domain services are separated
from HTTP/WebSocket, SQLAlchemy/PostgreSQL, Redis, MinIO and LiveKit adapters.
LiveKit owns the SFU; the server authorizes scoped room tokens. Shared schemas
and permission contracts remain in `contracts/`. Android is deferred.

ScreenShare in `screenshare/` uses Rust/Slint, Tokio/reqwest and authenticated
WebSocket workers, a session-epoch-bound backend Hub and native LiveKit RTC.
The supplied UI is connected through AuthAdapter/ChatAdapter. Credentials use
the OS vault; private downloads are streamed and verified on request. An
independent signed updater/helper retains existing installed-client identities.
See [client implementation and limitations](../screenshare/README.md).
Backend source, migrations, contracts and deployment remain unchanged.
