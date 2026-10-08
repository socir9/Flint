# Desktop settings

Open the gear in the server rail to enter the full settings page. The left
navigation groups My account, Voice & video, Screen sharing, Connection,
Notifications, Appearance and About & updates. Escape or Back to chat returns
to the conversation without discarding its draft or acknowledging hidden messages.

![Actual headless Slint settings, with synthetic device names](images/native-settings/voice-video.png)

Additional actual renders: [home](images/native-settings/home.png) and
[registration](images/native-settings/register.png). These use synthetic fixtures,
not discovered host devices or user account data.

Preferences are stored per account and profile. Profile text uses the explicit
Save profile button; other controls save automatically. Signing out clears the
account-specific presentation. Settings and nested dialogs block push to talk.

## Voice and video

- Input/output/camera dropdowns enumerate actual GStreamer devices by endpoint
  role. Speaker loopback/monitor sources are excluded from microphone choices. Selection is
  saved after successful device validation/switching. An unplugged or old saved
  SDK device is shown as unavailable; explicitly choose a current device or
  System default. Opening settings only enumerates, never starts capture.
- Input and output sliders adjust application-owned call PCM at 0–100%.
  Attachment playback retains its independent playback-volume slider.
- Microphone check is explicit, local and unavailable during a call/join. Stop,
  navigation, page close, logout and application shutdown cancel it, including
  startup that is still pending. The monitor negotiates output format independently
  from its input meter; quiet speech is displayed on a dBFS scale. Capture waits
  until a pending device selection has been accepted and saved.
- Microphone noise reduction offers Off or Standard. Standard uses the native
  WebRTC noise filter for both call PCM and the local microphone monitor; the
  meter shows the same processed input heard in the monitor. It reduces steady
  background noise and can soften music. Changes apply while the call/test is
  running without opening a muted input. Off removes noise filtering; call echo
  cancellation remains active. Old profiles retain their existing Standard call
  setting, and the account/profile preference saves automatically.
- Call audio bitrate (Opus) is available directly in Voice & video as well as
  Screen sharing and Connection. The shared 16/32/64/96/128/192 kbps choice is
  saved automatically and takes effect when next joining a call. The local
  microphone check is PCM monitoring, not an encoded network quality preview.
- Camera quality selects actual 360p, 720p or 1080p capture at 30 fps. Changes
  apply the next time the camera is enabled.
- Push to talk uses a physical key with optional Ctrl/Shift/Alt/Win modifiers.
  It requires application focus; typing, settings, dialogs and focus loss release it.

## Screen sharing and connection

Screen profiles are 720p/15 fps, 1080p/30 fps and 1080p/60 fps. They apply real
outgoing scaling, frame pacing and encoder bitrate caps to the next share.
The preferred display/window source changes the picker; it never bypasses
per-share selection. Wayland retains the system consent portal.

Screen video bandwidth can use Auto or a manual maximum of 250–50000 kbps. A
manual limit sends one stream so additional simulcast layers cannot exceed the
requested aggregate cap. Congestion can reduce actual bandwidth further.

Opus quality offers 16/32/64/96/128/192 kbps for call microphone audio, including
during screen sharing. It does not add desktop audio capture.
Preferred video codecs are VP8, H.264, VP9, AV1 and H.265/HEVC;
the UI reports native encoder availability and the runtime rejects unsupported
choices. Preferences are retained if a codec is unavailable on another device;
no silent codec substitution is promised. Actual encoder initialization and SFU
compatibility are verified separately from capability advertisement. These
publication options apply on the next publication. Incoming low/medium/high
quality requests the corresponding available simulcast layer immediately.

Live connection quality starts unknown and follows the local participant's
LiveKit quality events. It is not a fabricated ping or a hardware benchmark.

## Registration

Registration displays the minimum 12-character password rule and prohibition
on including the username. Invalid local values are explained before submission;
known backend validation codes become fixed actionable messages. Passwords and
arbitrary server error text are not echoed into diagnostics.

## Validation boundary

Implementation previews use the actual headless Slint renderer. Code tests are
run only in the final validation phase, as requested by the operator. Hardware
device interoperability, acoustic echo cancellation and a real Wayland portal
require later human/device acceptance; synthetic execution cannot prove them.
Both local Windows installations were removed with their registered uninstallers.
This change does not automatically reinstall an app or publish a new live release.


## Conversation and attachment controls (0.1.4)

The conversation toolbar has compact Call/Search/Pins/Members actions. Voice calls
use an in-chat panel with real participant/microphone/speaking state, camera or
shared video, a local preview, device controls and Leave. Ringing is distinct
from connection failure. Failed accepted direct calls support an explicit retry;
an older call/account failure cannot reset a newer call attempt.

Consecutive messages from one author share a header for at most five minutes
from the first message in the group. Replies, deleted/system rows, author changes
and reverse timestamps start a new group. Message actions open a compact menu
near their trigger; profile/friend editors retain the separate form dialog.

Audio/video attachments show a player card before activation. Video posters are
decoded from actual protected file bytes with a silent fake audio sink; the
account-scoped cache and decode/download bounds apply. Play starts one native
player directly in that card, with pause, seek, volume and stop. It does not open
a modal or another window. Failed poster loads do not start playback or retry
on every redraw. Image previews support wheel zoom,
drag pan, double-click and keyboard-accessible +/-/Fit buttons. Opening another
scope/account closes the inline preview. Receiving a message does not start media.

## One-action update flow (0.1.5)

Check for updates remains check-only. Update and restart explicitly authorizes
download, signature/hash verification, installation preparation and a controlled
restart in one flow. It also works for already-downloaded/prepared packages.
Background checks and downloads do not authorize installation/restart. Active
calls, microphone tests, recordings, uploads, playback or unsent text/attachments
block the action. New work, cancellation or failure revokes the pending intent;
a new explicit click is needed after work ends. The helper still performs fresh
metadata validation, the final UI readiness handshake and startup rollback.

## Media layout and loading (0.1.6)

Video uses its natural aspect ratio inside bounded card dimensions, with central
Play and playback controls over the lower edge. Audio uses an 80 px transport
strip. Loading keeps an existing poster visible and displays actual received
bytes/total (indeterminate if the total is unavailable).

Two preview workers and a separate foreground transfer slot keep a selected
attachment from waiting behind unrelated posters. Poster and Play share a single
in-flight authenticated body transfer. Completed bodies may be retained briefly
in account/view-scoped memory (128 MiB/8 entries, 100 MiB/file, 60 s lifetime),
with metadata reauthorization and size/SHA256 checks before reuse. Navigation,
logout and account changes invalidate pending data; cache reuse cannot bypass
permission failures. This is client buffering, not a server Range-streaming API.

Native drag-and-drop uses the same scoped upload operation as the file picker.
It accepts only the server's existing PNG/JPEG/GIF, PDF/text, Ogg/WAV/MP3, MP4/WebM
formats and matching extensions. It cannot upload from sign-in/settings/dialogs
or bypass private attachment access, MIME inspection or server permissions.

A Linux keyring warning describes a session-only login; it is separate from
operation errors and does not mean friends/uploads are broken. Persistent login
still requires an available/unlocked system Secret Service keyring. No plaintext
secret fallback was introduced.

Profile-local `diagnostics/events.jsonl` records bounded, data-free technical
categories and Rust panic source locations. It does not record credentials,
message contents, attachment names, SDK error payloads, backtraces or memory dumps.
Native access violations and the reported 0.1.3 Windows crash are not inferred to
be fixed merely because diagnostics and source regressions exist.

## Media responsiveness (0.1.7)

Transport buttons activate on their first pointer click and retain normal
keyboard/accessibility actions. Play/Pause shows the last accepted intent while
the engine changes state; scoped revisions reject stale confirmations/errors.
Actual engine position/readiness is still authoritative. Conversation scrolling
tracks its real position, including wheel gestures over scrollbars; content
growth keeps a reader in history and only follows the tail when near it.

Paused video preroll now delivers a first frame before Play. Posters use that
preroll with fake audio, without starting clocks. File staging and native decoder
initialization execute on a blocking worker. The client still authorizes and
verifies the complete body before passing it to a decoder; no partial-body
integrity bypass or backend streaming contract was introduced.
