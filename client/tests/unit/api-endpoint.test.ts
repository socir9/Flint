import { describe, expect, it } from "vitest";

import {
  developmentApiBaseUrl,
  productionApiBaseUrl,
  resolveApiBaseUrl,
  resolveMediaOrigins,
  resolveRendererCspSources,
} from "../../src/shared/api-endpoint";
import { ApiClient } from "../../src/renderer/services/api/ApiClient";

describe("OrbitChat API endpoint configuration", () => {
  it("keeps development media allowlist and renderer CSP aligned", () => {
    const sources = resolveRendererCspSources("development");
    for (const origin of resolveMediaOrigins("development"))
      expect(sources.connect).toContain(origin);
  });

  it("uses the configured exact media origin without inheriting production on staging", () => {
    expect([...resolveMediaOrigins("production")]).toEqual(["wss://ghostdrive.zapto.org:9447"]);
    expect(resolveMediaOrigins("production").has("wss://ghostdrive.zapto.org:9445")).toBe(false);
    expect([...resolveMediaOrigins("production", "https://staging.example.test/api/v1")]).toEqual(
      [],
    );
    expect([
      ...resolveMediaOrigins(
        "production",
        "https://staging.example.test/api/v1",
        '["wss://media.staging.example.test","https://storage.staging.example.test"]',
      ),
    ]).toEqual(["wss://media.staging.example.test"]);
  });

  it("keeps development and test defaults on local HTTP", () => {
    expect(resolveApiBaseUrl("development")).toBe(developmentApiBaseUrl);
    expect(resolveApiBaseUrl("test")).toBe(developmentApiBaseUrl);
    expect(resolveApiBaseUrl("development", "http://127.0.0.1:8010/api/v1")).toBe(
      "http://127.0.0.1:8010/api/v1/",
    );
  });

  it("uses the official HTTPS endpoint by default and normalizes its trailing slash", () => {
    expect(resolveApiBaseUrl("production")).toBe(productionApiBaseUrl);
    expect(resolveApiBaseUrl("production", "https://ghostdrive.zapto.org/api/v1")).toBe(
      productionApiBaseUrl,
    );
  });

  it.each([
    "http://ghostdrive.zapto.org/api/v1/",
    "http://127.0.0.1:8000/api/v1/",
    "https://127.0.0.1/api/v1/",
    "https://localhost/api/v1/",
    "https://user:pass@ghostdrive.zapto.org/api/v1/",
    "https://ghostdrive.zapto.org/api/v1/?token=secret",
  ])("rejects unsafe production API URL %s", (baseUrl) => {
    expect(() => resolveApiBaseUrl("production", baseUrl)).toThrow();
  });

  it("permits credential-free HTTPS staging overrides", () => {
    expect(resolveApiBaseUrl("production", "https://staging.example.test/api/v1")).toBe(
      "https://staging.example.test/api/v1/",
    );
    expect(resolveRendererCspSources("production", "https://staging.example.test/api/v1")).toEqual({
      connect: ["https://staging.example.test", "wss://staging.example.test"],
      images: ["https://staging.example.test"],
    });
  });

  it("derives the production WebSocket URL from the configured API base", () => {
    const client = new ApiClient({
      baseUrl: resolveApiBaseUrl("production"),
      platform: {} as never,
    });
    expect(client.realtimeUrl()).toBe("wss://ghostdrive.zapto.org/api/v1/realtime");
  });

  it("builds production CSP origins without localhost and validates extra TLS service origins", () => {
    expect(resolveRendererCspSources("production")).toEqual({
      connect: [
        "https://ghostdrive.zapto.org",
        "wss://ghostdrive.zapto.org",
        "https://ghostdrive.zapto.org:9443",
        "wss://ghostdrive.zapto.org:9447",
      ],
      images: ["https://ghostdrive.zapto.org", "https://ghostdrive.zapto.org:9443"],
    });
    expect(
      resolveRendererCspSources(
        "production",
        undefined,
        '["https://storage.example.test","wss://media.example.test"]',
      ),
    ).toEqual({
      connect: [
        "https://ghostdrive.zapto.org",
        "wss://ghostdrive.zapto.org",
        "https://storage.example.test",
        "wss://media.example.test",
      ],
      images: ["https://ghostdrive.zapto.org", "https://storage.example.test"],
    });
    expect(() =>
      resolveRendererCspSources("production", undefined, '["http://ghostdrive.zapto.org"]'),
    ).toThrow(/secure origin/u);
  });

  it("keeps the selected LiveKit origin exact and excludes stale ports", () => {
    const sources = resolveRendererCspSources("production");

    expect(
      sources.connect.filter((origin) => origin.startsWith("wss://ghostdrive.zapto.org:")),
    ).toEqual(["wss://ghostdrive.zapto.org:9447"]);
    expect(sources.connect).not.toContain("wss://ghostdrive.zapto.org:9445");
  });
});
