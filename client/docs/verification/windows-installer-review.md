# Windows installer independent review

An independent read-only reviewer inspected the installer, signing boundary,
native lifecycle and installed updater harness on 2026-10-06. The final reread
reported zero remaining Critical or Important source findings. This is static
review of the implementation, separate from executable acceptance.

The last bounded reread also confirmed lock-quiescence waiting after uninstall,
source-drift validation before executable export, and explicit `/DIR` for a fresh
per-user acceptance root. A root-level legacy executable now blocks setup even
when a valid nested native marker already exists: that marker cannot prove a
legacy uninstaller has relinquished ownership of the shared parent. The final
clean-source negative must include this valid-marker coexistence case.

The following findings were corrected and confirmed by the reviewer:

- Native uninstall cleanup now runs after confirmation, in `usUninstall`.
  Exceptions propagate before Inno removes its own files/registration. Ordering
  was checked against the pinned [Inno 6.2.2 source](https://github.com/jrsoftware/issrc/blob/is-6_2_2/Projects/Uninstall.pas#L609-L655).
- Both retained `.installer-previous` and `.installer-failed` namespaces block
  another setup before runtime shutdown or rename.
- ZIP inspection and the payload receipt hash share one immutable byte snapshot.
  A regression replaces the path after snapshot and checks the original payload.
- Installed acceptance refuses existing stable HKCU registration and shortcuts.
  A custom `/DIR` does not isolate the per-user AppId or Start Menu namespace.
- Owned-process cleanup uses the actual runtime path and its parent journals.
- Case success is recorded after profile/shortcut/uninstaller checks and complete
  runtime, registry and shortcut removal.
- The explicit Ghostdrive loopback transport permits only PrivateSelfSigned.
  Production, Development and Fixture profiles reject it. Normal startup does
  not enable it; TLS/SNI, public trust, Ed25519 and artifact validation remain active.
- Standalone installer logs use the existing runtime diagnostic sanitizer.

Acceptance must still be measured by local child process exits. Authority checks
of unsigned/tampered Setup files are verification tests, not execution of those
untrusted installers. A rejected Python caller proves foreign caller rejection,
without asserting Python's certificate state. Interactive cancellation, extraction
failure recovery, missing trust on another Windows profile and a genuine N+1-added
payload filename must not be described as executed unless supported by evidence.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"manual","area":"client","command":"Independent git diff/source inspection and final reread of installer, signer, native lifecycle and installed acceptance; pinned Inno 6.2.2 event-order source inspection","environment":"Local Windows PowerShell; reviewer performed no mutations or execution","result":"PASS","source":"self-reported","artifact":"This tracked review record","reason":"Zero remaining Critical or Important source findings; implementation findings corrected and reread."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"NOT RUN by reviewer — actual installer/update acceptance","environment":"Read-only review","result":"NOT RUN","source":"self-reported","artifact":"Separate lifecycle evidence required","reason":"Static review does not execute or authenticate tests."},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN by reviewer — native regression","environment":"Read-only Windows review","result":"NOT RUN","source":"self-reported","artifact":"Separate local Arch evidence required","reason":"Reviewer scope excluded builds/tests."}
  ],
  "limitations": ["Review covered changing development source; final frozen source and local acceptance must be recorded separately.","No hosted CI used for validation; production server/feed were untouched."]
}
```
