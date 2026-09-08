# Platform validation and local reproduction

Arch pacman and native Wayland: see [the standalone Arch guide](docs/ARCH_LINUX.md).
The Arch job is independent of AppImage/deb and is required by the Linux gate.

## Evidence and status

Shared report format: ../CONTRIBUTING.md. Wrap commands with `node ../.github/scripts/test-evidence.mjs run artifacts/evidence/<name>.json -- <executable> <args>` from client. Results derive from process exit code; GitHub identity is present only during actual Actions runs. PR Markdown validation checks structure only.

The Client workflow exposes independent Windows required and Linux required jobs, then Both platforms release readiness. Each gate requires all its dependencies to be successful: failure, cancellation or skip is not success. No cross-platform fail-fast matrix is used. Repository administrators must separately configure these as required branch-protection checks; YAML does not change branch protection. Jobs have only read access to repository content.

## Windows

Use Node 22.23.1 and the lockfile. From client:

```powershell
npm ci --no-audit --no-fund
npm run contracts:install
npm run test:release
npm run test:packaging
npm run test:e2e:electron
npm run dist:win
pwsh -NoProfile -File scripts/windows-installer-smoke.ps1
```

For Electron tests set CI=1, ELECTRON_TEST_MODE=1 and PLAYWRIGHT_HTML_OPEN=never. The installer test silently installs to a unique temporary per-user directory, launches the installed executable hidden, waits for application readiness, verifies packaged/security state, and silently uninstalls. No real notifications, camera, microphone or desktop capture are used. Unsigned test builds do not establish release signing readiness.

Real two-account visual/media tests also require Docker Desktop's Linux engine. From the repository root:

```powershell
$env:ORBITCHAT_VISUAL_PLATFORM='win32'
node client/scripts/run-visual-stack.mjs
```

Windows visual/media runs on ordinary windows-2022 with Python3.12 and pinned uv tooling. The shared launcher starts real PostgreSQL18.4, Redis8.10.1 (community Windows build, test-only), MinIO and LiveKit1.13.3 plus the real API and TLS proxy as hidden native processes bound to loopback. Versions and SHA256 digests are in scripts/windows-service-dependencies.json. Downloads are verified before extraction; run-specific data and only owned child PIDs are cleaned up. Linux Docker is not required for this Windows path; the former ORBITCHAT_WINDOWS_VISUAL_RUNNER override is retired.

## Linux

Docker Engine/Compose with !override support and Python 3 on the orchestration host are required. From repository root:

```sh
ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs
```

On Windows orchestration hosts set the same variable using PowerShell. This launches native Linux Electron inside containers, not WSLg or jsdom. The versioned graphical-e2e target in client/Dockerfile.e2e adds Xvfb/X11 1920x1080x24, Openbox, a session D-Bus, PulseAudio null output and remapped microphone, fonts and media/runtime libraries. Wayland and WSLg were not tested. Chromium fake video/audio avoid physical devices; screen selection, permission and capture use only the isolated X11 display. The default software profile disables GPU only for the test process; production defaults remain intact.

Lifecycle: unique project/account namespace → image/build → service health checks → packaged X11 input smoke → production two-account test → capture evidence → Compose down with volumes → sanitized public export → raw evidence/profile deletion. SIGINT/SIGTERM terminate active work and enter finally cleanup. A force-killed machine still needs its ephemeral-runner reset; no cleanup handler can survive power loss. There are no host display/audio/device or Docker-socket mounts in ordinary test containers.

Packaged input smoke does not enable remote debugging. X11 locates the owned application window, maps it inside the virtual display, focuses/resizes it, sends keyboard/mouse events and captures a screenshot. The actual production renderer's two-account suite uses semantic Playwright selectors and verifies decoded camera and remote screen-share frames. A separate synthetic adapter Electron regression remains distinct from these real-backend tests.

## GPU profile

Ordinary CI uses software fallback and reports the GPU-specific test SKIPPED. To explicitly supply a GPU on a suitable Linux Docker host:

```sh
ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_GPU_DEVICE=/dev/dri/renderD128 node client/scripts/run-visual-stack.mjs
```

Only a render-node path matching /dev/dri/renderD<number> is accepted. Device permissions must allow the container's unprivileged user to open it; configure the runner accordingly. A device/vendor name or available GPU feature is not proof of hardware encoding. Media diagnostics retain supported, preferred and negotiated codecs and unknown hardware confirmation. GPU passthrough is not claimed tested without an actual run.

## Packaging on Linux

From client, on an ephemeral Linux machine with runtime dependencies:

```sh
npm ci --no-audit --no-fund
npm run contracts:install
npm run dist:linux
```

The Linux package job extracts the actual AppImage and launches its packaged executable under D-Bus/Xvfb, then installs the actual deb, launches /opt/OrbitChat/orbitchat, checks desktop/package metadata and removes the package. These package tests are separate from generating an unpacked directory. Existing sandbox checks reject unconditional --no-sandbox desktop launchers.

## Artifact policy

Only client/artifacts/visual-stack/<run>/public is eligible for upload. Expected/actual/diff PNGs, per-account videos, sanitized traces/logs and system/media diagnostics are retained. Profiles, cookies, arbitrary network bodies, raw sources, compose configuration and credentials are excluded. The exporter removes raw input after successful export; sanitizer tests cover secrets in traces and profiles. Avoid uploading the generic artifacts parent or the Playwright HTML report, which may embed unfiltered data. Retention is 14 days. Package binaries and checksum/signing reports have separate platform/architecture/SHA names.

Contract generation uses scripts/contract-generator/package-lock.json with openapi-typescript 7.13.0 and its compatible TypeScript 5 dependency, separately from application TypeScript 6. No peer-dependency bypass or platform-specific shell interpolation is needed.

## Verified regression and microphone probes

Set ORBITCHAT_VISUAL_NEGATIVE=1 when invoking the existing stack command to enable
the negative meta-test. In each project it hides the profile dialog through CSSOM,
requires the unchanged baseline comparison to reject the pixels, restores the same
property, and requires the normal comparison to pass. It neither changes CSP nor
updates approved baselines/tolerances. The result is negative-visual-evidence.json;
expected/actual/diff images remain available.

The same production two-account test supplies a deterministic 48 kHz mono PCM WAV
to Chromium's fake microphone. It observes real RTCPeerConnection inbound audio:
packets, bytes, non-concealed received samples and cumulative energy must increase
at the remote client. It checks remote mute state/removal of the playback element,
then requires audio flow after unmute. microphone-evidence.json records the actual
before/after counters. This does not assert zero RTP/DTX packets during mute or use
physical host audio devices.

Packaged Linux software smoke applies --disable-gpu to the actual ASAR executable
and checks runtime GPU diagnostics. The explicit GPU job must report enabled GPU
compositing/WebGL and a nonsoftware renderer; software fallback fails that job.
Actual GPU execution remains blocked on this verification host by the missing
render node. A passing fixture is not a GPU execution result.

After npm run dist:linux, run sh scripts/linux-package-smoke.sh on an ephemeral
Linux runner with sudo, D-Bus and Xvfb. It extracts and starts the AppImage, installs
and starts the deb, and removes the deb with absence checks. Keep this script LF,
as required by .gitattributes; the workflow contract tests reject CRLF.

The integration evidence is in [the tracked integration report](../docs/coordination/integration-issues-15-18.md). Independent
GitHub execution and required-check enforcement remain external prerequisites.

Local GPU execution: use ORBITCHAT_RENDER_PROFILE=gpu. On Windows the native Electron test verifies hardware WebGL/compositing and an actual rendered pixel. On Linux use an explicit /dev/dri/renderD* node, or /dev/dxg on WSL with its GPU libraries. The /dev/dxg path mounts only /usr/lib/wsl/lib and /usr/lib/wsl/drivers read-only and uses Mesa D3D12 on isolated Xvfb; it does not mount host display/audio sockets. Both paths fail on software renderers. GPU is not a mandatory PR job unless explicitly requested.
