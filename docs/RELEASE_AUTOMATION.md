# Flint update automation

The public release workflow validates eligibility on GitHub-hosted Ubuntu. Only
the private release repository runs packaging, signing and delivery. Keep both
production switches off during staging. The Rust CodeQL schedule is independent.

## Staging

In the private repository, run the release workflow with mode `staging` and
the full SHA of the current public main. The release tooling is checked out
separately. Application sources must match the public main tip and a merged
same-repository PR from socir9 or Blendehr with successful applicable PR checks.
The private staging branch is restricted in the workflow to a manual owner run.
Open public PR heads and stale commits are rejected.

The staging plan requests both channels. It reads the server ledger before
building. Windows and Arch ship together under one signed manifest. Their
version is the next patch above the highest of Cargo, the current production
feed and the selected channel's high-water mark. The plan passes that same
version to each desktop job. Android has a separate version and monotonically
increasing versionCode. The build modifies only disposable source copies.

The staging URLs are under `/native/staging/flint/` and
`/native/staging/android/`. These are HTTPS endpoints accessible to anyone
who knows the URLs. Never put signing keys, runner data or logs in a feed.
Production remains under `/native/flint/` and `/native/android/`.

## Recovery and reruns

The receiver locks the selected platform and persists its state outside the
web root in `/var/lib/flint-publisher/<channel>/{desktop,android}.json`.
A receipt records the public commit SHA, version, Android code if applicable,
and exact manifest digest. Each channel has independent state. A write-ahead
record precedes the immutable directory rename and atomic manifest replacement.
The receiver finishes an interrupted activation under lock on the next request.
Unexpected state, stale manifest digest, duplicate SHA with different bytes,
version conflicts, invalid signatures and mismatched payloads stop publication.

A full rerun always starts with the gate and plan. An already published SHA
skips compilation, signing and activation for that platform. A manual rerun
verifies the existing immutable files over HTTPS again. After partial success
only the missing platform is built. Use a fresh dispatch or **Re-run all jobs**
to recompute the plan. Artifact names include the attempt number. Do not mix
downloads from separate attempts or delete state to retry a deployment.

A receipt describes activation on disk. A successful delivery also requires
HTTPS verification of the stable and versioned manifests and all payloads.
On readback failure inspect the endpoints before any rollback. Previous stable
metadata is retained by digest outside the web root and earlier releases stay
immutable. Restoring a pointer does not remove a receipt or allow version reuse.

See [runner setup](../.github/RELEASE-RUNNERS.md).
