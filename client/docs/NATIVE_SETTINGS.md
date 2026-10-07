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
