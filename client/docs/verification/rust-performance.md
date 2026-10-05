# PR #121 local Release performance

Status: 27/27 Release workloads PASS on Windows and 27/27 on local Arch/Docker. Raw samples and build identities are retained.

## Method

The same native executable and 1280x800 offscreen Slint software view run nine
scenarios: new-process cold start, idle, active chat, 512-message history, private
image preview, native audio/video playback and bidirectional voice/video calls.
Authenticated scenarios use owned backend accounts, real HTTP/WebSocket and
private MinIO uploads. GStreamer uses synthetic inputs/fake output; RTC reuses the
production Call/Publisher implementations with dummy ADM. The remote RTC peer
runs in a separate native process and is excluded from the measured primary PID.
The helper process lives only in the owned benchmark and exits on its parent pipe
closing. No host microphone, camera, output, screen, compositor, tray or toast is used.

RAM/CPU are sampled every 100 ms during a marked measurement interval. UI rendering
occurs only when Slint requests redraw, with a 33 ms polling ceiling. Setup and
post-interval delivery/cleanup are outside the CPU/RAM interval. First-frame time
is measured externally from process creation; cold means a fresh process, not a
flushed OS/filesystem cache. Services, secondary RTC peer and Docker/VM overhead
are excluded. The active-chat stimulus API client shares the primary process;
its request overhead is therefore included. Short synthetic clips replay at EOF.

Windows records working set, peak working set and private commit through
[PROCESS_MEMORY_COUNTERS_EX](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex).
Linux records RSS, PSS, private resident pages and swap through
[/proc/PID/smaps_rollup](https://www.kernel.org/doc/html/v5.8/filesystems/proc.html).
Private commit and private resident/PSS are different metrics, not interchangeable
RAM totals. CPU is normalized to one logical CPU; 100% means one fully used CPU.
GPU utilization is not applicable to this software-rendering workload; hardware
encoding and physical GPU support are not inferred.

Each run preserves raw samples, achieved workload counters, process exit status,
startup time, binary SHA256, build profile, viewport, platform/CPU and container
limits. Release comparisons require `optimized=true`; debug is accepted only with
an explicit smoke flag and is labelled `debug-smoke`. No Electron baseline or claim
that Rust is faster/lighter is provided by this Windows/Arch comparison.

## C1 driver validation

Windows and Arch pass all nine 2-second debug smoke scenarios. Initial Windows
active-chat validation raced the last asynchronous WS delivery; the driver now
ends sampling, drains the final UI update and then asserts all sent messages are
visible. No API/realtime implementation change was needed. Initial compile errors
were error-type conversions in the new harness. Failed logs are retained.

Windows video-call smoke received 120480 nonzero PCM samples and 58 distinct
native decoded frames. Both OSes use actual changing frames/PCM assertions, not
signalling-only success. These debug values are workload verification, not Release
performance measurements.

## C2 Release observations

Three fresh-process runs per scenario, 10 seconds sampled per run (0.1-second
sampling). The following are medians across each run's median memory sample and
CPU interval. CPU is percentage of one logical CPU. These are the first ten
seconds after the workload is ready, not a claim of long-term steady-state load.

| Scenario       | Windows WS MiB | Windows private commit MiB | Windows CPU % | Arch RSS MiB | Arch PSS MiB | Arch private resident MiB | Arch CPU % |
| -------------- | -------------: | -------------------------: | ------------: | -----------: | -----------: | ------------------------: | ---------: |
| cold-start     |           69.9 |                       31.5 |          18.9 |         56.2 |         54.3 |                      53.3 |        0.0 |
| idle           |           75.6 |                       32.7 |          11.8 |         62.8 |         60.9 |                      59.9 |        0.6 |
| active-chat    |           75.9 |                       33.1 |          19.7 |         62.6 |         60.8 |                      59.7 |        7.0 |
| large-history  |           77.5 |                       34.6 |           0.8 |         64.5 |         62.5 |                      61.4 |        0.6 |
| image-preview  |           85.0 |                       41.2 |          11.5 |         83.6 |         81.6 |                      80.6 |        0.2 |
| audio-playback |           85.9 |                       39.1 |           9.0 |         73.3 |         71.4 |                      70.4 |        3.3 |
| video-playback |          130.5 |                      104.2 |          18.0 |        108.1 |        106.1 |                     105.0 |       13.2 |
| voice-call     |           91.7 |                       39.5 |          13.6 |         78.5 |         62.8 |                      48.9 |        5.8 |
| video-call     |          125.1 |                       72.7 |          33.4 |        114.0 |         95.5 |                      78.8 |       23.8 |

Fresh-process cold-start to first rendered frame: Windows **98.4 ms** median;
Arch **73.7 ms** median. Startup values for every scenario and all raw points are
in each scenario JSON. The fresh-process filesystem cache was not flushed.

Windows host: build 26300, 16 logical CPUs, Rust 1.98/MSVC. Arch: glibc 2.44 on
owned local WSL2/Docker kernel 6.18.33.2, 6 visible logical CPUs, Rust 1.99. These
OS/runtime/CPU-budget differences prevent a causal platform-speed ranking.
GPU utilization is N/A for this software-rendered workload; CPU WGPU correctness
is verified separately, not interpreted as physical GPU performance/support.

- windows: binary SHA256 `f9527a9833664bf4483c0c9c2b9b32a9c549e273e2fc1a86a765a38d8a58b044`, source checkpoint `3c6a28b54d38cc0318e2c98525411f59c43aa24d`.
- arch: binary SHA256 `bff69b39f518620ff855f9730b7d427062e3ad3e564edf9c1828ad2ad1201ce6`, source checkpoint `0495c2997e741ab353d0c76ad1f862359c606784`.

Windows was built at `3c6a28b`; Arch includes the later updater restart-only fix.
That fix is outside the measured benchmark code paths. Both record complete source
input hashes and binary identities. The final validation packages are a separate
post-cleanup checkpoint. No Electron baseline was measured, so these observations
do not establish that Rust is faster/lighter than the former client.

Artifacts: `client/native/artifacts/p9-20261004/c2-release-{windows,arch}/manifest.json`,
per-run scenario JSON/stdout/stderr and derived `c2-release-summary.json`. Only the
primary native PID is included. Every run exited 0 and passed workload assertions;
voice/video require actual remote nonzero PCM and changing decoded frame hashes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_PROFILE=debug ORBITCHAT_NATIVE_VERIFY=benchmark ORBITCHAT_BENCHMARK_SECONDS=2 ORBITCHAT_BENCHMARK_REPETITIONS=1; scripts/verify-windows-api.ps1",
      "environment": "Owned local backend/MinIO/LiveKit; debug native binary; headless software Slint, no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/c1-smoke-windows-drained/manifest.json",
      "reason": "All nine smoke scenarios passed (Windows cold-start/idle are in the preceding c1-smoke-windows manifest); strict Clippy also passed on both OSes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug --benchmark-output artifacts/p9-20261004/c1-smoke-arch --benchmark-seconds 2 --benchmark-repetitions 1",
      "environment": "Owned local backend/MinIO/LiveKit; debug native binary; headless software Slint, no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/c1-arch-smoke.json",
      "reason": "All nine smoke scenarios passed (Windows cold-start/idle are in the preceding c1-smoke-windows manifest); strict Clippy also passed on both OSes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_PROFILE=release ORBITCHAT_NATIVE_VERIFY=benchmark ORBITCHAT_BENCHMARK_SECONDS=10 ORBITCHAT_BENCHMARK_REPETITIONS=3; scripts/verify-windows-api.ps1",
      "environment": "Local Release binary, controlled backend/MinIO/LiveKit, headless software Slint, synthetic media, separate unmeasured RTC peer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/c2-release-windows/manifest.json",
      "reason": "27/27 real workloads exited 0, all raw samples retained, actual PCM/video assertions passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/verify-ci-backend.py --profile release --benchmark-output artifacts/p9-20261004/c2-release-arch --benchmark-seconds 10 --benchmark-repetitions 3",
      "environment": "Local Release binary, controlled backend/MinIO/LiveKit, headless software Slint, synthetic media, separate unmeasured RTC peer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/c2-release-arch/manifest.json",
      "reason": "27/27 real workloads exited 0, all raw samples retained, actual PCM/video assertions passed."
    }
  ],
  "limitations": [
    "Different OS/compiler/CPU budgets; working set/RSS and private commit/PSS are distinct metrics.",
    "No Electron baseline or faster/lighter claim.",
    "No physical GPU/devices/host compositor/tray/toast included; no cache flush.",
    "Final post-cleanup packages/matrices are recorded separately.",
    "No hosted CI validation."
  ]
}
```
