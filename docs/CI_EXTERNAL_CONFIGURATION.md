# External CI configuration for issues 15-18

Repository YAML is prepared locally. CI EXECUTION BLOCKED: COMMIT NOT PRESENT ON REMOTE.
No push or repository-setting mutation is authorized or performed.

## Read-only inspection, 2026-09-08

- gh api repos/socir9/OrbitChat/actions/runners: total_count 0.
- gh api repos/socir9/OrbitChat/branches/integration: protected false; checks empty.
- gh api repos/socir9/OrbitChat/rulesets: HTTP 403, upgrade to GitHub Pro or make this repository public.
- Actual local Docker render-node passthrough request for /dev/dri/renderD128 failed: no such file or directory.
These are external blockers, not successful workflow runs.

## Administrator checklist after an explicitly authorized push

1. Register a trusted ephemeral Windows x64 runner with Node support and a working Docker Linux engine. Set repository variable ORBITCHAT_WINDOWS_VISUAL_RUNNER to the JSON label array matching that runner, for example ["self-hosted","Windows","X64","orbitchat-visual-ephemeral"]. Both Windows visual and Windows media jobs require it. Do not route untrusted fork pull requests to a persistent privileged runner. Destroy the runner and its Docker data after every job.
2. Enable GitHub Actions and read-only contents/actions token access for evidence aggregation; allow the pinned official checkout, setup-node, upload-artifact and download-artifact actions. Normal builds require no signing secret.
3. Run the Client workflow for the pushed source. Confirm Windows and Linux producer jobs, independent machine-evidence jobs and all three aggregate checks finish. Inspect platform artifacts and verified evidence JSON. Local fixture tests do not satisfy this step.
4. Obtain a repository plan/visibility that supports enforced branch protection/rulesets, then protect integration and the release branch. Require the exact job check names "Windows required", "Linux required", and "Both platforms release readiness". Require the PR test-evidence format check (workflow "Test evidence structure", job "evidence-format"; confirm its emitted check-run name on the first real run). Require up-to-date branches, prevent bypass/direct pushes, and review changes to workflows, evidence policies and verifier code. Verify settings read-only afterward. No YAML file performs this configuration.
5. Release/promotion must use the same successfully checked SHA and both platforms' package artifacts. A green job from another SHA/platform does not qualify. There is no automatic release publication in Client YAML.
6. Optional signed Windows workflow_dispatch requires WIN_CSC_LINK and WIN_CSC_KEY_PASSWORD in an appropriately restricted environment/repository. Verify actual Authenticode output; unsigned validation is explicitly labeled.
7. To close GPU coverage, register a separate trusted ephemeral Linux x64 GPU runner with a working /dev/dri/renderD* render node. Set ORBITCHAT_LINUX_GPU_RUNNER to its JSON label array and ORBITCHAT_GPU_DEVICE to that exact node. Dispatch Client with gpu=true. "Linux GPU packaged rendering and media" must succeed and upload linux-x64-gpu-<SHA>; the release readiness aggregate requires success when requested. Runtime assertions reject disabled GPU, software renderer strings, or non-enabled GPU compositing/WebGL. Software-only local execution cannot satisfy this requirement.

## Evidence trust boundary

PR text is always SELF-REPORTED. Required platform machine gates read artifacts from the current Actions run and verify run, attempt, SHA, repository, job success, native platform, exact command policy and output-artifact identity through the GitHub API. They do not parse PR Markdown. Protected workflows/review and trusted ephemeral runners remain necessary: arbitrary malicious changes to the test code or a compromised runner cannot be authenticated as honest behavior merely by a signed-in Actions identity.

No issue is COMPLETE until the relevant actual runs and enforcement above are verified.
