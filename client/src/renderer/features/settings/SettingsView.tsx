import { MediaDiagnosticsPanel } from "./MediaDiagnosticsPanel";
import {
  Camera,
  Check,
  Contrast,
  KeyRound,
  Laptop,
  LogOut,
  Mic,
  Moon,
  Palette,
  ShieldCheck,
  Sun,
  Text,
} from "lucide-react";
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { useNavigate, useParams } from "react-router-dom";

import type { AppInfo } from "../../../shared/ipc";
import { Avatar } from "../../components/Avatar";
import type { MediaDevice } from "../../domain/models";
import { useServices } from "../../services/context";
import type { MediaTestSession } from "../../services/ports";
import { usePreferences, type Accent } from "../../state/preferences";
import { useWorkspace } from "../../state/workspace";
import { useNotifications } from "../../state/notifications";
import { defaultNotificationPolicy, type NotificationMode } from "../../domain/notifications";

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
  const [testing, setTesting] = useState(false);
  const [testPending, setTestPending] = useState(false);
  const [inputLevel, setInputLevel] = useState(0);
  const [cameraPreview, setCameraPreview] = useState<"off" | "starting" | "synthetic" | "stream">(
    "off",
  );
  const [deviceError, setDeviceError] = useState<string>();
  const [outputVolume, setOutputVolume] = useState(80);
  const [selected, setSelected] = useState(() => services.calls.getSnapshot().selectedDevices);
  const microphoneTest = useRef<MediaTestSession | null>(null);
  const cameraTest = useRef<MediaTestSession | null>(null);
  const cameraElement = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    void services.mediaDevices.listDevices().then((items) => setDevices(items));
  }, [services]);
  useEffect(
    () => () => {
      microphoneTest.current?.stop();
      cameraTest.current?.stop();
    },
    [],
  );
  const audioInputs = devices.filter((device) => device.kind === "audioinput");
  const outputs = devices.filter((device) => device.kind === "audiooutput");
  const cameras = devices.filter((device) => device.kind === "videoinput");
  async function selectDevice(deviceKind: MediaDevice["kind"], deviceId: string) {
    if (deviceKind === "audioinput" && microphoneTest.current) {
      microphoneTest.current.stop();
      microphoneTest.current = null;
      setTesting(false);
    }
    if (deviceKind === "videoinput" && cameraTest.current) {
      cameraTest.current.stop();
      cameraTest.current = null;
      setCameraPreview("off");
    }
    await services.calls.selectDevice(deviceKind, deviceId);
    setSelected(services.calls.getSnapshot().selectedDevices);
  }
  async function toggleMicrophoneTest() {
    if (microphoneTest.current) {
      microphoneTest.current.stop();
      microphoneTest.current = null;
      setTesting(false);
      return;
    }
    setDeviceError(undefined);
    setTestPending(true);
    try {
      microphoneTest.current = await services.mediaDevices.startMicrophoneTest(
        selected.microphoneId ?? audioInputs[0]?.id,
        setInputLevel,
      );
      setTesting(true);
    } catch (error) {
      setDeviceError(error instanceof Error ? error.message : "Microphone test could not start.");
    } finally {
      setTestPending(false);
    }
  }
  async function toggleCameraPreview() {
    if (cameraTest.current) {
      cameraTest.current.stop();
      cameraTest.current = null;
      setCameraPreview("off");
      return;
    }
    if (!cameraElement.current) return;
    setDeviceError(undefined);
    setCameraPreview("starting");
    try {
      cameraTest.current = await services.mediaDevices.startCameraPreview(
        selected.cameraId ?? cameras[0]?.id,
        cameraElement.current,
      );
      setCameraPreview(cameraTest.current.kind);
    } catch (error) {
      setCameraPreview("off");
      setDeviceError(error instanceof Error ? error.message : "Camera preview could not start.");
    }
  }
  if (kind === "audio")
    return (
      <>
        <SettingsSection
          title="Input device"
          description="The test meter uses a deterministic source during automated runs."
        >
          <label className="form-field">
            Microphone
            <select
              onChange={(event) => void selectDevice("audioinput", event.currentTarget.value)}
              value={selected.microphoneId ?? audioInputs[0]?.id ?? ""}
            >
              {audioInputs.map((device) => (
                <option key={device.id} value={device.id}>
                  {device.label}
                </option>
              ))}
            </select>
          </label>
          <div className="device-test">
            <button
              className="button button--quiet button--compact"
              disabled={testPending}
              onClick={() => void toggleMicrophoneTest()}
              type="button"
            >
              <Mic size={16} />
              {testPending ? "Starting…" : testing ? "Stop test" : "Test microphone"}
            </button>
            <span className="input-meter">
              <i style={{ width: `${Math.round(inputLevel * 100)}%` }} />
            </span>
            <span aria-live="polite">
              {testing ? `Input level ${Math.round(inputLevel * 100)} percent` : "Test stopped"}
            </span>
          </div>
          {deviceError && <p role="alert">{deviceError}</p>}
        </SettingsSection>
        <SettingsSection
          title="Output device"
          description="Output selection is applied where Chromium and the operating system support it."
        >
          <label className="form-field">
            Speakers or headphones
            <select
              onChange={(event) => void selectDevice("audiooutput", event.currentTarget.value)}
              value={selected.speakerId ?? outputs[0]?.id ?? ""}
            >
              {outputs.map((device) => (
                <option key={device.id} value={device.id}>
                  {device.label}
                </option>
              ))}
            </select>
          </label>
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
            value={selected.cameraId ?? cameras[0]?.id ?? ""}
          >
            {cameras.map((device) => (
              <option key={device.id} value={device.id}>
                {device.label}
              </option>
            ))}
          </select>
        </label>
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
  const { policies, updatePolicy, setOverride, storageError } = useNotifications();
  const userId = state.session!.user.id;
  const policy = policies[userId] ?? defaultNotificationPolicy;
  const [scope, setScope] = useState("global");
  const [testMode, setTestMode] = useState(true);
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

function AboutSettings() {
  const services = useServices();
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    void services.platform.getAppInfo().then(setInfo);
  }, [services]);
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
    about: "About",
  };
  let content: ReactNode;
  if (section === "appearance") content = <AppearanceSettings />;
  else if (section === "accessibility") content = <AccessibilitySettings />;
  else if (section === "audio" || section === "video") content = <DeviceSettings kind={section} />;
  else if (section === "notifications") content = <NotificationSettings />;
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
