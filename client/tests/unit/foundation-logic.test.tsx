import { renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { OrbitChatPlatformApi } from "../../src/shared/ipc";
import { isElectronTestMode, isTestTrayEnabled } from "../../src/main/environment";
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

  it("rejects credential-bearing external URLs and exercises root validation errors", () => {
    expect(isAllowedExternalUrl("https://user:password@orbitchat.example/help")).toBe(false);
    expect(() => parsePayload(saveFileRequestSchema, null)).toThrow(ValidationError);
    expect(
      parsePayload(saveFileRequestSchema, { suggestedName: "safe.txt", bytes: new Uint8Array() }),
    ).toEqual({ suggestedName: "safe.txt", bytes: new Uint8Array() });
  });
});
