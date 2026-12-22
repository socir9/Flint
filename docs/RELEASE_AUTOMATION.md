# Flint release automation

`release-after-green.yml` is a fail-closed release pipeline for changes that
have already landed on `main`. It does not run from a pull-request checkout.
The gate resolves the merged pull request for the main commit and accepts only
the `socir9/Flint` repository and authors `socir9` or `Blendehr`. It then checks
the successful Actions runs for the exact pull-request head SHA. A platform is
packaged only when its files changed in the first-parent diff.

The workflow is intentionally dormant until the repository is provisioned with
these protected settings.

- `FLINT_RELEASE_ENABLED=true` enables the dedicated Windows and Linux release
  runners.
- `FLINT_WINDOWS_RUNTIME_DIRECTORY` points to the reviewed FFmpeg and runtime
  files on the Windows signer. It is never read from a pull-request job.
- The `flint-release` Windows runner must use the CurrentUser certificate whose
  public thumbprint is already pinned in `screenshare/update-core/update-trust.json`.
- The same trusted Windows profile must contain
  `%LOCALAPPDATA%/OrbitChat/PrivateRelease/20261006/metadata-key.dpapi`.
  The workflow streams the decrypted key to `orbitchat-release` and never logs
  or stores the clear value.
- The `flint-release` Linux runner must provide the reviewed Arch build
  environment used by `screenshare/scripts/package-arch.py`.

Publication is a separate protected environment. Set `FLINT_PUBLISH_ENABLED=true`
only after the server has a restricted SSH key and a root-owned publisher at the
configured command path. The key must be limited to that host and command, and
the publisher must stage files, verify hashes and signed metadata, atomically
activate the feed, retain the previous release, and perform HTTPS readback.
The workflow uses `sudo -n` and never accepts a root password or an arbitrary
shell command from a pull request.

Until these settings and runner identities are verified, the gate still checks
the merged PR and CI but skips packaging and publication. This avoids claiming
a release when signing or server rollback controls are absent.
