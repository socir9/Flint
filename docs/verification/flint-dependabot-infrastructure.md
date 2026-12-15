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
| docker | `/server`, `/infra/minio` | `Dockerfile` files; `screenshare/packaging/Dockerfile.arch` is excluded because it builds from a local-only audit image |
| docker-compose | `/`, `/deploy` | `compose*.yaml` files |

Created lockfiles: none. Every supported ecosystem that needs a lockfile already has one tracked by Git, and all of them are consistent with their manifests. `.gitignore` does not exclude any required lockfile. Grouping keeps minor/patch version updates together; security updates are intentionally not grouped so critical fixes stay separate.

Follow-up after merge: Dependabot ran every configured ecosystem on `main`. `github_actions`, `docker_compose`, `uv`, `cargo` and `gradle` jobs succeeded. The `docker` job failed with `private_source_authentication_failure` for `orbitchat-slint-arch-audit-20261009` from Docker Hub: `Dockerfile.arch` uses a locally audited image that is not published. The `/screenshare/packaging` directory was removed from the Docker entry; that digest stays manually maintained. Dependabot alert #309 is now `fixed`.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --with pyyaml python -c \"yaml.safe_load(open('.github/dependabot.yml'))\"","environment":"Python 3.12, PyYAML","result":"PASS","source":"self-reported","artifact":"none","reason":"Valid YAML, version 2, six update entries."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"cargo metadata --locked --no-deps --manifest-path <workspace>/Cargo.toml","environment":"Rust 1.98","result":"PASS","source":"self-reported","artifact":"none","reason":"Lockfiles consistent for screenshare/android, android/preview and tests/flint-parity; screenshare validated separately."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv lock --check","environment":"uv 0.6.5, Python 3.12","result":"PASS","source":"self-reported","artifact":"none","reason":"server (104 packages) and infra/network (2 packages) lockfiles are current."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"Dependabot update jobs for cargo, uv, gradle, github_actions and docker_compose on main","environment":"GitHub Dependabot","result":"PASS","source":"self-reported","artifact":"https://github.com/socir9/Flint/actions","reason":"All five ecosystems completed successfully after the config reached main."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"Dependabot update job for docker on /infra/minio, /screenshare/packaging, /server","environment":"GitHub Dependabot","result":"FAIL","source":"self-reported","artifact":"E:/Temp/opencode/dependabot-docker.log","reason":"private_source_authentication_failure for the local-only orbitchat-slint-arch-audit-20261009 image; /screenshare/packaging removed from the entry."}
  ],
  "limitations": ["Dependabot pull request generation beyond the observed jobs is pending.", "The local Arch audit image digest is maintained manually.", "manifests and lockfiles are tracked, but GitHub re-indexing is asynchronous."]
}
```
