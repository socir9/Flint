# PR #121 local Release performance

Status: C1 measurement driver verified; Release measurements NOT RUN yet.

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
      "command": "measure-native.py --seconds 10 --repetitions 3 with Release native binary and owned backend",
      "environment": "Local Windows or owned Arch Docker",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - Release build and measurements pending",
      "reason": "Only debug smoke verification has executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "measure-native.py --seconds 10 --repetitions 3 with Release native binary and owned backend",
      "environment": "Local Windows or owned Arch Docker",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - Release build and measurements pending",
      "reason": "Only debug smoke verification has executed."
    }
  ],
  "limitations": [
    "Release measurements and packages remain pending.",
    "No physical devices, host desktop, GPU measurements or hosted CI validation.",
    "No cross-runtime performance claim is supported."
  ]
}
```
