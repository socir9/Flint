# Release process

Release candidate is reviewed from `integration`; promotion to `main` requires owner authorization, green CI, security review, migration/rollback review, artifact validation and release notes. Protect `main` and `integration`: PR + CI required, no force push/direct deletion, release review required for main.

## Windows release-signing trust boundary

Normal client CI always produces unsigned Windows packages and has no access to signing secrets.
`.github/workflows/windows-release-signing.yml` is the only supported Authenticode path. It accepts
a manual dispatch only when the selected ref is `main`; automatic releases accept `v*` tags. Tag
immutability must be enforced with a repository ruleset so an accepted release tag cannot be moved.

The workflow first builds an unsigned unpacked application and binds its SHA-256 to the repository,
commit, ref, run ID, and run attempt. A no-checkout Environment job verifies those bindings and signs
`OrbitChat.exe`. A credential-free job then packages that signed payload with Electron Builder. The
final no-checkout Environment job extracts the NSIS payload and requires the embedded application
to be the exact signed executable before signing the outer installer. Jobs with credentials never
run npm, Electron Builder, or repository scripts. The workflow publishes only the doubly verified
installer and public verification metadata.

Repository administrators must configure all of the following before enabling releases:

1. Protect `main` with pull requests, required CI/reviews, blocked force pushes and deletions, and
   restrict who can push. Protect `v*` tags with a ruleset that restricts creation and blocks update
   and deletion except for designated release managers.
2. Create the GitHub Environment **`release-signing`**, add required reviewers who are independent
   of the dispatcher, prevent administrator bypass, and restrict deployment branches/tags to
   protected `main` and protected `v*` tags.
3. Store `WINDOWS_SIGNING_CERTIFICATE_PFX_BASE64` and
   `WINDOWS_SIGNING_CERTIFICATE_PASSWORD` as Environment secrets, not repository secrets. The
   certificate value is the base64 encoding of the PFX bytes. Do not retain the former `WIN_CSC_*`
   repository secrets after migration.
4. Review changes to the signing workflow as security-sensitive and require CODEOWNERS approval.
   GitHub-hosted runner, Actions artifact service, Windows SDK SignTool, the configured timestamp
   authority, and GitHub Environment enforcement remain trusted dependencies.
