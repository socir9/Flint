# ADR 0001: security identifiers, sessions, and authorization

- Status: accepted
- Date: 2026-07-13

## Context

OrbitChat needs sortable identifiers, immediate session revocation, safe retries, and Discord-like
permissions without splitting the MVP into premature services.

## Decision

Use RFC 9562 UUIDv7 values in native PostgreSQL UUID columns. Use short-lived HS256 access JWTs
with strict issuer/audience/type/version validation, while keeping rotating opaque refresh tokens
hashed in server-side device-session families. Protected HTTP and WebSocket entry points recheck
account and session state.

Represent community permissions as a documented integer bit set. Membership, ownership, role
hierarchy, and channel overrides are resolved in a single backend evaluator described in
`server/docs/PERMISSIONS.md`. Database mutations and user-visible realtime changes share a
transactional per-recipient outbox; Redis is fanout acceleration rather than durable truth.

## Consequences

- UUIDs are globally safe and sort approximately by creation time without exposing a centralized
  sequence.
- Access-token verification remains cheap, while explicit revocation and password changes are
  honored on the next protected request.
- Adding a permission requires assigning a new stable bit and updating the known mask, tests, and
  client labels. Unknown bits fail validation and are masked from evaluated results.
- Authorization stays consistent across HTTP, realtime, upload, and LiveKit adapters, at the cost
  of database reads that can later be cached only with explicit invalidation.
