# Media architecture

LiveKit Server is the only SFU/media plane. API authorizes membership and issues time/room/scoped tokens. Client detects system-audio capability at runtime; it never assumes support. Screen share uses browser/Electron capture APIs and validates color pipeline on supported platforms. Device selection, quality, reconnect and room conventions live behind client media adapters. No custom SFU, TURN, or Python media server.
