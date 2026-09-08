# Security and threat model

Threats: account takeover/token theft, malicious uploads, XSS, unsafe Electron IPC/navigation/windows, authorization/subscription/media-room bypass, invitation/rate-limit abuse, SSRF, supply-chain compromise and secret leakage. Mitigations: Argon2id/password/session rotation/MFA-ready design; HttpOnly secure cookies or short tokens; strict server authorization; content-type/size/scanning/quarantine uploads; CSP/escaped rendering; typed validated allowlisted IPC; deny navigation/windows except allowlisted external URLs; scoped LiveKit grants; rate limits/auditing; SSRF allowlists; lockfiles/SBOM/audits; secret manager in production; redacted structured logs. Development example credentials are non-production-only.

Authenticode credentials are isolated in the reviewer-gated `release-signing` GitHub Environment.
Unsigned packaging executes with no signing material. Signing is limited to protected `main` or
immutable protected release tags and occurs in no-checkout jobs only after same-run origin metadata,
SHA-256, and signature state are verified. The application executable is signed before credential-free
NSIS packaging; the embedded executable is then re-verified before the outer installer is signed.
No repository npm or lifecycle script runs while signing credentials are available.
