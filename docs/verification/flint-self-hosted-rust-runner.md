## Summary

Move the Rust CodeQL jobs from GitHub-hosted runners to the dedicated self-hosted runner `technolutions-codeql-rust`, registered directly in `socir9/Flint`.

- Runner: KVM VM on `technolutions`, user `runner` (no sudo), 16 vCPU, 40 GiB, labels `codeql-rust,technolutions`.
- Workflow: only `analyze-rust-weekly` and `analyze-rust-full` use `runs-on: [self-hosted, linux, x64, codeql-rust, technolutions]`; every other job stays on GitHub-hosted runners.
- Timeout: 360 minutes for both Rust jobs.
- SARIF: uploaded with the workflow `GITHUB_TOKEN` (`security-events: write`); no PAT and no cross-repository token.
- Security: the Rust jobs never run on `pull_request`; fork pull request workflows require approval for all external contributors; the repository default workflow token is read-only; the VM has no host secrets, no Docker socket, no production mounts, and an egress firewall.
- Rollback: revert this workflow change to `ubuntu-latest`; the VM and runner are independent of the workflow.

Residual risk: GitHub does not offer per-workflow runner restrictions for a repository-level runner on a personal account. A maintainer-approved malicious pull request could still execute code inside the VM. The VM isolation limits the blast radius; a per-job VM reset is being implemented.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --with pyyaml python -c \"yaml.safe_load(open('.github/workflows/codeql.yml'))\"","environment":"Python 3.12, PyYAML","result":"PASS","source":"self-reported","artifact":"none","reason":"Workflow is valid YAML after the runs-on/timeout change."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"GET /repos/socir9/Flint/actions/runners","environment":"GitHub API","result":"PASS","source":"self-reported","artifact":"none","reason":"Runner id 21 technolutions-codeql-rust is online with labels self-hosted, Linux, X64, codeql-rust, technolutions; the control repository has no runners."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"bash isolation-test.sh inside the VM","environment":"KVM VM, Ubuntu 24.04","result":"PASS","source":"self-reported","artifact":"none","reason":"11/11 checks: no Docker socket, no host mounts or keys, runner without sudo, host SSH/Postgres blocked, GitHub egress works, 16 vCPU, KVM."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"workflow_dispatch rust-weekly on the self-hosted runner","environment":"GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Requires this workflow on main; end-to-end validation is pending."}
  ],
  "limitations": ["Host user-manager restart and host-side nft guard are pending the owner's sudo.", "Per-job VM reset is pending.", "End-to-end Rust scan and SARIF visibility are not yet confirmed on the self-hosted runner."]
}
```
