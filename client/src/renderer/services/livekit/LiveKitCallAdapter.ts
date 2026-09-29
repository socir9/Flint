import type { MediaDiagnostics } from "./media-capabilities";
import type {
  CallParticipant,
  CallResourceType,
  CallSnapshot,
  MediaDevice,
  MicrophoneProcessingPreferences,
  UserProfile,
} from "../../domain/models";
import type { CallService, MediaTokensService } from "../ports";
import type { OrbitChatPlatformApi } from "../../../shared/ipc";
import { loadBrowserLiveKitDriver } from "./browser-driver";
import { BrowserMediaDevicesService } from "./BrowserMediaDevicesService";
import { DevicePreferences, deviceKey, resolveDevices, validDeviceId } from "./device-selection";
import {
  defaultMicrophoneProcessing,
  MicrophoneGate,
  MicrophoneProcessingStore,
} from "./microphone-processing";
import type { MediaDevicesService } from "../ports";
import type {
  MediaDriverParticipant,
  MediaRoomDriver,
  MediaRoomDriverLoader,
  ScreenCaptureOptions,
} from "./driver";

function initialSnapshot(): CallSnapshot {
  return {
    status: "idle",
    resourceType: null,
    resourceId: null,
    participants: [],
    microphoneEnabled: false,
    inputLevel: 0,
    inputAvailable: false,
    gateActive: false,
    pushToTalkSupported: false,
    pushToTalkActive: false,
    microphoneProcessing: { ...defaultMicrophoneProcessing },
    deafened: false,
    cameraEnabled: false,
    screenShare: {
      status: "idle",
      systemAudioRequested: false,
      systemAudioActive: false,
      quality: "balanced",
      frameRate: 30,
    },
    selectedDevices: {},
    preferredDevices: {},
  };
}

function initials(displayName: string): string {
  return displayName
    .split(/\s+/u)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
}

function metadataProfile(metadata: string | undefined): Partial<UserProfile> {
  if (!metadata) return {};
  try {
    const value: unknown = JSON.parse(metadata);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const record = value as Record<string, unknown>;
    return {
      ...(typeof record.displayName === "string" && record.displayName.length <= 80
        ? { displayName: record.displayName }
        : {}),
      ...(typeof record.username === "string" && record.username.length <= 64
        ? { username: record.username }
        : {}),
      ...(typeof record.bio === "string" && record.bio.length <= 240 ? { bio: record.bio } : {}),
    };
  } catch {
    return {};
  }
}

export function mapMediaParticipant(participant: MediaDriverParticipant): CallParticipant {
  const metadata = metadataProfile(participant.metadata);
  const displayName = metadata.displayName ?? participant.name ?? participant.identity;
  const user: UserProfile = {
    id: participant.identity || participant.id,
    username: metadata.username ?? participant.identity,
    displayName,
    initials: initials(displayName) || "?",
    bio: metadata.bio ?? "",
    status: "online",
  };
  return {
    id: participant.id,
    user,
    isLocal: participant.isLocal,
    microphone: participant.microphoneEnabled ? "on" : "muted",
    camera: participant.cameraEnabled ? "on" : "off",
    screenShare: participant.screenShareEnabled ? "on" : "off",
    speaking: participant.isSpeaking,
    connectionQuality: participant.connectionQuality,
  };
}

export function isAllowedMediaUrl(candidate: string, allowedOrigins: ReadonlySet<string>): boolean {
  try {
    const url = new URL(candidate);
    return (
      url.protocol === "wss:" && !url.username && !url.password && allowedOrigins.has(url.origin)
    );
  } catch {
    return false;
  }
}

export class LiveKitCallAdapter implements CallService {
  private snapshot = initialSnapshot();
  private readonly listeners = new Set<(snapshot: CallSnapshot) => void>();
  private driver: MediaRoomDriver | null = null;
  private unsubscribeDriver: (() => void) | null = null;
  private leaving = false;
  private pendingLeave: Promise<void> | null = null;
  private generation = 0;
  private accountId: string | null = null;
  private readonly preferences = new DevicePreferences();
  private readonly processing = new MicrophoneProcessingStore();
  private readonly gate = new MicrophoneGate();
  private gateDesired = false;
  private inputSwitching = false;
  private microphoneWanted = false;
  private pushToTalkHeld = false;
  private deafenWanted = false;
  private stopMicrophoneMonitor: (() => void) | null = null;
  private gateQueue: Promise<void> = Promise.resolve();
  private processingQueue: Promise<void> = Promise.resolve();
  private processingChange = false;
  private deviceQueue: Promise<void> = Promise.resolve();
  private cameraWanted = false;
  private screenShareOperation = 0;
  private screenSharePublication: Promise<void> = Promise.resolve();
  private screenSharePublicationGeneration = -1;

  public constructor(
    private readonly tokens: MediaTokensService,
    private readonly platform: OrbitChatPlatformApi,
    private readonly loadDriver: MediaRoomDriverLoader = () => loadBrowserLiveKitDriver(platform),
    private readonly allowedMediaOrigins: ReadonlySet<string> = new Set([
      "wss://media.orbitchat.example",
    ]),
    private readonly mediaDevices: MediaDevicesService = new BrowserMediaDevicesService(),
  ) {
    mediaDevices.onDevicesChanged?.(() => {
      void this.refreshDevices();
    });
  }

  public setAccount(accountId: string | null): void {
    if (this.accountId === accountId) return;
    this.generation += 1;
    this.stopMicrophoneMonitor?.();
    this.stopMicrophoneMonitor = null;
    this.gate.reset();
    this.gateDesired = false;
    this.processingChange = false;
    this.microphoneWanted = false;
    this.pushToTalkHeld = false;
    this.deafenWanted = false;
    this.cameraWanted = false;
    if (this.driver)
      void this.leave()
        .catch(() => undefined)
        .finally(() => {
          if (this.accountId === accountId) void this.refreshDevices();
        });
    this.accountId = accountId;
    this.preferences.setAccount(accountId);
    this.processing.setAccount(accountId);
    this.publish({
      selectedDevices: {},
      preferredDevices: this.preferences.get(),
      microphoneProcessing: this.processing.get(),
      deafened: false,
      inputLevel: 0,
      inputAvailable: false,
      gateActive: false,
      pushToTalkSupported: false,
      pushToTalkActive: false,
    });
    void this.refreshDevices();
  }

  private queueDeviceChange(task: () => Promise<void>): Promise<void> {
    const pending = this.deviceQueue.then(task, task);
    this.deviceQueue = pending.catch(() => undefined);
    return pending;
  }

  private async restoreWantedCamera(driver: MediaRoomDriver, deviceId?: string): Promise<void> {
    if (
      !this.cameraWanted ||
      driver
        .getParticipants()
        .some((participant) => participant.isLocal && participant.cameraEnabled)
    )
      return;
    if (!(await driver.setCameraEnabled(true, deviceId))) throw new Error("Camera unavailable");
    if (!this.cameraWanted && driver === this.driver) await driver.setCameraEnabled(false);
  }

  private async switchInputDevice(
    driver: MediaRoomDriver,
    generation: number,
    switchDevice: () => Promise<void>,
  ): Promise<void> {
    this.inputSwitching = true;
    this.gateDesired = false;
    this.pushToTalkHeld = false;
    let gateClosed = false;
    try {
      await this.gateQueue;
      if (driver !== this.driver || generation !== this.generation) return;
      await driver.setMicrophoneGate?.(false);
      gateClosed = true;
      if (driver !== this.driver || generation !== this.generation) return;
      this.publish({ gateActive: false, pushToTalkActive: false, inputLevel: 0 });
      await switchDevice();
    } finally {
      this.inputSwitching = false;
      if (driver === this.driver && generation === this.generation) {
        if (gateClosed && driver.monitorMicrophone && this.microphoneWanted) {
          this.monitorInput(driver, generation);
          await this.restoreUnmonitoredInput(driver, generation);
        }
      }
    }
  }

  public refreshDevices(): Promise<void> {
    const accountId = this.accountId;
    const generation = this.generation;
    return this.queueDeviceChange(async () => {
      if (accountId !== this.accountId || generation !== this.generation) return;
      let devices: MediaDevice[];
      try {
        devices = await this.mediaDevices.listDevices();
      } catch {
        if (accountId === this.accountId && generation === this.generation)
          this.publish({ networkWarning: "Media devices could not be listed." });
        return;
      }
      if (accountId !== this.accountId || generation !== this.generation) return;
      const supported = this.mediaDevices.supportsOutputSelection?.() ?? false;
      const effective = resolveDevices(this.preferences.get(), devices, supported);
      for (const kind of ["audioinput", "audiooutput", "videoinput"] as const) {
        if (accountId !== this.accountId || generation !== this.generation) return;
        const key = deviceKey[kind];
        const id = effective[key];
        if (
          this.driver &&
          this.snapshot.status === "connected" &&
          id !== this.snapshot.selectedDevices[key] &&
          (id || this.snapshot.selectedDevices[key])
        ) {
          const driver = this.driver;
          let switchAttempted = false;
          const switchWithFallback = async () => {
            switchAttempted = true;
            try {
              if (!(await driver.switchDevice(kind, id ?? "default")))
                throw new Error("Device unavailable");
              if (kind === "videoinput") await this.restoreWantedCamera(driver, id);
            } catch {
              if (accountId !== this.accountId || generation !== this.generation) return;
              let defaultSelected = false;
              if (id && id !== "default") {
                try {
                  defaultSelected = await driver.switchDevice(kind, "default");
                  if (defaultSelected && kind === "videoinput")
                    await this.restoreWantedCamera(driver);
                } catch {
                  // Keep the preference; the device can reappear on a later refresh.
                }
              }
              if (accountId !== this.accountId || generation !== this.generation) return;
              if (defaultSelected) {
                delete effective[key];
                this.publish({
                  networkWarning: "A media device changed. Using the system default.",
                });
              } else {
                const previous = this.snapshot.selectedDevices[key];
                if (previous) effective[key] = previous;
                else delete effective[key];
                this.publish({
                  networkWarning:
                    "A media device could not be switched. Check device availability.",
                });
              }
            }
          };
          if (kind === "audioinput") {
            try {
              await this.switchInputDevice(driver, generation, switchWithFallback);
            } catch {
              if (accountId !== this.accountId || generation !== this.generation) return;
              if (!switchAttempted) {
                const previous = this.snapshot.selectedDevices[key];
                if (previous) effective[key] = previous;
                else delete effective[key];
              }
              this.publish({
                networkWarning: "A media device could not be switched. Check device availability.",
              });
            }
          } else await switchWithFallback();
        }
      }
      if (accountId !== this.accountId || generation !== this.generation) return;
      this.publish({ selectedDevices: effective, preferredDevices: this.preferences.get() });
      this.refreshParticipants();
    });
  }

  public async getDiagnostics(): Promise<MediaDiagnostics | null> {
    return (await this.driver?.getDiagnostics?.()) ?? null;
  }

  private publish(patch: Partial<CallSnapshot>): void {
    this.snapshot = { ...this.snapshot, ...patch };
    const copy = this.getSnapshot();
    this.listeners.forEach((listener) => listener(copy));
  }

  private withoutDevice(kind: MediaDevice["kind"]): CallSnapshot["selectedDevices"] {
    const selected = { ...this.snapshot.selectedDevices };
    delete selected[deviceKey[kind]];
    return selected;
  }

  private refreshParticipants(): void {
    if (!this.driver) return;
    const participants = this.driver.getParticipants().map(mapMediaParticipant);
    const local = participants.find((participant) => participant.isLocal);
    this.publish({
      participants,
      microphoneEnabled: local?.microphone === "on",
      cameraEnabled: local?.camera === "on",
    });
  }

  private onMicrophoneLevel(
    driver: MediaRoomDriver,
    generation: number,
    level: number | null,
  ): void {
    if (driver !== this.driver || generation !== this.generation) return;
    if (level === null) {
      this.stopMicrophoneMonitor?.();
      this.stopMicrophoneMonitor = null;
      this.gate.reset();
      this.gateDesired = false;
      this.pushToTalkHeld = false;
      this.publish({
        pushToTalkActive: false,
        inputAvailable: false,
        inputLevel: 0,
        gateActive: false,
        processingSupport: { noiseSuppression: false, echoCancellation: false },
        processingApplied: { noiseSuppression: false, echoCancellation: false },
      });
      if (this.processing.get().pushToTalkEnabled)
        void this.setPushToTalk(false).catch(() => undefined);
      return;
    }
    const preferences = this.processing.get();
    const result = preferences.pushToTalkEnabled
      ? { active: false }
      : this.gate.sample(level, preferences);
    const wanted =
      this.snapshot.status === "connected" &&
      this.microphoneWanted &&
      this.snapshot.microphoneEnabled &&
      !this.snapshot.deafened &&
      !this.processingChange &&
      !this.inputSwitching &&
      (preferences.pushToTalkEnabled ? this.pushToTalkHeld : result.active);
    this.gateDesired = wanted;
    const rounded = Math.round(level * 100) / 100;
    if (rounded !== this.snapshot.inputLevel) this.publish({ inputLevel: rounded });
    if (wanted === this.snapshot.gateActive || !driver.setMicrophoneGate) return;
    const pending = this.gateQueue.then(async () => {
      if (driver !== this.driver || generation !== this.generation) return;
      const active =
        this.snapshot.status === "connected" &&
        this.microphoneWanted &&
        this.snapshot.microphoneEnabled &&
        !this.snapshot.deafened &&
        !this.processingChange &&
        !this.inputSwitching &&
        (this.processing.get().pushToTalkEnabled ? this.pushToTalkHeld : this.gateDesired);
      if (active === this.snapshot.gateActive) return;
      await driver.setMicrophoneGate?.(active);
      if (driver === this.driver && generation === this.generation)
        this.publish({
          gateActive: active,
          pushToTalkActive: active && this.processing.get().pushToTalkEnabled,
        });
    });
    this.gateQueue = pending.catch(() => {
      if (driver === this.driver && generation === this.generation)
        this.publish({ networkWarning: "Microphone activation could not be changed." });
    });
  }

  private monitorInput(driver: MediaRoomDriver, generation: number): void {
    this.stopMicrophoneMonitor?.();
    this.gate.reset();
    this.gateDesired = false;
    this.stopMicrophoneMonitor =
      driver.monitorMicrophone?.((level) => this.onMicrophoneLevel(driver, generation, level)) ??
      null;
    this.publish({
      inputAvailable: this.stopMicrophoneMonitor !== null,
      inputLevel: 0,
      gateActive: false,
      pushToTalkActive: false,
    });
  }

  private async restoreUnmonitoredInput(
    driver: MediaRoomDriver,
    generation: number,
  ): Promise<void> {
    if (this.stopMicrophoneMonitor) return;
    const pending = this.gateQueue.then(async () => {
      if (
        driver !== this.driver ||
        generation !== this.generation ||
        this.snapshot.status !== "connected" ||
        !this.microphoneWanted ||
        !this.snapshot.microphoneEnabled ||
        this.deafenWanted
      )
        return;
      if (this.processing.get().pushToTalkEnabled && !this.pushToTalkHeld) return;
      await driver.setMicrophoneGate?.(true);
      if (
        driver === this.driver &&
        generation === this.generation &&
        this.snapshot.status === "connected" &&
        this.microphoneWanted &&
        !this.deafenWanted
      )
        this.publish({ gateActive: true, networkWarning: "Microphone monitoring is unavailable." });
    });
    this.gateQueue = pending.catch(() => undefined);
    await pending;
  }

  public setMicrophoneProcessing(patch: Partial<MicrophoneProcessingPreferences>): Promise<void> {
    const accountId = this.accountId;
    const generation = this.generation;
    const pending = this.processingQueue.then(async () => {
      if (accountId !== this.accountId || generation !== this.generation) return;
      await this.updateMicrophoneProcessing(patch);
    });
    this.processingQueue = pending.catch(() => undefined);
    return pending;
  }

  private async updateMicrophoneProcessing(
    patch: Partial<MicrophoneProcessingPreferences>,
  ): Promise<void> {
    const before = this.processing.get();
    if (!this.processing.update(patch)) return;
    const after = this.processing.get();
    if (
      ("pushToTalkEnabled" in patch && before.pushToTalkEnabled !== after.pushToTalkEnabled) ||
      "pushToTalkShortcut" in patch
    ) {
      this.pushToTalkHeld = false;
      this.publish({ pushToTalkActive: false });
    }
    const driver = this.driver;
    const generation = this.generation;
    const changesDsp = "noiseSuppression" in patch || "echoCancellation" in patch;
    if (changesDsp && driver?.applyMicrophoneProcessing && this.snapshot.status === "connected") {
      this.processingChange = true;
      this.gateDesired = false;
      try {
        await this.gateQueue;
        if (driver !== this.driver || generation !== this.generation) return;
        await driver.setMicrophoneGate?.(false);
        if (driver !== this.driver || generation !== this.generation) return;
        this.publish({ gateActive: false });
        const result = await driver.applyMicrophoneProcessing(this.processing.get());
        if (driver !== this.driver || generation !== this.generation) return;
        const rejected = (["noiseSuppression", "echoCancellation"] as const).some(
          (key) =>
            (key in patch && !result.support[key]) || (result.support[key] && !result.applied[key]),
        );
        if (rejected) {
          this.processing.update(before);
          await driver.applyMicrophoneProcessing(before);
          this.publish({ networkWarning: "Microphone processing is unavailable on this device." });
        } else {
          this.publish({ processingSupport: result.support, processingApplied: result.applied });
        }
      } catch {
        if (driver !== this.driver || generation !== this.generation) return;
        this.processing.update(before);
        this.publish({ networkWarning: "Microphone processing could not be changed." });
      } finally {
        if (driver === this.driver && generation === this.generation) this.processingChange = false;
      }
    }
    if (driver !== this.driver || generation !== this.generation) return;
    this.gate.reset();
    this.gateDesired = false;
    if (
      !changesDsp &&
      driver?.setMicrophoneGate &&
      (this.snapshot.status === "connected" || this.snapshot.status === "reconnecting")
    ) {
      await this.gateQueue;
      if (driver !== this.driver || generation !== this.generation) return;
      try {
        await driver.setMicrophoneGate(false);
      } catch (error) {
        if (!before.pushToTalkEnabled && !after.pushToTalkEnabled) throw error;
        this.microphoneWanted = false;
        this.pushToTalkHeld = false;
        this.gateDesired = false;
        try {
          const microphoneEnabled = await driver.setMicrophoneEnabled(
            false,
            undefined,
            this.processing.get(),
          );
          if (driver !== this.driver || generation !== this.generation) return;
          const microphoneDisabled = !microphoneEnabled;
          if (microphoneDisabled) this.gate.reset();
          this.publish({
            microphoneProcessing: this.processing.get(),
            microphoneEnabled,
            ...(microphoneDisabled ? { gateActive: false } : {}),
            pushToTalkActive: false,
            networkWarning: microphoneDisabled
              ? "Push-to-talk gate failed; the microphone was muted."
              : "Push-to-talk gate and microphone could not be closed. Leave the call to stop transmission.",
          });
          this.refreshParticipants();
        } catch {
          if (driver !== this.driver || generation !== this.generation) return;
          this.publish({
            microphoneProcessing: this.processing.get(),
            pushToTalkActive: false,
            networkWarning:
              "Push-to-talk gate and microphone could not be closed. Leave the call to stop transmission.",
          });
        }
        return;
      }
    }
    if (driver === this.driver && generation === this.generation) {
      this.publish({ microphoneProcessing: this.processing.get(), gateActive: false });
      if (driver?.monitorMicrophone && this.microphoneWanted)
        await this.restoreUnmonitoredInput(driver, generation);
    }
  }

  public async setPushToTalk(active: boolean): Promise<void> {
    const preferences = this.processing.get();
    if (!preferences.pushToTalkEnabled) {
      this.pushToTalkHeld = false;
      return;
    }
    const driver = this.driver;
    const generation = this.generation;
    if (!driver?.setMicrophoneGate) {
      this.pushToTalkHeld = false;
      this.publish({ pushToTalkActive: false });
      return;
    }
    const eligible =
      this.snapshot.status === "connected" &&
      this.microphoneWanted &&
      this.snapshot.microphoneEnabled &&
      this.snapshot.inputAvailable === true &&
      !this.deafenWanted &&
      !this.snapshot.deafened &&
      !this.processingChange &&
      !this.inputSwitching;
    this.pushToTalkHeld = active && eligible;
    this.gateDesired = this.pushToTalkHeld;
    const pending = this.gateQueue.then(async () => {
      if (driver !== this.driver || generation !== this.generation) return;
      const transmit =
        this.processing.get().pushToTalkEnabled &&
        this.pushToTalkHeld &&
        this.snapshot.status === "connected" &&
        this.microphoneWanted &&
        this.snapshot.microphoneEnabled &&
        this.snapshot.inputAvailable === true &&
        !this.deafenWanted &&
        !this.snapshot.deafened &&
        !this.processingChange &&
        !this.inputSwitching;
      if (!transmit || transmit !== this.snapshot.gateActive)
        await driver.setMicrophoneGate?.(transmit);
      if (driver === this.driver && generation === this.generation)
        this.publish({
          gateActive: transmit,
          pushToTalkActive: transmit,
          networkWarning: undefined,
        });
    });
    this.gateQueue = pending.catch(async () => {
      this.pushToTalkHeld = false;
      this.gateDesired = false;
      if (driver === this.driver && generation === this.generation) {
        this.microphoneWanted = false;
        try {
          const microphoneEnabled = await driver.setMicrophoneEnabled(
            false,
            undefined,
            this.processing.get(),
          );
          if (driver !== this.driver || generation !== this.generation) return;
          this.publish({
            microphoneEnabled,
            gateActive: microphoneEnabled,
            pushToTalkActive: false,
            networkWarning: microphoneEnabled
              ? "Push-to-talk gate and microphone could not be closed. Leave the call to stop transmission."
              : "Push-to-talk gate failed; the microphone was muted.",
          });
          this.refreshParticipants();
        } catch {
          if (driver !== this.driver || generation !== this.generation) return;
          this.publish({
            gateActive: true,
            pushToTalkActive: false,
            networkWarning: "Push-to-talk gate failed; leave the call to stop transmission.",
          });
        }
      }
    });
    await pending;
  }

  private handleDriverEvent(
    event: Parameters<MediaRoomDriver["subscribe"]>[0] extends (value: infer Value) => void
      ? Value
      : never,
  ): void {
    if (event === "reconnecting") {
      this.gateDesired = false;
      this.gate.reset();
      this.pushToTalkHeld = false;
      if (this.processing.get().pushToTalkEnabled && this.driver?.setMicrophoneGate)
        void this.setPushToTalk(false).catch(() => undefined);
      this.stopMicrophoneMonitor?.();
      this.stopMicrophoneMonitor = null;
      this.publish({
        status: "reconnecting",
        gateActive: false,
        pushToTalkActive: false,
        inputLevel: 0,
        inputAvailable: false,
        networkWarning: "Media connection interrupted.",
      });
      return;
    }
    if (event === "reconnected") {
      this.gateDesired = false;
      this.gate.reset();
      this.pushToTalkHeld = false;
      this.publish({ status: "connected", gateActive: false });
      if (this.driver?.monitorMicrophone && this.microphoneWanted) {
        this.monitorInput(this.driver, this.generation);
        if (!this.stopMicrophoneMonitor)
          this.publish({ networkWarning: "Microphone monitoring is unavailable after reconnect." });
      }
      this.refreshParticipants();
      return;
    }
    if (event === "disconnected") {
      this.gateDesired = false;
      this.pushToTalkHeld = false;
      if (this.processing.get().pushToTalkEnabled && this.driver?.setMicrophoneGate)
        void this.setPushToTalk(false).catch(() => undefined);
      if (!this.leaving)
        this.publish({
          status: "failed",
          gateActive: false,
          pushToTalkActive: false,
          networkWarning: "The media room disconnected.",
        });
      return;
    }
    this.refreshParticipants();
  }

  public getSnapshot(): CallSnapshot {
    return structuredClone(this.snapshot);
  }

  public subscribe(listener: (snapshot: CallSnapshot) => void): () => void {
    this.listeners.add(listener);
    listener(this.getSnapshot());
    return () => this.listeners.delete(listener);
  }

  public async join(
    resourceId: string,
    resourceType: CallResourceType = "voice_channel",
  ): Promise<void> {
    const accountId = this.accountId;
    let generation = ++this.generation;
    this.cameraWanted = false;
    if (this.driver || this.pendingLeave) {
      const pending = this.leave().catch(() => undefined);
      generation = this.generation;
      await pending;
      if (accountId !== this.accountId || generation !== this.generation) return;
    }
    let joiningDriver: MediaRoomDriver | null = null;
    this.publish({ status: "joining", resourceType, resourceId });
    try {
      const token = await this.tokens.getMediaToken(resourceId, resourceType);
      if (generation !== this.generation) return;
      if (!isAllowedMediaUrl(token.url, this.allowedMediaOrigins))
        throw new Error("Media URL is outside the configured allowlist");
      const driver = await this.loadDriver();
      joiningDriver = driver;
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      this.driver = driver;
      this.unsubscribeDriver = driver.subscribe((event) => this.handleDriverEvent(event));
      await driver.connect(token.url, token.token);
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      await this.refreshDevices();
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      const outputId = this.snapshot.selectedDevices.speakerId;
      if (outputId) {
        try {
          if (!(await driver.switchDevice("audiooutput", outputId)))
            throw new Error("Output unavailable");
        } catch {
          if (generation !== this.generation) {
            await driver.disconnect();
            return;
          }
          let defaultSelected = false;
          try {
            defaultSelected = await driver.switchDevice("audiooutput", "default");
          } catch {
            defaultSelected = false;
          }
          if (generation !== this.generation) {
            await driver.disconnect();
            return;
          }
          this.publish({
            selectedDevices: this.withoutDevice("audiooutput"),
            networkWarning: defaultSelected
              ? "Selected output is unavailable. Using the system default."
              : "Selected output could not be switched. Check device availability.",
          });
        }
      }
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      let microphoneEnabled = false;
      let networkWarning: string | undefined;
      try {
        microphoneEnabled = await driver.setMicrophoneEnabled(
          true,
          this.snapshot.selectedDevices.microphoneId,
          this.processing.get(),
        );
      } catch {
        if (generation !== this.generation) {
          await driver.disconnect();
          return;
        }
        try {
          microphoneEnabled = await driver.setMicrophoneEnabled(
            true,
            undefined,
            this.processing.get(),
          );
          if (generation !== this.generation) {
            await driver.disconnect();
            return;
          }
          this.publish({ selectedDevices: this.withoutDevice("audioinput") });
        } catch {
          networkWarning = "Connected without a microphone. Check device permission and selection.";
        }
      }
      if (generation !== this.generation) {
        await driver.disconnect();
        return;
      }
      this.publish({
        status: "connected",
        microphoneEnabled,
        pushToTalkSupported: typeof driver.setMicrophoneGate === "function",
        pushToTalkActive: false,
        ...(networkWarning ? { networkWarning } : {}),
      });
      this.microphoneWanted = microphoneEnabled;
      this.pushToTalkHeld = false;
      this.gate.reset();
      this.gateDesired = false;
      if (microphoneEnabled && driver.monitorMicrophone && driver.setMicrophoneGate) {
        try {
          await driver.setMicrophoneGate(false);
          if (generation !== this.generation) {
            await driver.disconnect();
            return;
          }
          this.monitorInput(driver, generation);
          await this.restoreUnmonitoredInput(driver, generation);
          const result = await driver.applyMicrophoneProcessing?.(this.processing.get());
          if (result && generation === this.generation)
            this.publish({ processingSupport: result.support, processingApplied: result.applied });
        } catch {
          if (generation === this.generation)
            this.publish({
              inputAvailable: false,
              networkWarning: "Microphone activation is unavailable.",
            });
        }
      }
      this.refreshParticipants();
    } catch {
      if (generation !== this.generation) {
        await joiningDriver?.disconnect().catch(() => undefined);
        return;
      }
      await joiningDriver?.disconnect().catch(() => undefined);
      this.unsubscribeDriver?.();
      this.unsubscribeDriver = null;
      this.driver = null;
      this.publish({ status: "failed", networkWarning: "Could not join the media room." });
    }
  }

  public async leave(): Promise<void> {
    if (this.pendingLeave) return this.pendingLeave;
    this.generation += 1;
    this.stopMicrophoneMonitor?.();
    this.stopMicrophoneMonitor = null;
    this.gate.reset();
    this.gateDesired = false;
    this.processingChange = false;
    this.microphoneWanted = false;
    this.pushToTalkHeld = false;
    this.deafenWanted = false;
    this.cameraWanted = false;
    this.leaving = true;
    const driver = this.driver;
    const unsubscribe = this.unsubscribeDriver;
    const pending = (async () => {
      try {
        await driver?.disconnect();
      } finally {
        unsubscribe?.();
        if (this.driver === driver) {
          this.unsubscribeDriver = null;
          this.driver = null;
          const { selectedDevices, preferredDevices } = this.snapshot;
          this.snapshot = {
            ...initialSnapshot(),
            selectedDevices,
            ...(preferredDevices ? { preferredDevices } : {}),
            microphoneProcessing: this.processing.get(),
          };
          this.publish({});
          this.leaving = false;
        }
      }
    })();
    this.pendingLeave = pending;
    try {
      await pending;
    } finally {
      if (this.pendingLeave === pending) this.pendingLeave = null;
    }
  }

  public async setMicrophone(enabled: boolean): Promise<void> {
    const driver = this.driver;
    if (!driver || this.snapshot.status !== "connected") return;
    const accountId = this.accountId;
    const generation = this.generation;
    const deviceId = this.snapshot.selectedDevices.microphoneId;
    const isCurrent = () =>
      driver === this.driver && accountId === this.accountId && generation === this.generation;
    if (enabled && (this.deafenWanted || this.snapshot.deafened)) return;
    if (!enabled) {
      this.pushToTalkHeld = false;
      this.gateDesired = false;
    }
    const previous = this.microphoneWanted;
    this.microphoneWanted = enabled;
    let gateCloseFailed = false;
    try {
      if ((!enabled || !previous) && driver.setMicrophoneGate) {
        try {
          await this.gateQueue;
          if (!isCurrent()) return;
          await driver.setMicrophoneGate(false);
        } catch (error) {
          if (enabled) throw error;
          gateCloseFailed = true;
        }
      }
      const active = await driver.setMicrophoneEnabled(enabled, deviceId, this.processing.get());
      if (!isCurrent()) return;
      if (enabled) {
        await driver.setMicrophoneGate?.(false);
        this.gate.reset();
        this.gateDesired = false;
        if (driver.monitorMicrophone && !this.stopMicrophoneMonitor)
          this.monitorInput(driver, generation);
      }
      if (!enabled)
        this.publish({
          gateActive: gateCloseFailed && active,
          inputLevel: 0,
          pushToTalkActive: false,
        });
      this.publish({
        microphoneEnabled: active,
        networkWarning: gateCloseFailed
          ? active
            ? "Push-to-talk gate and microphone could not be closed. Leave the call to stop transmission."
            : "Push-to-talk gate could not close; the microphone was muted."
          : !enabled && active
            ? "The microphone could not be muted."
            : undefined,
      });
      this.refreshParticipants();
      if (enabled && driver.monitorMicrophone)
        await this.restoreUnmonitoredInput(driver, generation);
    } catch {
      if (!isCurrent()) return;
      if (enabled && deviceId) {
        try {
          const active = await driver.setMicrophoneEnabled(true, undefined, this.processing.get());
          if (!isCurrent()) return;
          this.publish({
            microphoneEnabled: active,
            selectedDevices: this.withoutDevice("audioinput"),
            networkWarning: "Selected microphone is unavailable. Using the system default.",
          });
          this.refreshParticipants();
          return;
        } catch {
          if (!isCurrent()) return;
        }
      }
      this.microphoneWanted = previous;
      this.publish(
        !enabled
          ? {
              ...(gateCloseFailed ? { gateActive: true } : {}),
              pushToTalkActive: false,
              networkWarning: gateCloseFailed
                ? "Push-to-talk gate and microphone could not be closed. Leave the call to stop transmission."
                : "The microphone could not be muted.",
            }
          : { networkWarning: "The microphone change did not complete." },
      );
    }
  }

  public async setDeafened(deafened: boolean): Promise<void> {
    const driver = this.driver;
    const accountId = this.accountId;
    const generation = this.generation;
    this.deafenWanted = deafened;
    if (deafened && (this.snapshot.microphoneEnabled || this.microphoneWanted))
      await this.setMicrophone(false);
    if (driver !== this.driver || accountId !== this.accountId || generation !== this.generation)
      return;
    if (this.deafenWanted === deafened) this.publish({ deafened });
  }

  public async setCamera(enabled: boolean): Promise<void> {
    const driver = this.driver;
    if (!driver || this.snapshot.status !== "connected") return;
    this.cameraWanted = enabled;
    const accountId = this.accountId;
    const generation = this.generation;
    const deviceId = this.snapshot.selectedDevices.cameraId;
    const isCurrent = () =>
      driver === this.driver && accountId === this.accountId && generation === this.generation;
    try {
      const active = await driver.setCameraEnabled(enabled, deviceId);
      if (!isCurrent()) return;
      this.publish({ cameraEnabled: active, networkWarning: undefined });
      this.refreshParticipants();
    } catch {
      if (!isCurrent()) return;
      if (enabled && deviceId) {
        try {
          const active = await driver.setCameraEnabled(true);
          if (!isCurrent()) return;
          this.publish({
            cameraEnabled: active,
            selectedDevices: this.withoutDevice("videoinput"),
            networkWarning: "Selected camera is unavailable. Using the system default.",
          });
          this.refreshParticipants();
          return;
        } catch {
          if (!isCurrent()) return;
        }
      }
      this.publish({ networkWarning: "The camera change did not complete." });
    }
  }

  public async selectDevice(kind: MediaDevice["kind"], deviceId: string): Promise<void> {
    if (!validDeviceId(deviceId)) return;
    const accountId = this.accountId;
    const generation = this.generation;
    const isCurrent = () => accountId === this.accountId && generation === this.generation;
    await this.queueDeviceChange(async () => {
      if (!isCurrent()) return;
      if (kind === "audiooutput" && !this.mediaDevices.supportsOutputSelection?.()) {
        this.publish({ networkWarning: "Output selection is unavailable on this device." });
        return;
      }
      let devices: MediaDevice[];
      try {
        devices = await this.mediaDevices.listDevices();
      } catch {
        if (isCurrent()) this.publish({ networkWarning: "Media devices could not be listed." });
        return;
      }
      if (!isCurrent()) return;
      if (!devices.some((device) => device.kind === kind && device.id === deviceId)) {
        this.publish({ networkWarning: "The selected device is not available." });
        return;
      }
      const driver = this.driver;
      if (driver && this.snapshot.status === "connected") {
        try {
          let selected = false;
          if (kind === "audioinput") {
            await this.switchInputDevice(driver, generation, async () => {
              selected = await driver.switchDevice(kind, deviceId);
            });
          } else selected = await driver.switchDevice(kind, deviceId);
          if (!isCurrent() || driver !== this.driver) return;
          if (!selected) {
            this.publish({ networkWarning: "The selected device is not available." });
            return;
          }
        } catch {
          if (isCurrent() && driver === this.driver)
            this.publish({ networkWarning: "The selected device disappeared." });
          return;
        }
      }
      if (!isCurrent()) return;
      this.preferences.select(kind, deviceId);
      if (kind === "audioinput" && driver?.monitorMicrophone && this.microphoneWanted) {
        const result = await driver.applyMicrophoneProcessing?.(this.processing.get());
        if (result && isCurrent())
          this.publish({ processingSupport: result.support, processingApplied: result.applied });
      }
      this.publish({
        selectedDevices: { ...this.snapshot.selectedDevices, [deviceKey[kind]]: deviceId },
        preferredDevices: this.preferences.get(),
        networkWarning: undefined,
      });
    });
  }

  public async startScreenShare(input: {
    sourceId: string;
    sourceName: string;
    systemAudioRequested: boolean;
    systemAudioAvailable: boolean;
    quality: "balanced" | "detail" | "motion";
    frameRate: 15 | 30 | 60;
  }): Promise<void> {
    const driver = this.driver;
    if (!driver || this.snapshot.status !== "connected") return;
    const accountId = this.accountId;
    const generation = this.generation;
    const operation = ++this.screenShareOperation;
    const isCurrent = () =>
      driver === this.driver &&
      accountId === this.accountId &&
      generation === this.generation &&
      operation === this.screenShareOperation;
    this.publish({
      screenShare: {
        ...this.snapshot.screenShare,
        status: "starting",
        systemAudioRequested: input.systemAudioRequested,
        systemAudioActive: false,
        quality: input.quality,
        frameRate: input.frameRate,
      },
    });
    const options: ScreenCaptureOptions = {
      audio: input.systemAudioRequested && input.systemAudioAvailable,
      quality: input.quality,
      frameRate: input.frameRate,
    };
    let finishPublication: (() => void) | undefined;
    let attemptedPublication = false;
    try {
      const selected = await this.platform.selectScreenSource({
        sourceId: input.sourceId,
        systemAudioRequested: options.audio,
      });
      if (!isCurrent()) return;
      if (!selected) throw new Error("Screen source expired");
      const previousPublication =
        this.screenSharePublicationGeneration === generation
          ? this.screenSharePublication
          : Promise.resolve();
      this.screenSharePublicationGeneration = generation;
      this.screenSharePublication = new Promise<void>((resolve) => {
        finishPublication = resolve;
      });
      await previousPublication;
      if (!isCurrent()) return;
      let result;
      try {
        attemptedPublication = true;
        result = await driver.setScreenShareEnabled(true, options);
        if (!isCurrent()) return;
      } catch (error) {
        if (!isCurrent()) return;
        if (!options.audio) throw error;
        const videoOnlySelected = await this.platform.selectScreenSource({
          sourceId: input.sourceId,
          systemAudioRequested: false,
        });
        if (!isCurrent()) return;
        if (!videoOnlySelected) throw error;
        result = await driver.setScreenShareEnabled(true, { ...options, audio: false });
        if (!isCurrent()) return;
      }
      if (!result.videoActive) throw new Error("Screen video track was not published");
      this.publish({
        screenShare: {
          status: "active",
          sourceId: input.sourceId,
          sourceName: input.sourceName,
          systemAudioRequested: input.systemAudioRequested,
          systemAudioActive: result.audioActive,
          quality: input.quality,
          frameRate: input.frameRate,
        },
        ...(input.systemAudioRequested && !result.audioActive
          ? { networkWarning: "Screen video is live, but system audio could not be published." }
          : { networkWarning: undefined }),
      });
      this.refreshParticipants();
    } catch (error) {
      if (!isCurrent()) return;
      // A driver may have created a local track before publication failed.
      try {
        await driver.setScreenShareEnabled(false, options);
      } catch {
        /* Best-effort teardown. */
      }
      if (!isCurrent()) return;
      const denied = error instanceof Error && error.name === "NotAllowedError";
      this.publish({
        screenShare: {
          ...this.snapshot.screenShare,
          status: "failed",
          systemAudioActive: false,
          error: denied
            ? "Screen sharing was cancelled or denied. Choose Share Screen to try again."
            : input.sourceId === "screen:portal"
              ? "Screen sharing could not start. Check that PipeWire and your desktop portal are running, then try again."
              : "Screen sharing could not start.",
        },
      });
    } finally {
      if (
        attemptedPublication &&
        !isCurrent() &&
        (driver !== this.driver || (accountId === this.accountId && generation === this.generation))
      ) {
        await driver.setScreenShareEnabled(false, options).catch(() => undefined);
      }
      finishPublication?.();
    }
  }

  public async stopScreenShare(): Promise<void> {
    const driver = this.driver;
    const accountId = this.accountId;
    const generation = this.generation;
    const operation = ++this.screenShareOperation;
    const isCurrent = () =>
      driver === this.driver &&
      accountId === this.accountId &&
      generation === this.generation &&
      operation === this.screenShareOperation;
    const previousPublication =
      this.screenSharePublicationGeneration === generation
        ? this.screenSharePublication
        : Promise.resolve();
    this.screenSharePublicationGeneration = generation;
    const stopping = (async () => {
      if (driver) {
        try {
          await driver.setScreenShareEnabled(false, {
            audio: false,
            quality: this.snapshot.screenShare.quality,
            frameRate: this.snapshot.screenShare.frameRate,
          });
        } catch {
          if (!isCurrent()) return;
          this.publish({ networkWarning: "The screen track ended unexpectedly." });
        }
      }
      if (!isCurrent()) return;
      this.publish({
        screenShare: {
          status: "idle",
          systemAudioRequested: false,
          systemAudioActive: false,
          quality: this.snapshot.screenShare.quality,
          frameRate: this.snapshot.screenShare.frameRate,
        },
      });
      this.refreshParticipants();
    })();
    this.screenSharePublication = Promise.all([previousPublication, stopping]).then(
      () => undefined,
    );
    await stopping;
  }

  public attachTrack(
    participantId: string,
    source: "microphone" | "camera" | "screen-share",
    element: HTMLMediaElement,
  ): () => void {
    if (source === "microphone") element.muted = this.snapshot.deafened;
    return this.driver?.attachTrack(participantId, source, element) ?? (() => undefined);
  }
}
