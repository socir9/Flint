import { MediaDiagnosticsPanel } from "./MediaDiagnosticsPanel";
import {
  Camera,
  Check,
  Contrast,
  Download,
  KeyRound,
  Laptop,
  LoaderCircle,
  LogOut,
  Mic,
  Moon,
  Palette,
  RefreshCw,
  RotateCw,
  ShieldCheck,
  Sun,
  Text,
} from "lucide-react";
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { useNavigate, useParams } from "react-router-dom";

import type { AppInfo, DesktopPreferencesSnapshot } from "../../../shared/ipc";
import type { UpdateState } from "../../../shared/update";
import { Avatar } from "../../components/Avatar";
import type { MediaDevice, MicrophoneProcessingPreferences } from "../../domain/models";
import { useServices } from "../../services/context";
import type { MediaTestSession } from "../../services/ports";
import { usePreferences, type Accent } from "../../state/preferences";
import { useWorkspace } from "../../state/workspace";
import { useNotifications } from "../../state/notifications";
import {
  defaultNotificationPolicy,
  formatNotificationMuteStatus,
  type NotificationMode,
} from "../../domain/notifications";
import {
  defaultMicrophoneProcessing,
  MicrophoneGate,
  type MicrophoneProcessingSupport,
} from "../../services/livekit/microphone-processing";
import { formatPushToTalkShortcut, pushToTalkShortcutFromEvent } from "../calls/push-to-talk";

function SettingsSection({
  title,
  description,
  children,
}: {
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <section
      className="settings-section"
      aria-labelledby={`settings-${title.toLowerCase().replaceAll(" ", "-")}`}
    >
      <header>
        <h2 id={`settings-${title.toLowerCase().replaceAll(" ", "-")}`}>{title}</h2>
        <p>{description}</p>
      </header>
      {children}
    </section>
  );
}

function Toggle({
  checked,
  disabled = false,
  label,
  description,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  description: string;
  onChange: (value: boolean) => void;
}) {
  return (
    <label className="toggle-row">
      <span>
        <strong>{label}</strong>
        <small>{description}</small>
      </span>
      <input
        aria-label={label}
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.currentTarget.checked)}
        type="checkbox"
      />
      <i aria-hidden="true" />
    </label>
  );
}

function formText(data: FormData, key: string): string {
  const value = data.get(key);
  return typeof value === "string" ? value : "";
}

function AccountSettings() {
  const services = useServices();
  const { logout, queueUpload, state, updateAvatar, updateProfile } = useWorkspace();
  const navigate = useNavigate();
  const [saved, setSaved] = useState(false);
  const [avatarStatus, setAvatarStatus] = useState<
    { kind: "status" | "error"; message: string } | undefined
  >();
  const [avatarBusy, setAvatarBusy] = useState(false);
  const avatarProgress =
    avatarStatus?.message === "Choosing an image…"
      ? 0
      : (state.uploads.filter((item) => item.purpose === "avatar").at(-1)?.progress ?? 0);
  const user = state.session!.user;
  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await updateProfile({
      displayName: formText(form, "displayName"),
      bio: formText(form, "bio"),
      customStatus: formText(form, "customStatus"),
    });
    setSaved(true);
  }
  async function signOut(all: boolean) {
    await logout(all);
    void navigate("/auth");
  }
  async function changeAvatar() {
    setAvatarBusy(true);
    setAvatarStatus({ kind: "status", message: "Choosing an image…" });
    try {
      const [file] = await services.platform.pickFiles({
        multiple: false,
        purpose: "avatar",
        accept: ["image/png", "image/jpeg"],
      });
      if (!file) {
        setAvatarStatus(undefined);
        return;
      }
      if (!new Set(["image/png", "image/jpeg"]).has(file.type)) {
        setAvatarStatus({ kind: "error", message: "Choose a PNG or JPEG image." });
        return;
      }
      if (file.size === 0 || file.size > 5 * 1024 * 1024) {
        setAvatarStatus({
          kind: "error",
          message: "Choose a nonempty image up to 5 MiB and 4096 × 4096 pixels.",
        });
        return;
      }
      setAvatarStatus({ kind: "status", message: "Uploading and validating image…" });
      const attachment = await queueUpload({
        name: file.name,
        contentType: file.type,
        size: file.size,
        purpose: "avatar",
        source: { kind: "native-handle", handleId: file.id },
      });
      if (!attachment) {
        setAvatarStatus({ kind: "error", message: "The avatar could not be uploaded." });
        return;
      }
      setAvatarStatus({ kind: "status", message: "Saving avatar…" });
      await updateAvatar(attachment.id);
      setAvatarStatus({ kind: "status", message: "Avatar updated." });
    } catch {
      setAvatarStatus({ kind: "error", message: "The avatar could not be updated." });
    } finally {
      setAvatarBusy(false);
    }
  }
  return (
    <>
      <SettingsSection
        title="Profile"
        description="Choose how you appear across direct messages and communities."
      >
        <div className="account-card">
          <div className="account-card__banner" />
          <div className="account-card__identity">
            <Avatar size="large" user={user} />
            <span>
              <strong>{user.displayName}</strong>
              <small>@{user.username}</small>
            </span>
            <button
              className="button button--quiet button--compact"
              disabled={avatarBusy}
              onClick={() => void changeAvatar()}
              type="button"
            >
              {avatarBusy ? "Updating…" : "Change avatar"}
            </button>
          </div>
          {avatarBusy && (
            <progress aria-label="Avatar upload progress" max={1} value={avatarProgress} />
          )}
          {avatarStatus && (
            <p role={avatarStatus.kind === "error" ? "alert" : "status"}>{avatarStatus.message}</p>
          )}
        </div>
        <form className="settings-form" onSubmit={(event) => void save(event)}>
          <label className="form-field">
            Display name
            <input defaultValue={user.displayName} maxLength={64} name="displayName" required />
          </label>
          <label className="form-field">
            Custom status
            <input defaultValue={user.customStatus} maxLength={128} name="customStatus" />
          </label>
          <label className="form-field">
            About you
            <textarea defaultValue={user.bio} maxLength={280} name="bio" rows={4} />
          </label>
          <div className="settings-save">
            <button className="button button--primary" type="submit">
              Save changes
            </button>
            {saved && (
              <span role="status">
                <Check size={15} />
                Saved
              </span>
            )}
          </div>
        </form>
      </SettingsSection>
      <SettingsSection
        title="Sessions"
        description="Sign out here, or revoke every active desktop session."
      >
        <div className="settings-action-row">
          <span>
            <KeyRound />
            <span>
              <strong>Current desktop session</strong>
              <small>Refresh credentials are isolated in protected main-process storage.</small>
            </span>
          </span>
          <button
            className="button button--quiet button--compact"
            onClick={() => void signOut(false)}
            type="button"
          >
            <LogOut size={16} />
            Sign out
          </button>
        </div>
        <div className="settings-action-row settings-action-row--danger">
          <span>
            <ShieldCheck />
            <span>
              <strong>All sessions</strong>
              <small>Use this if you no longer recognize a device.</small>
            </span>
          </span>
          <button
            className="button button--danger button--compact"
            onClick={() => void signOut(true)}
            type="button"
          >
            Sign out everywhere
          </button>
        </div>
      </SettingsSection>
    </>
  );
}

function AppearanceSettings() {
  const { accent, setAccent, setTheme, theme } = usePreferences();
  const accents: Accent[] = ["mint", "sky", "violet", "amber"];
  return (
    <>
      <SettingsSection
        title="Color theme"
        description="Choose a calm dark canvas or a brighter daytime surface."
      >
        <div className="theme-grid">
          <button aria-pressed={theme === "dark"} onClick={() => setTheme("dark")} type="button">
            <span className="theme-preview theme-preview--dark">
              <i />
              <i />
              <i />
            </span>
            <Moon size={17} />
            Dark
          </button>
          <button aria-pressed={theme === "light"} onClick={() => setTheme("light")} type="button">
            <span className="theme-preview theme-preview--light">
              <i />
              <i />
              <i />
            </span>
            <Sun size={17} />
            Light
          </button>
        </div>
      </SettingsSection>
      <SettingsSection
        title="Accent color"
        description="Use one accent consistently for focus, selections, and calls to action."
      >
        <div className="accent-grid">
          {accents.map((item) => (
            <button
              aria-label={`${item} accent`}
              aria-pressed={accent === item}
              className={`accent-choice accent-choice--${item}`}
              key={item}
              onClick={() => setAccent(item)}
              type="button"
            >
              <span />
              {item}
              {accent === item && <Check size={15} />}
            </button>
          ))}
        </div>
      </SettingsSection>
    </>
  );
}

function AccessibilitySettings() {
  const {
    extraContrast,
    reducedMotion,
    setExtraContrast,
    setReducedMotion,
    setTextScale,
    textScale,
  } = usePreferences();
  return (
    <>
      <SettingsSection
        title="Motion"
        description="Animations clarify change, but never need to get in your way."
      >
        <Toggle
          checked={reducedMotion}
          description="Shortens transitions and removes decorative movement throughout OrbitChat."
          label="Reduce motion"
          onChange={setReducedMotion}
        />
      </SettingsSection>
      <SettingsSection
        title="Reading"
        description="Scale interface text without losing controls or conversation context."
      >
        <label className="range-setting">
          <span>
            <Text />
            <span>
              <strong>Text size</strong>
              <small>{Math.round(textScale * 100)}%</small>
            </span>
          </span>
          <input
            aria-label="Text size"
            max="1.3"
            min="0.9"
            onChange={(event) => setTextScale(Number(event.currentTarget.value))}
            step="0.05"
            type="range"
            value={textScale}
          />
        </label>
        <Toggle
          checked={extraContrast}
          description="Strengthens boundaries and secondary text beyond the default AA palette."
          label="Extra contrast"
          onChange={setExtraContrast}
        />
      </SettingsSection>
      <SettingsSection
        title="Keyboard and assistive technology"
        description="OrbitChat uses semantic controls, visible focus, live connection announcements, and focus-restoring dialogs."
      >
        <div className="capability-list">
          <span>
            <Check />
            Keyboard navigation and skip link
          </span>
          <span>
            <Check />
            Screen-reader connection announcements
          </span>
          <span>
            <Check />
            Labels beyond color alone
          </span>
          <span>
            <Check />
            Accessible upload and call states
          </span>
        </div>
      </SettingsSection>
    </>
  );
}

function DeviceSettings({ kind }: { kind: "audio" | "video" }) {
  const services = useServices();
  const [devices, setDevices] = useState<MediaDevice[]>([]);
  const [snapshot, setSnapshot] = useState(() => services.calls.getSnapshot());
  const [outputSupported, setOutputSupported] = useState(
    () => services.mediaDevices.supportsOutputSelection?.() ?? false,
  );
  const [testing, setTesting] = useState(false);
  const [monitoring, setMonitoring] = useState(false);
  const [monitoringAvailable, setMonitoringAvailable] = useState(false);
  const monitoringWanted = useRef(false);
  const [testPending, setTestPending] = useState(false);
  const [processingPending, setProcessingPending] = useState(false);
  const [capturingPushToTalk, setCapturingPushToTalk] = useState(false);
  const [inputLevel, setInputLevel] = useState(0);
  const [gateActive, setGateActive] = useState(false);
  const [testApplied, setTestApplied] = useState<MicrophoneProcessingSupport | null>(null);
  const [testSupport, setTestSupport] = useState<MicrophoneProcessingSupport | null>(null);
  const [cameraPreview, setCameraPreview] = useState<"off" | "starting" | "synthetic" | "stream">(
    "off",
  );
  const [deviceError, setDeviceError] = useState<string>();
  const [outputVolume, setOutputVolume] = useState(80);
  const microphoneTest = useRef<MediaTestSession | null>(null);
  const testGate = useRef(new MicrophoneGate());
  const processingRef = useRef(defaultMicrophoneProcessing);
  const cameraTest = useRef<MediaTestSession | null>(null);
  const microphoneRequest = useRef(0);
  const processingChange = useRef(false);
  const cameraRequest = useRef(0);
  const cameraElement = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    let active = true;
    const update = () => {
      void services.mediaDevices.listDevices().then(
        (items) => {
          if (active) setDevices(items);
        },
        () => {
          if (active) setDeviceError("Media devices could not be listed.");
        },
      );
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
  useEffect(
    () => () => {
      microphoneRequest.current += 1;
      cameraRequest.current += 1;
      microphoneTest.current?.stop();
      cameraTest.current?.stop();
    },
    [],
  );
  useEffect(() => {
    const stopBackgroundTest = () => {
      if (document.visibilityState !== "hidden") return;
      microphoneRequest.current += 1;
      microphoneTest.current?.stop();
      microphoneTest.current = null;
      monitoringWanted.current = false;
      setMonitoring(false);
      setTesting(false);
      setTestPending(false);
      setInputLevel(0);
      setGateActive(false);
    };
    document.addEventListener("visibilitychange", stopBackgroundTest);
    return () => document.removeEventListener("visibilitychange", stopBackgroundTest);
  }, []);
  const audioInputs = devices.filter((device) => device.kind === "audioinput");
  const outputs = devices.filter((device) => device.kind === "audiooutput");
  const cameras = devices.filter((device) => device.kind === "videoinput");
  const selected = snapshot.selectedDevices;
  const preferred = snapshot.preferredDevices;
  const processing = snapshot.microphoneProcessing ?? defaultMicrophoneProcessing;
  useEffect(() => {
    processingRef.current = processing;
  }, [processing]);
  useEffect(() => {
    if (!capturingPushToTalk) return;
    const capture = (event: KeyboardEvent) => {
      if (event.repeat) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.code === "Escape") {
        setCapturingPushToTalk(false);
        return;
      }
      const shortcut = pushToTalkShortcutFromEvent(event);
      if (!shortcut) return;
      void services.calls.setMicrophoneProcessing?.({ pushToTalkShortcut: shortcut });
      setCapturingPushToTalk(false);
    };
    window.addEventListener("keydown", capture, true);
    return () => window.removeEventListener("keydown", capture, true);
  }, [capturingPushToTalk, services.calls]);
  const inCall = snapshot.status === "connected" || snapshot.status === "reconnecting";
  const support = inCall ? snapshot.processingSupport : testSupport;
  const level = inCall ? (snapshot.inputLevel ?? 0) : inputLevel;
  const available = inCall ? snapshot.inputAvailable === true : testing;
  async function updateProcessing(
    patch: Parameters<NonNullable<typeof services.calls.setMicrophoneProcessing>>[0],
  ) {
    const changesDsp = "noiseSuppression" in patch || "echoCancellation" in patch;
    if (changesDsp && processingChange.current) return;
    if (changesDsp) {
      processingChange.current = true;
      setProcessingPending(true);
    }
    const before = processingRef.current;
    const wasTesting = Boolean(microphoneTest.current);
    try {
      if (changesDsp && microphoneTest.current) {
        microphoneRequest.current += 1;
        microphoneTest.current.stop();
        microphoneTest.current = null;
        setTesting(false);
        setTestApplied(null);
        setInputLevel(0);
      }
      const request = microphoneRequest.current;
      testGate.current.reset();
      setGateActive(false);
      processingRef.current = { ...processingRef.current, ...patch };
      await services.calls.setMicrophoneProcessing?.(patch);
      if (request !== microphoneRequest.current) return;
      if (changesDsp && wasTesting) {
        const next = services.calls.getSnapshot().microphoneProcessing ?? processingRef.current;
        processingRef.current = next;
        const session = await startMicrophoneTest(next);
        if (request + 1 !== microphoneRequest.current) return;
        const rejected =
          session &&
          (["noiseSuppression", "echoCancellation"] as const).some(
            (key) => key in patch && !session.processingApplied?.[key],
          );
        if (rejected || !session) {
          if (session) {
            microphoneRequest.current += 1;
            session.stop();
            microphoneTest.current = null;
            setTesting(false);
            setTestApplied(null);
          }
          const rollbackRequest = microphoneRequest.current;
          await services.calls.setMicrophoneProcessing?.(before);
          if (rollbackRequest !== microphoneRequest.current) return;
          processingRef.current = before;
          if (rejected) {
            const restored = await startMicrophoneTest(before);
            if (restored) setDeviceError("Microphone processing is unavailable on this device.");
          }
        }
      }
    } finally {
      if (changesDsp) {
        processingChange.current = false;
        setProcessingPending(false);
      }
    }
  }
  async function selectDevice(deviceKind: MediaDevice["kind"], deviceId: string) {
    if (deviceKind === "audioinput") {
      microphoneRequest.current += 1;
      microphoneTest.current?.stop();
      microphoneTest.current = null;
      setTesting(false);
      setTestPending(false);
      setTestSupport(null);
      setTestApplied(null);
      monitoringWanted.current = false;
      setMonitoring(false);
      testGate.current.reset();
    }
    if (deviceKind === "videoinput") {
      cameraRequest.current += 1;
      cameraTest.current?.stop();
      cameraTest.current = null;
      setCameraPreview("off");
    }
    if (deviceKind === "audiooutput" && monitoringWanted.current)
      await microphoneTest.current?.setMonitoring?.(true, deviceId, outputVolume / 400);
    await services.calls.selectDevice(deviceKind, deviceId);
  }
  async function updateMonitoring(enabled: boolean) {
    const session = microphoneTest.current;
    if (!session?.setMonitoring) return;
    monitoringWanted.current = enabled;
    try {
      await session.setMonitoring(enabled, selected.speakerId, outputVolume / 400);
      if (session === microphoneTest.current) setMonitoring(enabled);
    } catch (error) {
      monitoringWanted.current = false;
      setMonitoring(false);
      setDeviceError(
        error instanceof Error ? error.message : "Microphone monitoring is unavailable.",
      );
    }
  }
  async function startMicrophoneTest(
    preferences: MicrophoneProcessingPreferences,
  ): Promise<MediaTestSession | null> {
    setDeviceError(undefined);
    const request = ++microphoneRequest.current;
    setTestPending(true);
    try {
      const session = await services.mediaDevices.startMicrophoneTest(
        selected.microphoneId ?? audioInputs[0]?.id,
        (level) => {
          if (request === microphoneRequest.current) {
            if (level === null) {
              microphoneTest.current = null;
              setTesting(false);
              setTestSupport(null);
              setTestApplied(null);
              setInputLevel(0);
              setGateActive(false);
            } else {
              setInputLevel(level);
              setGateActive(testGate.current.sample(level, processingRef.current).active);
            }
          }
        },
        preferences,
      );
      if (request !== microphoneRequest.current) {
        session?.stop();
        return null;
      }
      if (!session) throw new Error("Microphone testing is unavailable on this device.");
      microphoneTest.current = session;
      setMonitoringAvailable(Boolean(session.setMonitoring));
      if (monitoringWanted.current)
        await session.setMonitoring?.(true, selected.speakerId, outputVolume / 400);
      setTestSupport(session.processingSupport ?? null);
      setTestApplied(session.processingApplied ?? null);
      setTesting(true);
      return session;
    } catch (error) {
      if (request === microphoneRequest.current)
        setDeviceError(
          error instanceof DOMException && error.name === "NotAllowedError"
            ? "Microphone permission was denied. Check system and app permissions."
            : error instanceof DOMException &&
                (error.name === "NotFoundError" || error.name === "OverconstrainedError")
              ? "The selected microphone is unavailable. Choose another input."
              : error instanceof Error
                ? error.message
                : "Microphone test could not start.",
        );
    } finally {
      if (request === microphoneRequest.current) setTestPending(false);
    }
    return null;
  }
  async function toggleMicrophoneTest() {
    if (microphoneTest.current) {
      microphoneRequest.current += 1;
      microphoneTest.current.stop();
      microphoneTest.current = null;
      setTesting(false);
      monitoringWanted.current = false;
      setMonitoring(false);
      setTestApplied(null);
      setGateActive(false);
      testGate.current.reset();
      return;
    }
    await startMicrophoneTest(processingRef.current);
  }
  async function toggleCameraPreview() {
    if (cameraTest.current) {
      cameraRequest.current += 1;
      cameraTest.current.stop();
      cameraTest.current = null;
      setCameraPreview("off");
      return;
    }
    if (!cameraElement.current) return;
    setDeviceError(undefined);
    const request = ++cameraRequest.current;
    setCameraPreview("starting");
    try {
      const session = await services.mediaDevices.startCameraPreview(
        selected.cameraId ?? cameras[0]?.id,
        cameraElement.current,
      );
      if (request !== cameraRequest.current) {
        session?.stop();
        return;
      }
      if (!session) throw new Error("Camera preview is unavailable on this device.");
      cameraTest.current = session;
      setCameraPreview(cameraTest.current.kind);
    } catch (error) {
      if (request === cameraRequest.current) {
        setCameraPreview("off");
        setDeviceError(error instanceof Error ? error.message : "Camera preview could not start.");
      }
    }
  }
  if (kind === "audio")
    return (
      <>
        <SettingsSection
          title="Input device"
          description="Monitor your selected microphone locally. No audio is saved."
        >
          <label className="form-field">
            Microphone
            <select
              onChange={(event) => void selectDevice("audioinput", event.currentTarget.value)}
              value={selected.microphoneId ?? ""}
            >
              <option value="" disabled>
                {audioInputs.length ? "System default" : "No microphones available"}
              </option>
              {audioInputs.map((device) => (
                <option key={device.id} value={device.id}>
                  {device.label}
                </option>
              ))}
            </select>
          </label>
          {preferred?.microphoneId && preferred.microphoneId !== selected.microphoneId && (
            <p role="status">Preferred microphone unavailable; using an available input.</p>
          )}
          <div className="device-test">
            <button
              className="button button--quiet button--compact"
              disabled={testPending || processingPending || inCall}
              onClick={() => void toggleMicrophoneTest()}
              type="button"
            >
              <Mic size={16} />
              {inCall
                ? "Call microphone active"
                : testPending
                  ? "Starting…"
                  : testing
                    ? "Stop test"
                    : "Test microphone"}
            </button>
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
            <span role="status">
              {available
                ? level > 0
                  ? `Input level ${Math.round(level * 100)} percent`
                  : "No input signal"
                : inCall
                  ? "Meter unavailable"
                  : "Test stopped"}
            </span>
          </div>
          {deviceError && <p role="alert">{deviceError}</p>}
          <Toggle
            label="Monitor microphone locally"
            description="Local monitoring"
            checked={monitoring}
            disabled={!testing || !monitoringAvailable || processingPending}
            onChange={(enabled) => void updateMonitoring(enabled)}
          />
        </SettingsSection>
        <SettingsSection
          title="Microphone processing"
          description="Controls are available after your microphone reports support."
        >
          <Toggle
            checked={
              support?.noiseSuppression === true &&
              processing.noiseSuppression &&
              (inCall
                ? snapshot.processingApplied?.noiseSuppression === true
                : !testing || testApplied?.noiseSuppression === true)
            }
            disabled={support?.noiseSuppression !== true || processingPending}
            description={
              support === null || support === undefined
                ? "Test the microphone to check support."
                : support.noiseSuppression
                  ? "Reduce steady background noise."
                  : "Unavailable on this microphone."
            }
            label="Noise suppression"
            onChange={(noiseSuppression) => void updateProcessing({ noiseSuppression })}
          />
          <Toggle
            checked={
              support?.echoCancellation === true &&
              processing.echoCancellation &&
              (inCall
                ? snapshot.processingApplied?.echoCancellation === true
                : !testing || testApplied?.echoCancellation === true)
            }
            disabled={support?.echoCancellation !== true || processingPending}
            description={
              support === null || support === undefined
                ? "Test the microphone to check support."
                : support.echoCancellation
                  ? "Reduce speaker feedback in calls."
                  : "Unavailable on this microphone."
            }
            label="Echo cancellation"
            onChange={(echoCancellation) => void updateProcessing({ echoCancellation })}
          />
        </SettingsSection>
        <SettingsSection
          title="Microphone sensitivity"
          description="Activate transmission when input rises above the threshold."
        >
          <label className="form-field">
            Sensitivity mode
            <select
              disabled={processingPending}
              value={processing.sensitivityMode}
              onChange={(event) =>
                void updateProcessing({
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
                aria-label="Activation threshold"
                disabled={processingPending}
                min="1"
                max="50"
                step="1"
                value={Math.round(processing.threshold * 100)}
                aria-valuetext={`${Math.round(processing.threshold * 100)} percent input level`}
                onChange={(event) =>
                  void updateProcessing({ threshold: Number(event.currentTarget.value) / 100 })
                }
              />
            </label>
          )}
          <p role="status">
            {!available
              ? "Activation unavailable"
              : inCall && !snapshot.microphoneEnabled
                ? "Microphone muted"
                : inCall
                  ? snapshot.gateActive
                    ? "Transmission active"
                    : "Transmission inactive"
                  : gateActive
                    ? "Voice detected"
                    : "Voice not detected"}
          </p>
        </SettingsSection>
        <SettingsSection
          title="Push to talk"
          description="Transmit only while the shortcut is held in a focused OrbitChat call."
        >
          <Toggle
            checked={processing.pushToTalkEnabled}
            disabled={processingPending}
            description="Temporarily replace voice-activated transmission with a held key."
            label="Enable push to talk"
            onChange={(pushToTalkEnabled) => void updateProcessing({ pushToTalkEnabled })}
          />
          <div className="settings-action-row">
            <span>
              <strong>Shortcut</strong>
              <small>{formatPushToTalkShortcut(processing.pushToTalkShortcut)}</small>
            </span>
            <button
              aria-pressed={capturingPushToTalk}
              className="button button--quiet button--compact"
              onClick={() => setCapturingPushToTalk(true)}
              type="button"
            >
              <KeyRound size={16} />
              {capturingPushToTalk ? "Press a key" : "Change shortcut"}
            </button>
          </div>
          {capturingPushToTalk && (
            <p role="status">Press a letter, number, function key, or Space. Escape cancels.</p>
          )}
        </SettingsSection>
        <SettingsSection
          title="Output device"
          description="Output selection is applied where Chromium and the operating system support it."
        >
          <label className="form-field">
            Speakers or headphones
            <select
              disabled={!outputSupported || outputs.length === 0}
              onChange={(event) => void selectDevice("audiooutput", event.currentTarget.value)}
              value={outputSupported ? (selected.speakerId ?? "") : ""}
            >
              <option value="" disabled>
                {outputSupported ? "System default" : "Output selection unavailable"}
              </option>
              {outputs.map((device) => (
                <option key={device.id} value={device.id}>
                  {device.label}
                </option>
              ))}
            </select>
          </label>
          {outputSupported &&
            preferred?.speakerId &&
            preferred.speakerId !== selected.speakerId && (
              <p role="status">Preferred output unavailable; using an available output.</p>
            )}
          <label className="range-setting">
            <span>
              <VolumeIcon />
              <span>
                <strong>Output volume</strong>
                <small>{outputVolume}%</small>
              </span>
            </span>
            <input
              aria-label="Output volume"
              max="100"
              min="0"
              onChange={(event) => setOutputVolume(Number(event.currentTarget.value))}
              type="range"
              value={outputVolume}
            />
          </label>
        </SettingsSection>
      </>
    );
  return (
    <>
      <SettingsSection
        title="Camera"
        description="Preview only starts after you choose the test button; it never opens during startup."
      >
        <label className="form-field">
          Camera
          <select
            onChange={(event) => void selectDevice("videoinput", event.currentTarget.value)}
            value={selected.cameraId ?? ""}
          >
            <option value="" disabled>
              {cameras.length ? "System default" : "No cameras available"}
            </option>
            {cameras.map((device) => (
              <option key={device.id} value={device.id}>
                {device.label}
              </option>
            ))}
          </select>
        </label>
        {preferred?.cameraId && preferred.cameraId !== selected.cameraId && (
          <p role="status">Preferred camera unavailable; using an available camera.</p>
        )}
        <div className="camera-preview">
          {/* A local, muted camera preview has no audio track to caption. */}
          {/* eslint-disable-next-line jsx-a11y/media-has-caption */}
          <video
            aria-label="Camera preview"
            hidden={cameraPreview !== "stream"}
            ref={cameraElement}
          />
          {cameraPreview === "synthetic" ? (
            <span
              className="synthetic-color-bars"
              aria-label="Deterministic camera color-bar preview"
              role="img"
            />
          ) : cameraPreview === "stream" ? null : (
            <span className="camera-preview__idle">
              {cameraPreview === "starting" ? "Starting preview…" : "Preview is off"}
            </span>
          )}
          <span>
            <Camera size={16} />
            {cameraPreview === "off"
              ? "Camera remains inactive"
              : cameraPreview === "starting"
                ? "Starting preview"
                : cameraPreview === "synthetic"
                  ? "Synthetic preview"
                  : "Local camera preview"}
          </span>
        </div>
        {deviceError && <p role="alert">{deviceError}</p>}
        <button
          className="button button--quiet button--compact"
          disabled={cameraPreview === "starting"}
          onClick={() => void toggleCameraPreview()}
          type="button"
        >
          {cameraPreview === "starting"
            ? "Starting…"
            : cameraPreview === "off"
              ? "Start preview"
              : "Stop preview"}
        </button>
      </SettingsSection>
      <SettingsSection
        title="Video behavior"
        description="Video tracks are disposed as soon as you turn the camera off or leave a room."
      >
        <div className="capability-list">
          <span>
            <Check />
            Adaptive receiving and dynamic publishing are enabled for LiveKit calls
          </span>
          <span>
            <Check />
            Camera tracks start only after an explicit action
          </span>
        </div>
      </SettingsSection>
    </>
  );
}

function VolumeIcon() {
  return <Laptop />;
}

function NotificationSettings() {
  const services = useServices();
  const { applicationSounds, setApplicationSounds } = usePreferences();
  const { state } = useWorkspace();
  const { policies, updatePolicy, setOverride, setMute, storageError } = useNotifications();
  const userId = state.session!.user.id;
  const policy = policies[userId] ?? defaultNotificationPolicy;
  const [scope, setScope] = useState("global");
  const [testMode, setTestMode] = useState(true);
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    const timer = window.setTimeout(() => setNow(Date.now()), 0);
    return () => window.clearTimeout(timer);
  }, []);
  const muteStatus =
    scope === "global" || now === null
      ? undefined
      : formatNotificationMuteStatus(policy.mutes[scope], now);
  useEffect(() => {
    void services.platform.getAppInfo().then((info) => setTestMode(info.testMode));
  }, [services]);
  return (
    <>
      <SettingsSection
        title="Desktop notifications"
        description="Preferences for this account on this device."
      >
        <Toggle
          checked={policy.enabled}
          description="Notify while OrbitChat is in the background."
          label="Desktop notifications"
          onChange={(enabled) => updatePolicy(userId, { enabled })}
        />
        <Toggle
          checked={policy.preview}
          description="Include sender names and message text in system notifications."
          label="Message previews"
          onChange={(preview) => updatePolicy(userId, { preview })}
        />
        <label className="form-field">
          Notification source
          <select value={scope} onChange={(event) => setScope(event.currentTarget.value)}>
            <option value="global">All conversations</option>
            {state.snapshot.conversations.map((conversation) => (
              <option key={conversation.id} value={`dm:${conversation.id}`}>
                DM: {conversation.participant.displayName}
              </option>
            ))}
            {state.snapshot.servers.map((server) => (
              <optgroup key={server.id} label={server.name}>
                <option value={`server:${server.id}`}>{server.name}</option>
                {server.channels
                  .filter((channel) => channel.kind === "text")
                  .map((channel) => (
                    <option key={channel.id} value={`channel:${channel.id}`}>
                      #{channel.name}
                    </option>
                  ))}
              </optgroup>
            ))}
          </select>
        </label>
        <label className="form-field">
          Notify for
          <select
            value={scope === "global" ? policy.mode : (policy.overrides[scope] ?? "inherit")}
            onChange={(event) => {
              const mode = event.currentTarget.value as NotificationMode | "inherit";
              if (scope === "global" && mode !== "inherit") updatePolicy(userId, { mode });
              else setOverride(userId, scope, mode);
            }}
          >
            {scope !== "global" && <option value="inherit">Use parent setting</option>}
            <option value="all">All messages</option>
            <option value="mentions">Direct mentions only</option>
            <option value="none">Nothing (muted)</option>
          </select>
        </label>
        <div className="form-field">
          <span>Mute notifications</span>
          <div className="notification-mute-controls" role="group" aria-label="Mute notifications">
            <button
              className="button button--quiet button--compact"
              disabled={scope === "global"}
              onClick={() => setMute(userId, scope, "one-hour")}
              type="button"
            >
              Mute for 1 hour
            </button>
            <button
              className="button button--quiet button--compact"
              disabled={scope === "global"}
              onClick={() => setMute(userId, scope, "eight-hours")}
              type="button"
            >
              Mute for 8 hours
            </button>
            <button
              className="button button--quiet button--compact"
              disabled={scope === "global"}
              onClick={() => setMute(userId, scope, "permanent")}
              type="button"
            >
              Mute until manually unmuted
            </button>
            <button
              className="button button--quiet button--compact"
              disabled={scope === "global" || !muteStatus}
              onClick={() => setMute(userId, scope, null)}
              type="button"
            >
              Unmute
            </button>
          </div>
          {muteStatus && (
            <p className="notification-mute-status" role="status" aria-live="polite">
              {muteStatus}
            </p>
          )}
        </div>
        {storageError && <p role="alert">Settings could not be saved on this device.</p>}
      </SettingsSection>
      <SettingsSection
        title="Sounds"
        description="Application sounds are always disabled during automated Electron runs."
      >
        <Toggle
          checked={testMode ? false : applicationSounds}
          description={
            testMode
              ? "Unavailable while deterministic test protections are active."
              : "Play restrained cues for incoming calls and completed uploads."
          }
          disabled={testMode}
          label="Application sounds"
          onChange={setApplicationSounds}
        />
      </SettingsSection>
    </>
  );
}

function DesktopSettings() {
  const services = useServices();
  const [preferences, setPreferences] = useState<DesktopPreferencesSnapshot | null>(null);
  const [storageError, setStorageError] = useState(false);

  useEffect(() => {
    let active = true;
    void services.platform
      .getDesktopPreferences()
      .then((value) => {
        if (active) setPreferences(value);
      })
      .catch(() => {
        if (active) setStorageError(true);
      });
    return () => {
      active = false;
    };
  }, [services.platform]);

  async function setCloseToTray(enabled: boolean) {
    setStorageError(false);
    try {
      setPreferences(await services.platform.setCloseToTray(enabled));
    } catch {
      setStorageError(true);
    }
  }

  return (
    <SettingsSection
      title="Window behavior"
      description="Choose what happens when you close the OrbitChat window."
    >
      <Toggle
        checked={preferences?.closeToTray ?? false}
        description="Keep OrbitChat running in the system tray instead of quitting."
        disabled={!preferences?.trayAvailable}
        label="Minimize to system tray on close"
        onChange={(enabled) => void setCloseToTray(enabled)}
      />
      {preferences && !preferences.trayAvailable && (
        <p role="status">System tray support is unavailable; closing the window quits OrbitChat.</p>
      )}
      {storageError && <p role="alert">Desktop settings could not be saved on this device.</p>}
    </SettingsSection>
  );
}

function AboutSettings() {
  const services = useServices();
  const workspace = useWorkspace();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [updateState, setUpdateState] = useState<UpdateState | null>(null);
  const [updateActionError, setUpdateActionError] = useState("");
  useEffect(() => {
    void services.platform.getAppInfo().then(setInfo);
    const unsubscribe = services.platform.onUpdateState(setUpdateState);
    void services.platform.getUpdateState().then(setUpdateState);
    return unsubscribe;
  }, [services.platform]);

  const runUpdateAction = async (action: () => Promise<UpdateState>): Promise<void> => {
    setUpdateActionError("");
    try {
      setUpdateState(await action());
    } catch {
      setUpdateActionError(
        "The update action failed. You can retry it without affecting the installed version.",
      );
    }
  };

  const updateBusy =
    updateState?.status === "checking" ||
    updateState?.status === "downloading" ||
    updateState?.status === "applying";
  const updateDistribution = updateState?.distribution ?? "unsupported";
  const distributionLabel = {
    "windows-nsis": "Windows NSIS",
    "linux-appimage": "Linux AppImage",
    "linux-deb": "Linux deb",
    "linux-pacman": "Arch pacman",
    development: "Development build",
    unsupported: "Unsupported installation",
  }[updateDistribution];
  const statusText = !updateState
    ? "Loading update status…"
    : updateState.status === "idle"
      ? "No update check has been completed."
      : updateState.status === "checking"
        ? "Checking the signed release source…"
        : updateState.status === "up-to-date"
          ? "OrbitChat is up to date."
          : updateState.status === "available"
            ? `Version ${updateState.availableVersion} is available.`
            : updateState.status === "downloading"
              ? `Downloading ${updateState.availableVersion} (${updateState.progressPercent}%).`
              : updateState.status === "downloaded"
                ? `Version ${updateState.availableVersion} is verified and ready.`
                : updateState.status === "ready-to-apply"
                  ? updateState.instruction
                  : updateState.status === "applying"
                    ? "Restarting OrbitChat to apply the verified update…"
                    : updateState.message;
  const applyLabel =
    updateDistribution === "windows-nsis"
      ? "Restart and install"
      : updateDistribution === "linux-appimage"
        ? "Show verified AppImage"
        : updateDistribution === "linux-deb"
          ? "Show verified deb"
          : "Show verified Arch package";

  const applyUpdate = async (): Promise<void> => {
    setUpdateActionError("");
    try {
      if (updateDistribution === "windows-nsis") await workspace.prepareForUpdate();
      setUpdateState(await services.platform.applyUpdate());
    } catch {
      setUpdateActionError(
        "OrbitChat could not prepare the update. The current installation is unchanged.",
      );
    }
  };

  return (
    <SettingsSection
      title="About OrbitChat"
      description="An original desktop community client for Windows and Linux."
    >
      <div className="about-card">
        <span className="brand-mark brand-mark--large" aria-hidden="true" />
        <div>
          <h3>OrbitChat</h3>
          <p>Version {info?.version ?? "…"}</p>
          <small>
            {info
              ? `${info.platform} · ${info.testMode ? "deterministic test adapter" : "production adapter"}`
              : "Reading application metadata…"}
          </small>
        </div>
      </div>
      <div className="settings-action-row settings-update">
        <span>
          <Download aria-hidden="true" />
          <span>
            <strong>Updates</strong>
            <small>
              Version {info?.version ?? "…"} · {distributionLabel}
            </small>
          </span>
        </span>
        <div className="settings-update__details">
          <p className="settings-update__status">{statusText}</p>
          {updateState?.status === "downloading" && (
            <progress
              aria-label={`Update download ${updateState.progressPercent}% complete`}
              max={100}
              value={updateState.progressPercent}
            />
          )}
          {updateState?.lastCheckedAt && (
            <small>Last checked {new Date(updateState.lastCheckedAt).toLocaleString()}</small>
          )}
          {updateState?.status === "failed" && <p role="alert">{updateState.message}</p>}
          {updateActionError && <p role="alert">{updateActionError}</p>}
          <div className="settings-update__actions">
            {updateState?.status === "downloading" ? (
              <button
                className="button button--quiet button--compact"
                onClick={() =>
                  void runUpdateAction(async () => {
                    await services.platform.cancelUpdate();
                    return services.platform.getUpdateState();
                  })
                }
                type="button"
              >
                <LoaderCircle aria-hidden="true" />
                Cancel download
              </button>
            ) : null}
            {updateState?.status === "available" && (
              <button
                className="button button--quiet button--compact"
                disabled={updateBusy}
                onClick={() => void runUpdateAction(() => services.platform.downloadUpdate())}
                type="button"
              >
                <Download aria-hidden="true" />
                Download
              </button>
            )}
            {updateState?.status === "ready-to-apply" && (
              <button
                className="button button--primary button--compact"
                disabled={updateBusy}
                onClick={() => void applyUpdate()}
                type="button"
              >
                <RotateCw aria-hidden="true" />
                {applyLabel}
              </button>
            )}
            {updateState?.status !== "applying" && (
              <button
                className="button button--quiet button--compact"
                disabled={updateBusy || !updateState}
                onClick={() => void runUpdateAction(() => services.platform.checkForUpdates())}
                type="button"
              >
                <RefreshCw aria-hidden="true" />
                {updateState?.status === "failed" ? "Retry check" : "Check for updates"}
              </button>
            )}
          </div>
        </div>
      </div>
      <div className="capability-list">
        <span>
          <ShieldCheck />
          Isolated Electron renderer
        </span>
        <span>
          <Palette />
          Original token-based visual system
        </span>
        <span>
          <Contrast />
          Accessible light and dark themes
        </span>
      </div>
      <MediaDiagnosticsPanel />
      <p className="legal-note">
        OrbitChat is Proprietary — All Rights Reserved and independent software. It does not use
        Discord branding, artwork, sounds, or proprietary interface assets.
      </p>
    </SettingsSection>
  );
}

export function SettingsView() {
  const { section = "account" } = useParams();
  const titles: Record<string, string> = {
    account: "My account",
    appearance: "Appearance",
    accessibility: "Accessibility",
    audio: "Voice & audio",
    video: "Video",
    notifications: "Notifications",
    desktop: "Desktop",
    about: "About",
  };
  let content: ReactNode;
  if (section === "appearance") content = <AppearanceSettings />;
  else if (section === "accessibility") content = <AccessibilitySettings />;
  else if (section === "audio" || section === "video") content = <DeviceSettings kind={section} />;
  else if (section === "notifications") content = <NotificationSettings />;
  else if (section === "desktop") content = <DesktopSettings />;
  else if (section === "about") content = <AboutSettings />;
  else content = <AccountSettings />;
  return (
    <main className="settings-view" id="main-content">
      <header className="settings-view__header">
        <p className="eyebrow">Preferences</p>
        <h1>{titles[section] ?? "My account"}</h1>
      </header>
      <div className="settings-view__content">{content}</div>
    </main>
  );
}
