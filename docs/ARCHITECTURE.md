# Architecture

Modular monolith: Electron + React/TypeScript renderer talks to FastAPI REST `/api/v1` and authenticated versioned WebSocket events. Python domain services are separated from HTTP/WebSocket, SQLAlchemy/PostgreSQL, Redis, MinIO and LiveKit adapters. LiveKit owns WebRTC/SFU; Python only authorizes and issues scoped tokens. Schemas in `contracts/` derive client types. Electron-only main/preload code stays isolated for future mobile reuse.

ADRs: [001 modular monolith](adr/001-modular-monolith.md), [002 LiveKit media](adr/002-livekit-media.md).
