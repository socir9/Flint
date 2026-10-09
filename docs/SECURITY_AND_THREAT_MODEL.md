# Security and threat model

Threats: account takeover/token theft, malicious uploads, authorization/subscription/media-room bypass, invitation/rate-limit abuse, SSRF, supply-chain compromise and secret leakage. Mitigations: Argon2id/password/session rotation/MFA-ready design; secure cookies or short tokens; strict server authorization; authenticated uploads with exact length/SHA-256 verification and immutable object promotion; bounded native parsers and validated Slint actions; allowlisted external URLs; scoped LiveKit grants; rate limits/auditing; SSRF allowlists; lockfiles/SBOM/audits; secret manager in production; redacted structured logs. Development example credentials are non-production-only.

The operator-requested ordinary-attachment policy has no application type/size ceiling
or aggregate quota, and accepts empty files. The default `disabled` scanner policy
makes no malware-safety claim: new uploads report `not_scanned`. Authorization,
ownership, exact length/hash checks, disk streaming and cancellation remain enforced.
Unsupported or invalid attachment media stays an opaque authenticated download with
attachment disposition and `nosniff`. Avatar and recorded-voice uploads retain their
nonempty, MIME, decoder and duration guards. Storage/protocol capacity, available disk
and signed 64-bit metadata remain technical limits. Explicit ClamAV remains optional.

Native release credentials are isolated from build/package execution. Local production
operations sign only the owned application/helper EXEs, use SHA256/RFC3161, and verify
OS certificate-chain trust plus the reviewed publisher/thumbprint policy. Vendor DLLs
remain unchanged and are covered by final package hashes. No NSIS/Electron installer
is part of the native ZIP flow. PFX/password and metadata private key never appear in
argv, repository files, artifacts or diagnostics. No package executable is run in the
credential step. The retained workflow uses the reviewer-gated `release-signing`
Environment and a no-checkout signer; it has been checked statically only.

Update signatures cover schema/version/time/channel and both distribution URLs,
sizes and SHA256/SHA512. Compile-time production public trust is distinct from
fixture trust. Publication snapshots input bytes before verification, serializes
writers and binds atomic current-pointer replacement to an expected prior hash.
Immutable packages precede metadata visibility; exact completed objects can resume
an interrupted publication. Rollback metadata may renew signed timestamps under
CAS without changing artifacts or version. Key rotation needs an overlap/bridge
release trusted by installed clients. Helpers verify signed bytes before install,
serialize the installation, bind readiness to PID/nonce/version/trust and restore
the verified previous version on startup failure.

Production certificate/private-key material is unavailable in the current local
acceptance environment. Fixture E2E and a real OS-trusted SDK verification fixture
do not establish production OrbitChat signing. See [release operations and evidence](../client/docs/verification/rust-production-release.md).


Private two-user releases are explicitly separate from public production. They
require exact self-signed RSA3072/SHA256 CodeSigning-only/CA=false leaf pins and
public-only CurrentUser Root plus TrustedPublisher entries, current validity and
OS-valid embedded Authenticode. This is not trust for every self-signed certificate.
Private signing uses a nonexportable persisted user CNG key; its Ed25519 key is
CurrentUser-DPAPI protected outside all Git checkouts. Credential acquisition follows
clean reviewed source and signed provenance; build/package remain credential-free.
Private timestamp policy may be false with explicit expiry/rotation limits; public
production timestamp/CA policy remains mandatory. See private-self-signed release
operations; absent second-host/physical evidence is not inferred from local tests.
