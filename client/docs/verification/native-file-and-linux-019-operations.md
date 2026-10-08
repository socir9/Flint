# Native 0.1.9 diagnostics and transfer behavior

This describes the candidate source. It does not assert deployment to the live
backend or acceptance on the operator's Niri desktop.

## Session storage on Linux

See [Linux desktop services](linux-desktop-services.md). Session-only sign-in
means the local desktop credential store could not persist the session; it does
not mean that the server rejected the sign-in. Account settings now distinguish
missing session bus/provider, locked keyring, missing default collection, rejected
unlock request and other safe categories, and offer **Retry protected storage**.
Tokens never fall back to an unencrypted file. A server restart cannot repair the
desktop's keyring. Actual Niri/provider configuration remains a separate check.

## Logs for a failed call

The client writes bounded JSON events in its profile's `diagnostics/events.jsonl`,
with one rotated `events.previous.jsonl`. Profiles are separated by name and API
endpoint digest. Default platform roots are:

- Windows: `%LOCALAPPDATA%\orbitchat-native\data\profiles\default\<endpoint-digest>\diagnostics`.
- Linux: `${XDG_DATA_HOME:-~/.local/share}/orbitchat-native/profiles/default/<endpoint-digest>/diagnostics`.

Events identify the application version, UTC time, RTC phase, elapsed time and
safe failure category. API failures include HTTP status and a parsed request
correlation UUID when supplied by the server. Backend structured logs use the
same request ID with safe route/error categories. SDK error payloads, passwords,
tokens, message bodies and private filenames are excluded. A missing diagnostic
file means logging could not initialize or the relevant profile has not started;
it is not evidence that no failure occurred.

When diagnosing a call, correlate the UTC interval and request ID. An HTTP token
authorization failure is distinct from a later media transport/ICE failure.
Local synthetic LiveKit tests do not establish reachability of a remote user's
network or prove a particular firewall/NAT cause.

## File size, scan provenance and compression

The client no longer imposes a per-file byte ceiling. The server's default
attachment/voice byte limits and storage quotas are zero (disabled); positive
operator overrides still apply. Empty/unsupported or malformed files, expired
authorization, lack of disk space, provider limits and integrity failures remain
errors. Upload hash/spool and download verification use streaming I/O; preview
cache and decoded-image memory budgets remain bounded independently of file size.

Large files beyond verified scanner capability may be accepted only with the
explicit `allow_unscanned_large_uploads` deployment policy. Recipient cards label
them **Not scanned: file exceeds scanner capacity**. Development/unknown scan
provenance is also visibly unscanned. Scanner outages and unrelated scan errors
remain failures. Avatars require scanning because profile images do not carry a
recipient warning; image decoder resource checks are separate from upload caps.

Uploaded originals are not silently compressed or re-encoded. Voice recordings
are encoded as Ogg/Opus; local thumbnails/previews are derivatives and do not
replace the original. Archive compression used to distribute application updates
does not change attachment contents.

Completion publishes the exact inspected spool under a server-only verified key,
so reuse of an earlier presigned upload cannot overwrite served ready content.
Long downloads release the database session before body streaming. Client file
transfers run separately from playback and call controls; an upload completing
after chat navigation stays in the original account/conversation draft.

## Desktop acceptance boundaries

Wayland support uses the existing display connection and accepts `text/uri-list`
file drops. A file manager offering only a portal-specific MIME format is not yet
supported; Attach file remains available. Native protocol/SCM_RIGHTS and isolated
Secret Service tests are recorded separately from real Niri/hardware acceptance.
No host screen, microphone, camera, speakers, display server or keyring was used
for the local synthetic test matrix.
