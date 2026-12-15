## Summary

Repair Dependabot coverage and the Cargo lockfile detection error.

Root cause: the repository had no `.github/dependabot.yml`. The alert points at `screenshare/update-core/Cargo.toml`, but a Cargo workspace has exactly one lockfile, `screenshare/Cargo.lock`, at the workspace root. A Dependabot Cargo job must be configured for the directory that contains both the manifest and that lockfile; pointing an update at the member directory cannot find a lockfile. The GitHub dependency graph is not the problem: its SBOM already lists `zip 8.6.0` and `zip 0.6.6` from the workspace lockfile. No `update-core/Cargo.lock` is added: Cargo ignores member lockfiles and a second lockfile could silently diverge.

Audited ecosystems and configured update entries:

| Ecosystem | Directories | Manifest / lockfile |
| --- | --- | --- |
| cargo | `/screenshare`, `/screenshare/android`, `/screenshare/android/preview`, `/screenshare/tests/flint-parity` | `Cargo.toml` + tracked `Cargo.lock` in each |
| uv | `/server`, `/infra/network` | `pyproject.toml` + tracked `uv.lock` in each |
| gradle | `/` | root composite includes both Android builds; no lockfile required |
| github-actions | `/` | pinned SHA refs in `.github/workflows` |
| docker | `/server`, `/infra/minio`, `/screenshare/packaging` | `Dockerfile` files |
| docker-compose | `/`, `/deploy` | `compose*.yaml` files |

Created lockfiles: none. Every supported ecosystem that needs a lockfile already has one tracked by Git, and all of them are consistent with their manifests. `.gitignore` does not exclude any required lockfile. Grouping keeps minor/patch version updates together; security updates are intentionally not grouped so critical fixes stay separate.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --with pyyaml python -c \"yaml.safe_load(open('.github/dependabot.yml'))\"","environment":"Python 3.12, PyYAML","result":"PASS","source":"self-reported","artifact":"none","reason":"Valid YAML, version 2, six update entries."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"cargo metadata --locked --no-deps --manifest-path <workspace>/Cargo.toml","environment":"Rust 1.98","result":"PASS","source":"self-reported","artifact":"none","reason":"Lockfiles consistent for screenshare/android, android/preview and tests/flint-parity; screenshare validated separately."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv lock --check","environment":"uv 0.6.5, Python 3.12","result":"PASS","source":"self-reported","artifact":"none","reason":"server (104 packages) and infra/network (2 packages) lockfiles are current."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"Dependabot update jobs","environment":"GitHub Dependabot","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"The configuration only takes effect on the default branch; jobs cannot be triggered locally."}
  ],
  "limitations": ["Dependabot PR generation must be observed after merge.", "Alert #309 closes only after the ZIP fix reaches main and Dependabot re-scans.", "The docker entry for /screenshare/packaging targets Dockerfile.arch; whether Dependabot indexes that filename is pending verification."]
}
```
