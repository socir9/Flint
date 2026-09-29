import { renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { lstatSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { tmpdir } from "node:os";
import path from "node:path";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import {
  getFreshPackageStartupSmokeProfileIdentity,
  isElectronTestMode,
  isPackageStartupSmokeMode,
  isPackageStartupSmokeProfileIdentityUnchanged,
  isTestTrayEnabled,
  PACKAGE_STARTUP_SMOKE_ARGUMENT,
  PACKAGE_STARTUP_SMOKE_MARKER,
  PACKAGE_STARTUP_SMOKE_PROFILE_ENV,
  packageStartupSmokeMarkerContent,
} from "../../src/main/environment";
import { assertTrustedIpcSender, isAllowedExternalUrl } from "../../src/main/security";
import {
  ServiceProvider,
  createDefaultServices,
  useServices,
} from "../../src/renderer/services/context";
import { platformApi } from "../../src/renderer/services/platform";
import { usePreferences } from "../../src/renderer/state/preferences";
import { useUiStore } from "../../src/renderer/state/ui";
import { saveFileRequestSchema } from "../../src/shared/ipc";
import { parsePayload, ValidationError } from "../../src/shared/validation";

afterEach(() => {
  delete window.orbitChat;
  usePreferences.setState({
    theme: "dark",
    accent: "mint",
    reducedMotion: false,
    extraContrast: false,
    textScale: 1,
  });
  useUiStore.setState({ announcement: "" });
});

function createStartupSmokeFixture() {
  const root = mkdtempSync(path.join(tmpdir(), "orbitchat-smoke-fixture-"));
  const resources = path.join(root, "resources");
  const profile = mkdtempSync(path.join(tmpdir(), "orbitchat-package-startup-smoke-"));
  const buildId = randomUUID();
  mkdirSync(resources);
  writeFileSync(
    path.join(resources, PACKAGE_STARTUP_SMOKE_MARKER),
    packageStartupSmokeMarkerContent(buildId),
  );
  return {
    buildId,
    root,
    profile,
    resources,
    productionUserData: path.join(root, "production-profile"),
    cleanup: () => {
      rmSync(root, { recursive: true, force: true });
      rmSync(profile, { recursive: true, force: true });
    },
  };
}

describe("M0 portable foundation logic", () => {
  it("provides a deterministic browser platform fallback", async () => {
    const api = platformApi();
    await expect(api.getAppInfo()).resolves.toMatchObject({ name: "OrbitChat", testMode: true });
    await expect(api.getSessionStatus()).resolves.toEqual({
      hasPersistentSession: false,
      protectedStorageAvailable: false,
    });
    await expect(api.clearSession()).resolves.toBeUndefined();
    await expect(
      api.pickFiles({ purpose: "attachment", multiple: false, accept: [] }),
    ).resolves.toEqual([]);
    await expect(
      api.readFileChunk({ id: "10000000-0000-4000-8000-000000000001", offset: 0, length: 1 }),
    ).resolves.toEqual(new Uint8Array());
    await expect(
      api.saveFile({ suggestedName: "note.txt", bytes: new Uint8Array() }),
    ).resolves.toEqual({
      status: "saved",
    });
    await expect(api.showNotification({ title: "Hello", body: "World" })).resolves.toBe(false);
    await expect(
      api.listScreenSources({ thumbnailWidth: 320, thumbnailHeight: 180 }),
    ).resolves.toEqual([]);
    await expect(
      api.selectScreenSource({ sourceId: "screen:test", systemAudioRequested: false }),
    ).resolves.toBe(false);
    await expect(api.openExternal({ url: "https://orbitchat.example" })).resolves.toBe(false);
  });

  it("prefers the injected Electron platform API", () => {
    const injected = { marker: true } as unknown as OrbitChatPlatformApi;
    window.orbitChat = injected;
    expect(platformApi()).toBe(injected);
    expect(createDefaultServices().platform).toBe(injected);
  });

  it("provides services to consumers and rejects a missing provider", () => {
    const services = createDefaultServices();
    const wrapper = ({ children }: { children: React.ReactNode }) => (
      <ServiceProvider value={services}>{children}</ServiceProvider>
    );
    expect(renderHook(() => useServices(), { wrapper }).result.current).toBe(services);
    expect(() => renderHook(() => useServices())).toThrow("ServiceProvider is missing");
  });

  it("applies bounded visual preferences and announcements", () => {
    const preferences = usePreferences.getState();
    preferences.setTheme("light");
    preferences.setAccent("violet");
    preferences.setReducedMotion(true);
    preferences.setExtraContrast(true);
    preferences.setTextScale(2);
    expect(usePreferences.getState()).toMatchObject({
      theme: "light",
      accent: "violet",
      reducedMotion: true,
      extraContrast: true,
      textScale: 1.35,
    });
    usePreferences.getState().setTextScale(0.1);
    expect(usePreferences.getState().textScale).toBe(0.9);
    useUiStore.getState().announce("Connection restored");
    expect(useUiStore.getState().announcement).toBe("Connection restored");
  });

  it("validates test-mode and IPC sender branches", () => {
    expect(isElectronTestMode(false, { ELECTRON_TEST_MODE: "1" })).toBe(true);
    expect(isElectronTestMode(false, { ELECTRON_TEST_MODE: "0" })).toBe(false);
    expect(isElectronTestMode(true, { ELECTRON_TEST_MODE: "1" })).toBe(false);
    expect(
      isTestTrayEnabled(false, {
        ELECTRON_TEST_MODE: "1",
        CI: "1",
        ORBITCHAT_TEST_TRAY: "1",
      }),
    ).toBe(true);
    expect(
      isTestTrayEnabled(true, {
        ELECTRON_TEST_MODE: "1",
        CI: "1",
        ORBITCHAT_TEST_TRAY: "1",
      }),
    ).toBe(false);
    const trusted = new Set(["file:///app/index.html"]);
    const trustedEvent = { senderFrame: { url: "file:///app/index.html#/home" } };
    expect(() => assertTrustedIpcSender(trustedEvent as never, trusted)).not.toThrow();
    expect(() => assertTrustedIpcSender({ senderFrame: null }, trusted)).toThrow("Untrusted");
    expect(() =>
      assertTrustedIpcSender({ senderFrame: { url: "file:///app/other.html" } } as never, trusted),
    ).toThrow("Untrusted");
  });

  it("keeps packaged startup smoke separate and requires every runtime guard", () => {
    const fixture = createStartupSmokeFixture();
    try {
      const environment = { [PACKAGE_STARTUP_SMOKE_PROFILE_ENV]: fixture.profile };
      const requested = [PACKAGE_STARTUP_SMOKE_ARGUMENT];
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          environment,
        ),
      ).toBe(true);
      expect(
        isPackageStartupSmokeMode(
          false,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          environment,
        ),
      ).toBe(false);
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          { ...environment, ELECTRON_TEST_MODE: "1" },
        ),
      ).toBe(false);
      expect(
        isPackageStartupSmokeMode(
          true,
          path.join(fixture.root, "missing-resources"),
          fixture.productionUserData,
          requested,
          fixture.buildId,
          environment,
        ),
      ).toBe(false);
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          [],
          fixture.buildId,
          { ...environment, ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1" },
        ),
      ).toBe(false);
      writeFileSync(
        path.join(fixture.resources, PACKAGE_STARTUP_SMOKE_MARKER),
        packageStartupSmokeMarkerContent(randomUUID()),
      );
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          { ...environment, ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1" },
        ),
      ).toBe(false);
      writeFileSync(
        path.join(fixture.resources, PACKAGE_STARTUP_SMOKE_MARKER),
        packageStartupSmokeMarkerContent(fixture.buildId),
      );
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          { ...environment, ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1" },
        ),
      ).toBe(true);
      expect(lstatSync(fixture.profile).isSymbolicLink()).toBe(false);
    } finally {
      fixture.cleanup();
    }
  });

  it("rejects startup smoke for symlinked, reused, and production user data paths", () => {
    const fixture = createStartupSmokeFixture();
    const realProfile = mkdtempSync(path.join(tmpdir(), "orbitchat-real-profile-"));
    const symlinkedProfile = path.join(tmpdir(), "orbitchat-package-startup-smoke-" + randomUUID());
    try {
      symlinkSync(realProfile, symlinkedProfile, process.platform === "win32" ? "junction" : "dir");
      const requested = [PACKAGE_STARTUP_SMOKE_ARGUMENT];
      const check = (profile: string) =>
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          { [PACKAGE_STARTUP_SMOKE_PROFILE_ENV]: profile },
        );

      expect(check(symlinkedProfile)).toBe(false);
      writeFileSync(path.join(fixture.profile, "reused"), "data");
      expect(check(fixture.profile)).toBe(false);
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.profile,
          requested,
          fixture.buildId,
          { [PACKAGE_STARTUP_SMOKE_PROFILE_ENV]: fixture.profile },
        ),
      ).toBe(false);
      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          requested,
          fixture.buildId,
          { ORBITCHAT_PACKAGE_STARTUP_SMOKE: "1" },
        ),
      ).toBe(false);
    } finally {
      rmSync(symlinkedProfile, { force: true, recursive: true });
      rmSync(realProfile, { force: true, recursive: true });
      fixture.cleanup();
    }
  });

  it("rejects a marker lookup redirected through a symlink or junction", () => {
    const fixture = createStartupSmokeFixture();
    const markerPath = path.join(fixture.resources, PACKAGE_STARTUP_SMOKE_MARKER);
    const redirectedResources = path.join(fixture.root, "redirected-resources");
    try {
      rmSync(markerPath);
      mkdirSync(redirectedResources);
      writeFileSync(
        path.join(redirectedResources, PACKAGE_STARTUP_SMOKE_MARKER),
        packageStartupSmokeMarkerContent(fixture.buildId),
      );
      symlinkSync(
        redirectedResources,
        markerPath,
        process.platform === "win32" ? "junction" : "dir",
      );

      expect(
        isPackageStartupSmokeMode(
          true,
          fixture.resources,
          fixture.productionUserData,
          [PACKAGE_STARTUP_SMOKE_ARGUMENT],
          fixture.buildId,
          { [PACKAGE_STARTUP_SMOKE_PROFILE_ENV]: fixture.profile },
        ),
      ).toBe(false);
    } finally {
      fixture.cleanup();
    }
  });

  it("detects a profile path replaced after its initial validation", () => {
    const fixture = createStartupSmokeFixture();
    const replacement = mkdtempSync(path.join(tmpdir(), "orbitchat-replacement-profile-"));
    try {
      const identity = getFreshPackageStartupSmokeProfileIdentity(
        fixture.profile,
        fixture.productionUserData,
      );
      expect(identity).not.toBeNull();
      expect(
        isPackageStartupSmokeProfileIdentityUnchanged(
          fixture.profile,
          fixture.productionUserData,
          identity,
        ),
      ).toBe(true);

      rmSync(fixture.profile, { recursive: true });
      symlinkSync(replacement, fixture.profile, process.platform === "win32" ? "junction" : "dir");
      expect(
        isPackageStartupSmokeProfileIdentityUnchanged(
          fixture.profile,
          fixture.productionUserData,
          identity,
        ),
      ).toBe(false);
    } finally {
      rmSync(replacement, { recursive: true, force: true });
      fixture.cleanup();
    }
  });

  it("rejects credential-bearing external URLs and exercises root validation errors", () => {
    expect(isAllowedExternalUrl("https://user:password@orbitchat.example/help")).toBe(false);
    expect(() => parsePayload(saveFileRequestSchema, null)).toThrow(ValidationError);
    expect(
      parsePayload(saveFileRequestSchema, { suggestedName: "safe.txt", bytes: new Uint8Array() }),
    ).toEqual({ suggestedName: "safe.txt", bytes: new Uint8Array() });
  });
});
