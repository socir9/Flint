# Playback startup and update preparation

Scope approved in the diagnostic continuation; local validation only, after each
completed point. No backend or production service changes.

1. Make attachment playback use the saved output device. Distinguish a requested
   transition from confirmed native clock progress; expose bounded startup/stall
   failures and privacy-safe diagnostics. Preserve transport revision, account,
   cancellation and whole-body attachment verification fences. Validate the actual
   reported MP4 locally (H.264 + AAC + WVTT), with headless Slint and synthetic
   output, plus stalled/failed native pipeline cases. No physical devices.
2. Avoid reopening completed/rolled-back historical update archives; reconcile
   current install metadata once without adjacent duplicate hashing. Preserve
   validation of pending transactions, independent helper trust boundaries and
   rollback. Validate recovery, tamper rejection and local upgrade paths.
3. Review the combined changes, run applicable local Windows/Linux checks and
   record exact process results. GitHub Actions is not a validation source.

The reported hardware stall has not been reproduced with a physical output. The
confirmed defects are optimistic UI state and ignoring the saved output choice.
The earlier Windows/Arch timing fixture used artificial sleeps and is not a
controlled operating-system performance comparison. Do not claim otherwise.

Deferred from this bounded patch: streaming/Range contracts, delta updates,
rewriting platform signature authority and merging license notices. Each needs
separate compatibility/security evidence; none is required to remove redundant
historical recovery work.
