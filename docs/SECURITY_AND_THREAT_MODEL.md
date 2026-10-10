# Security and threat model

Threats include account takeover/token theft, malicious uploads, authorization,
subscription/media-room bypass, invitation/rate-limit abuse, SSRF, supply-chain
compromise and secret leakage. Backend mitigations remain: Argon2id, session
rotation, secure cookies/short access tokens, server authorization, authenticated
uploads, exact length/SHA-256 checks, immutable object promotion, scoped LiveKit
grants, rate limits/auditing, SSRF allowlists, locked dependencies and redacted logs.
Development example credentials are non-production-only.

Ordinary attachments have no application type/size ceiling or aggregate quota
and accept empty files. Default disabled scanning makes no malware-safety claim:
new uploads report `not_scanned`. Authorization, ownership, exact length/hash,
disk streaming and cancellation remain enforced. Unsupported media stays an
authenticated opaque download with attachment disposition and `nosniff`.
Avatar/recorded-voice uploads retain their MIME, decoder and duration guards.
Storage/protocol capacity, available disk and signed 64-bit metadata remain
technical limits; explicit ClamAV is optional.

Previous client and release/signing/updater code were removed locally. A
replacement must validate untrusted inputs, protect session/account boundaries
and consume server-scoped media grants. Never embed backend secrets. Packaging,
signing and update security require reviewed design and fresh release validation.
Existing backend configuration, stored data and deployment are retained.
The reset does not revoke credentials or change deployed releases.

ScreenShare implements epoch-bound account continuations, OS-vault session
storage, metadata-first streamed/private downloads with length/hash checks,
explicit call/capture consent and cancellation independent of network cleanup.
The relocated updater verifies Ed25519 envelopes, package inventory, Windows
publisher policy and transactional recovery. Public trust remains unchanged;
private signing keys remain outside Git. Whole-desktop-only source labels avoid
implying narrower monitor consent. See the integration evidence and remaining
physical/platform acceptance limits.
