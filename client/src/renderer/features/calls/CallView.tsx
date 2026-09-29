import {
  Camera,
  CameraOff,
  Headphones,
  Maximize2,
  Mic,
  MicOff,
  MonitorUp,
  PhoneOff,
  Settings2,
  Volume2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import type { ScreenSourceSummary } from "../../../shared/ipc";
import { Avatar } from "../../components/Avatar";
import { Dialog } from "../../components/Dialog";
import { MediaDiagnosticsPanel } from "../settings/MediaDiagnosticsPanel";
import type {
  CallResourceType,
  CallSnapshot,
  Channel,
  PushToTalkShortcut,
} from "../../domain/models";
import { useServices } from "../../services/context";
import { attachPushToTalkListeners, formatPushToTalkShortcut } from "./push-to-talk";
import { defaultMicrophoneProcessing } from "../../services/livekit/microphone-processing";

function SourcePreview({ source }: { source: ScreenSourceSummary }) {
  if (source.thumbnailDataUrl) return <img alt="" src={source.thumbnailDataUrl} />;
  if (source.name.toLowerCase().includes("color"))
    return (
      <span
        className="synthetic-color-bars"
        aria-label="Synthetic red, green, blue, white, black, gray, and gradient test source"
        role="img"
      />
    );
  return (
    <span className="source-placeholder">
      <MonitorUp />
    </span>
  );
}

function ScreenSourceDialog({ onClose }: { onClose: () => void }) {
  const services = useServices();
  const [sources, setSources] = useState<ScreenSourceSummary[]>([]);
  const [selected, setSelected] = useState<string>("");
  const [audio, setAudio] = useState(false);
  const [quality, setQuality] = useState<"balanced" | "detail" | "motion">("balanced");
  const [frameRate, setFrameRate] = useState<15 | 30 | 60>(30);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    void services.platform
      .listScreenSources({ thumbnailWidth: 320, thumbnailHeight: 180 })
      .then((items) => {
        if (!active) return;
        setSources(items);
        setSelected(items[0]?.id ?? "");
        setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [services]);

  const source = sources.find((item) => item.id === selected);
  const audioAvailable = source?.systemAudio === "available";

  async function share() {
    if (!source) return;
    await services.calls.startScreenShare({
      sourceId: source.id,
      sourceName: source.name,
      systemAudioRequested: audio,
      systemAudioAvailable: audioAvailable,
      quality,
      frameRate,
    });
    onClose();
  }

  return (
    <Dialog
      title="Share a screen or window"
      description="Choose exactly what other participants will receive."
      onClose={onClose}
    >
      {loading ? (
        <p role="status">Finding shareable sources…</p>
      ) : sources.length === 0 ? (
        <div className="empty-state empty-state--compact">
          <MonitorUp />
          <h3>No sources available</h3>
          <p>Your desktop session did not provide any screens or windows.</p>
        </div>
      ) : (
        <div className="source-grid" role="radiogroup" aria-label="Screen sources">
          {sources.map((item) => (
            <button
              aria-checked={selected === item.id}
              className={selected === item.id ? "is-selected" : ""}
              key={item.id}
              onClick={() => {
                setSelected(item.id);
                if (item.systemAudio !== "available") setAudio(false);
              }}
              role="radio"
              type="button"
            >
              <SourcePreview source={item} />
              <span>{item.name}</span>
              <small>{item.kind === "screen" ? "Entire monitor" : "Application window"}</small>
            </button>
          ))}
        </div>
      )}
      {source && (
        <div className="share-options">
          <label>
            <input
              checked={audio}
              disabled={!audioAvailable}
              onChange={(event) => setAudio(event.currentTarget.checked)}
              type="checkbox"
            />
            Share system audio
          </label>
          {!audioAvailable && (
            <p className="capability-note">
              System audio is unavailable for this source on the current platform. Video sharing
              will still work.
            </p>
          )}
          <div className="share-options__row">
            <label className="form-field">
              Quality
              <select
                onChange={(event) => setQuality(event.currentTarget.value as typeof quality)}
                value={quality}
              >
                <option value="balanced">Balanced</option>
                <option value="detail">Sharper text</option>
                <option value="motion">Smoother motion</option>
              </select>
            </label>
            <label className="form-field">
              Frame rate
              <select
                onChange={(event) =>
                  setFrameRate(Number(event.currentTarget.value) as typeof frameRate)
                }
                value={frameRate}
              >
                <option value="15">15 fps</option>
                <option value="30">30 fps</option>
                <option value="60">60 fps</option>
              </select>
            </label>
          </div>
        </div>
      )}
      <div className="dialog-actions">
        <button className="button button--quiet" onClick={onClose} type="button">
          Cancel
        </button>
        <button
          className="button button--primary"
          disabled={!source}
          onClick={() => void share()}
          type="button"
        >
          <MonitorUp size={17} />
          Start sharing
        </button>
      </div>
    </Dialog>
  );
}

function DeviceDialog({ onClose }: { onClose: () => void }) {
  const services = useServices();
  const [devices, setDevices] = useState<
    Awaited<ReturnType<typeof services.mediaDevices.listDevices>>
  >([]);
  const [snapshot, setSnapshot] = useState(() => services.calls.getSnapshot());
  const [outputSupported, setOutputSupported] = useState(
    () => services.mediaDevices.supportsOutputSelection?.() ?? false,
  );
  useEffect(() => {
    let active = true;
    const update = () => {
      void services.mediaDevices
        .listDevices()
        .then((items) => {
          if (active) setDevices(items);
        })
        .catch(() => {
          if (active) setDevices([]);
        });
      if (active) setOutputSupported(services.mediaDevices.supportsOutputSelection?.() ?? false);
    };
    update();
    void services.calls.refreshDevices?.();
    const unsubscribeDevices = services.mediaDevices.onDevicesChanged?.(update);
    const unsubscribeCall = services.calls.subscribe(setSnapshot);
    return () => {
      active = false;
      unsubscribeDevices?.();
      unsubscribeCall();
    };
  }, [services.calls, services.mediaDevices]);
  const fields = [
    ["audioinput", "Microphone", snapshot.selectedDevices.microphoneId],
    ["audiooutput", "Output", snapshot.selectedDevices.speakerId],
    ["videoinput", "Camera", snapshot.selectedDevices.cameraId],
  ] as const;
  const processing = snapshot.microphoneProcessing ?? defaultMicrophoneProcessing;
  const level = snapshot.inputLevel ?? 0;
  const available = snapshot.inputAvailable === true;
  return (
    <Dialog title="Call devices" description="Changes apply to the current room." onClose={onClose}>
      <div className="device-settings">
        {fields.map(([kind, label, value]) => (
          <label className="form-field" key={kind}>
            {label}
            <select
              disabled={
                (kind === "audiooutput" && !outputSupported) ||
                !devices.some((device) => device.kind === kind)
              }
              value={kind === "audiooutput" && !outputSupported ? "" : (value ?? "")}
              onChange={(event) =>
                void services.calls.selectDevice(kind, event.currentTarget.value)
              }
            >
              <option value="" disabled>
                {kind === "audiooutput" && !outputSupported
                  ? "Output selection unavailable"
                  : "System default"}
              </option>
              {devices
                .filter((device) => device.kind === kind)
                .map((device) => (
                  <option key={device.id} value={device.id}>
                    {device.label}
                  </option>
                ))}
            </select>
            {snapshot.preferredDevices?.[
              kind === "audioinput"
                ? "microphoneId"
                : kind === "audiooutput"
                  ? "speakerId"
                  : "cameraId"
            ] !== undefined &&
              snapshot.preferredDevices?.[
                kind === "audioinput"
                  ? "microphoneId"
                  : kind === "audiooutput"
                    ? "speakerId"
                    : "cameraId"
              ] !== value &&
              (kind !== "audiooutput" || outputSupported) && (
                <small>Preferred device unavailable; using an available device.</small>
              )}
          </label>
        ))}
        <div className="input-test">
          <span>Microphone level</span>
          <span
            className="input-meter"
            role="meter"
            aria-label="Microphone input level"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={available ? Math.round(level * 100) : 0}
            aria-valuetext={available ? `${Math.round(level * 100)} percent` : "Unavailable"}
          >
            <i style={{ width: `${Math.round(level * 100)}%` }} />
          </span>
          <small role="status">
            {available
              ? level > 0
                ? `Input level ${Math.round(level * 100)} percent`
                : "No input signal"
              : "Meter unavailable"}
          </small>
        </div>
        {(["noiseSuppression", "echoCancellation"] as const).map((key) => (
          <label className="toggle-row" key={key}>
            <span>
              <strong>
                {key === "noiseSuppression" ? "Noise suppression" : "Echo cancellation"}
              </strong>
              <small>
                {snapshot.processingSupport?.[key]
                  ? "Microphone processing"
                  : "Unavailable on this microphone"}
              </small>
            </span>
            <input
              type="checkbox"
              aria-label={key === "noiseSuppression" ? "Noise suppression" : "Echo cancellation"}
              checked={
                snapshot.processingSupport?.[key] === true &&
                processing[key] &&
                snapshot.processingApplied?.[key] === true
              }
              disabled={snapshot.processingSupport?.[key] !== true}
              onChange={(event) =>
                void services.calls.setMicrophoneProcessing?.({
                  [key]: event.currentTarget.checked,
                })
              }
            />
            <i aria-hidden="true" />
          </label>
        ))}
        <label className="form-field">
          Sensitivity mode
          <select
            value={processing.sensitivityMode}
            onChange={(event) =>
              void services.calls.setMicrophoneProcessing?.({
                sensitivityMode: event.currentTarget.value === "manual" ? "manual" : "automatic",
              })
            }
          >
            <option value="automatic">Automatic</option>
            <option value="manual">Manual</option>
          </select>
        </label>
        {processing.sensitivityMode === "manual" && (
          <label className="range-setting">
            <span>
              <Mic size={16} />
              <span>
                <strong>Activation threshold</strong>
                <small>{Math.round(processing.threshold * 100)}% input level</small>
              </span>
            </span>
            <input
              type="range"
              min="1"
              max="50"
              step="1"
              value={Math.round(processing.threshold * 100)}
              aria-valuetext={`${Math.round(processing.threshold * 100)} percent input level`}
              onChange={(event) =>
                void services.calls.setMicrophoneProcessing?.({
                  threshold: Number(event.currentTarget.value) / 100,
                })
              }
            />
          </label>
        )}
        <p role="status">
          {!available
            ? "Activation unavailable"
            : !snapshot.microphoneEnabled
              ? "Microphone muted"
              : snapshot.gateActive
                ? "Transmission active"
                : "Transmission inactive"}
        </p>
      </div>
      <MediaDiagnosticsPanel />
      <div className="dialog-actions">
        <button className="button button--primary" onClick={onClose} type="button">
          Done
        </button>
      </div>
    </Dialog>
  );
}

// Live call tracks do not carry client-side caption files; captions require a server transcript.
/* eslint-disable jsx-a11y/media-has-caption */
function AttachedTrack({
  participantId,
  source,
  muted = false,
}: {
  participantId: string;
  source: "microphone" | "camera" | "screen-share";
  muted?: boolean;
}) {
  const services = useServices();
  const audioElement = useRef<HTMLAudioElement>(null);
  const videoElement = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const element = source === "microphone" ? audioElement.current : videoElement.current;
    if (!element) return;
    element.muted = muted;
    return services.calls.attachTrack(participantId, source, element);
  }, [muted, participantId, services, source]);
  if (source === "microphone") return <audio aria-hidden="true" autoPlay ref={audioElement} />;
  return (
    <video
      aria-hidden="true"
      autoPlay
      className="media-track"
      muted={muted}
      playsInline
      ref={videoElement}
    />
  );
}
/* eslint-enable jsx-a11y/media-has-caption */

function ParticipantTile({
  deafened,
  participant,
}: {
  deafened: boolean;
  participant: CallSnapshot["participants"][number];
}) {
  return (
    <article
      className={`participant-tile ${participant.speaking ? "is-speaking" : ""}`}
      aria-label={`${participant.user.displayName}, microphone ${participant.microphone}, camera ${participant.camera}, connection ${participant.connectionQuality}`}
    >
      {participant.camera === "on" ? (
        <div className={`camera-simulation camera-simulation--${participant.user.id}`}>
          <Avatar size="large" showPresence={false} user={participant.user} />
          <AttachedTrack
            muted={participant.isLocal}
            participantId={participant.id}
            source="camera"
          />
        </div>
      ) : (
        <Avatar size="large" showPresence={false} user={participant.user} />
      )}
      {!participant.isLocal && participant.microphone === "on" && (
        <AttachedTrack muted={deafened} participantId={participant.id} source="microphone" />
      )}
      <footer>
        <strong>
          {participant.user.displayName}
          {participant.isLocal ? " (you)" : ""}
        </strong>
        <span className={`quality quality--${participant.connectionQuality}`} aria-hidden="true" />
        {participant.microphone !== "on" && <MicOff size={15} aria-label="Muted" />}
      </footer>
    </article>
  );
}

export function CallView({
  channel,
  resourceType = "voice_channel",
  onLeave,
}: {
  channel: Channel;
  resourceType?: CallResourceType;
  onLeave?: () => Promise<void>;
}) {
  const services = useServices();
  const [snapshot, setSnapshot] = useState(() => services.calls.getSnapshot());
  const [sourceDialog, setSourceDialog] = useState(false);
  const [deviceDialog, setDeviceDialog] = useState(false);
  const [focusShare, setFocusShare] = useState(false);
  const [pending, setPending] = useState<string | null>(null);
  const onLeaveRef = useRef(onLeave);
  const closedRef = useRef(false);
  const directCall = resourceType === "direct_call";
  const screenSharer = snapshot.participants.find(
    (participant) => participant.screenShare === "on",
  );

  useEffect(() => services.calls.subscribe(setSnapshot), [services]);
  const microphoneProcessing = snapshot.microphoneProcessing ?? defaultMicrophoneProcessing;
  const { code, control, shift, alt, meta } = microphoneProcessing.pushToTalkShortcut;
  const pushToTalkShortcut: PushToTalkShortcut = { code, control, shift, alt, meta };
  useEffect(() => {
    if (!microphoneProcessing.pushToTalkEnabled || snapshot.status !== "connected") return;
    return attachPushToTalkListeners(
      { code, control, shift, alt, meta },
      () => ({
        enabled: microphoneProcessing.pushToTalkEnabled,
        callActive: snapshot.status === "connected",
        microphoneEnabled: snapshot.microphoneEnabled,
        mediaAvailable: snapshot.inputAvailable === true,
        deafened: snapshot.deafened,
      }),
      (active) => services.calls.setPushToTalk(active),
      window,
      document,
      (listener) => services.platform.onWindowBlur?.(listener) ?? (() => undefined),
    );
  }, [
    microphoneProcessing.pushToTalkEnabled,
    code,
    control,
    shift,
    alt,
    meta,
    services.calls,
    services.platform,
    snapshot.deafened,
    snapshot.inputAvailable,
    snapshot.microphoneEnabled,
    snapshot.status,
  ]);
  useEffect(() => {
    onLeaveRef.current = onLeave;
  }, [onLeave]);
  useEffect(() => {
    closedRef.current = false;
    return () => {
      if (closedRef.current) return;
      closedRef.current = true;
      const close = onLeaveRef.current;
      if (close) void close();
      else void services.calls.leave();
    };
  }, [channel.id, services]);

  async function leaveCall(): Promise<void> {
    closedRef.current = true;
    if (onLeave) await onLeave();
    else await services.calls.leave();
  }

  async function operation(name: string, task: () => Promise<void>) {
    setPending(name);
    try {
      await task();
    } finally {
      setPending(null);
    }
  }

  if (snapshot.status === "idle") {
    if (!channel.permissions.connectVoice)
      return (
        <main className="call-lobby" id="main-content">
          <div className="call-lobby__art">
            <Volume2 />
          </div>
          <p className="eyebrow">Permission required</p>
          <h1>{channel.name}</h1>
          <p>Your current role can see this room but cannot connect to its media session.</p>
        </main>
      );
    return (
      <main className="call-lobby" id="main-content">
        <div className="call-lobby__art">
          <span className="context-header__copy">
            <Volume2 />
          </span>
          <i />
          <i />
          <i />
        </div>
        <p className="eyebrow">{directCall ? "Private call" : "Voice room"}</p>
        <h1>{channel.name}</h1>
        <p>
          {channel.topic ??
            (directCall
              ? "Start a private voice call. Camera and screen sharing remain off until you enable them."
              : "Drop in when you are ready. Your microphone only turns on after the connection is confirmed.")}
        </p>
        <button
          className="button button--primary"
          onClick={() =>
            void operation("join", () => services.calls.join(channel.id, resourceType))
          }
          type="button"
        >
          <Mic size={18} />
          {directCall ? "Start call" : "Join room"}
        </button>
        <small>Camera and screen sharing start off.</small>
      </main>
    );
  }

  if (snapshot.status === "failed") {
    return (
      <main className="call-lobby" id="main-content">
        <div className="call-lobby__art">
          <Volume2 />
        </div>
        <p className="eyebrow">Connection lost</p>
        <h1>
          {directCall
            ? `Could not stay in the call with ${channel.name}`
            : `Could not stay in ${channel.name}`}
        </h1>
        <p role="alert">{snapshot.networkWarning ?? "The media session ended unexpectedly."}</p>
        <div className="dialog-actions">
          <button
            className="button button--primary"
            onClick={() =>
              void operation("join", () => services.calls.join(channel.id, resourceType))
            }
            type="button"
          >
            {directCall ? "Rejoin call" : "Rejoin room"}
          </button>
          <button
            className="button button--quiet"
            onClick={() => void operation("leave", leaveCall)}
            type="button"
          >
            {directCall ? "Return to conversation" : "Return to room details"}
          </button>
        </div>
      </main>
    );
  }

  return (
    <main className={`call-view ${focusShare ? "call-view--focus" : ""}`} id="main-content">
      <header className="context-header">
        <div className="context-header__title">
          <Volume2 size={20} />
          <span>
            <strong>{channel.name}</strong>
            <small>
              {snapshot.status === "connected"
                ? `${snapshot.participants.length} in room`
                : snapshot.status}
            </small>
          </span>
        </div>
        <button
          className="icon-button"
          aria-label="Call device settings"
          onClick={() => setDeviceDialog(true)}
          type="button"
        >
          <Settings2 size={18} />
        </button>
      </header>
      {snapshot.screenShare.error && (
        <p className="network-warning" role="alert">
          {snapshot.screenShare.error}
        </p>
      )}
      {snapshot.networkWarning && (
        <div className="network-warning" role="status">
          {snapshot.networkWarning}
        </div>
      )}
      <section className="call-stage" aria-label="Call participants">
        {(screenSharer || snapshot.screenShare.status === "active") && (
          <article className="screen-share-stage">
            <div
              className="synthetic-color-bars"
              aria-label={`${snapshot.screenShare.sourceName ?? "Screen"} shared view`}
              role="img"
            >
              {screenSharer && (
                <AttachedTrack
                  muted={screenSharer.isLocal}
                  participantId={screenSharer.id}
                  source="screen-share"
                />
              )}
            </div>
            <footer>
              <span>
                <strong>
                  {screenSharer && !screenSharer.isLocal
                    ? `${screenSharer.user.displayName} — shared screen`
                    : snapshot.screenShare.sourceName}
                </strong>
                <small>
                  {screenSharer && !screenSharer.isLocal
                    ? "Remote screen"
                    : `${snapshot.screenShare.systemAudioActive ? "Video and system audio" : "Video only"} · ${snapshot.screenShare.frameRate} fps`}
                </small>
              </span>
              <button
                className="icon-button"
                aria-label={focusShare ? "Exit screen-share focus" : "Focus screen share"}
                onClick={() => setFocusShare((value) => !value)}
                type="button"
              >
                <Maximize2 size={17} />
              </button>
            </footer>
          </article>
        )}
        <div className="participant-grid">
          {snapshot.participants.map((participant) => (
            <ParticipantTile
              deafened={snapshot.deafened}
              key={participant.id}
              participant={participant}
            />
          ))}
        </div>
      </section>
      <footer className="call-toolbar" aria-label="Call controls">
        {microphoneProcessing.pushToTalkEnabled && (
          <output
            aria-live="polite"
            className={
              snapshot.pushToTalkActive ? "call-toolbar__ptt is-active" : "call-toolbar__ptt"
            }
          >
            {!snapshot.pushToTalkSupported
              ? "Push-to-talk unavailable"
              : snapshot.deafened
                ? "Deafened"
                : !snapshot.microphoneEnabled
                  ? "Microphone muted"
                  : snapshot.pushToTalkActive
                    ? "Transmitting"
                    : `Hold ${formatPushToTalkShortcut(pushToTalkShortcut)}`}
          </output>
        )}
        <button
          aria-pressed={!snapshot.microphoneEnabled}
          className={!snapshot.microphoneEnabled ? "is-off" : ""}
          disabled={pending !== null}
          onClick={() =>
            void operation("microphone", () =>
              services.calls.setMicrophone(!snapshot.microphoneEnabled),
            )
          }
          type="button"
        >
          {snapshot.microphoneEnabled ? <Mic /> : <MicOff />}
          <span>{snapshot.microphoneEnabled ? "Mute" : "Unmute"}</span>
        </button>
        <button
          aria-pressed={snapshot.deafened}
          className={snapshot.deafened ? "is-off" : ""}
          disabled={pending !== null}
          onClick={() =>
            void operation("deafen", () => services.calls.setDeafened(!snapshot.deafened))
          }
          type="button"
        >
          <Headphones />
          <span>{snapshot.deafened ? "Undeafen" : "Deafen"}</span>
        </button>
        <button
          aria-pressed={snapshot.cameraEnabled}
          className={!snapshot.cameraEnabled ? "is-off" : ""}
          disabled={pending !== null || !channel.permissions.shareVideo}
          title={channel.permissions.shareVideo ? undefined : "Your role cannot share video"}
          onClick={() =>
            void operation("camera", () => services.calls.setCamera(!snapshot.cameraEnabled))
          }
          type="button"
        >
          {snapshot.cameraEnabled ? <Camera /> : <CameraOff />}
          <span>{snapshot.cameraEnabled ? "Camera off" : "Camera on"}</span>
        </button>
        <button
          aria-pressed={snapshot.screenShare.status === "active"}
          className={snapshot.screenShare.status === "active" ? "is-active" : ""}
          disabled={pending !== null || !channel.permissions.shareScreen}
          title={channel.permissions.shareScreen ? undefined : "Your role cannot share a screen"}
          onClick={() =>
            snapshot.screenShare.status === "active"
              ? void operation("screen", () => services.calls.stopScreenShare())
              : setSourceDialog(true)
          }
          type="button"
        >
          <MonitorUp />
          <span>{snapshot.screenShare.status === "active" ? "Stop sharing" : "Share screen"}</span>
        </button>
        <button
          className="call-toolbar__leave"
          disabled={pending !== null}
          onClick={() => void operation("leave", leaveCall)}
          type="button"
        >
          <PhoneOff />
          <span>{directCall ? "Hang up" : "Leave"}</span>
        </button>
      </footer>
      {sourceDialog && <ScreenSourceDialog onClose={() => setSourceDialog(false)} />}
      {deviceDialog && <DeviceDialog onClose={() => setDeviceDialog(false)} />}
    </main>
  );
}
