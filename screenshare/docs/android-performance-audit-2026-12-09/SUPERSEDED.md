# Superseded by the Kotlin/Compose audit

The reports in this directory describe the **old Slint-based Android client** and were produced on
`release/flint-0.2.30` (head `baefca3`). They are preserved as historical evidence.

The current work is the audit of the **new Kotlin/Compose client** on the current
`origin/integration` base: `screenshare/docs/android-kotlin-audit-2026-12-10/`.

- The old branch is archived in `I:\OrbitChat-cache\archives\flint-release-0.2.30-20261209.bundle`
  (refs `refs/archive/release-flint-0.2.30-20261209` and `refs/archive/stash-ac98415-20261209`;
  restore: `git bundle verify <bundle>` then `git fetch <bundle> refs/archive/...:refs/archive/...`).
- The `BACKLOG_P2_P3.md` items here are superseded by the new findings matrix.
- Shared-module fixes from this branch that still apply were re-verified and ported; see the
  "Shared-module ports" table in the new matrix.
