import { describe, expect, it, vi } from "vitest";

import {
  ProtectedTokenVault,
  type ProtectedStorage,
  type VaultPersistence,
} from "../../src/main/token-vault";

function fixture(available = true) {
  let bytes: Uint8Array | undefined;
  const protectedStorage: ProtectedStorage = {
    isAvailable: () => available,
    encrypt: (value) => new TextEncoder().encode(`encrypted:${value}`),
    decrypt: (value) => new TextDecoder().decode(value).replace("encrypted:", ""),
  };
  const persistence: VaultPersistence = {
    exists: async () => bytes !== undefined,
    read: async () => {
      if (!bytes) throw new Error("missing");
      return bytes;
    },
    write: async (value) => {
      bytes = value;
    },
    remove: async () => {
      bytes = undefined;
    },
  };
  return { vault: new ProtectedTokenVault(protectedStorage, persistence), inspect: () => bytes };
}

describe("protected token boundary", () => {
  it("encrypts persistent material and only uses plaintext inside a trusted main operation", async () => {
    const { vault, inspect } = fixture();
    await vault.storeFromTrustedMainProcess("refresh-secret");
    expect(new TextDecoder().decode(inspect())).toBe("encrypted:refresh-secret");
    const operation = vi.fn(async (token: string) => token.length);
    await expect(vault.useFromTrustedMainProcess(operation)).resolves.toBe(14);
    expect(operation).toHaveBeenCalledWith("refresh-secret");
  });

  it("clears the protected record", async () => {
    const { vault } = fixture();
    await vault.storeFromTrustedMainProcess("token");
    await expect(vault.hasToken()).resolves.toBe(true);
    await vault.clear();
    await expect(vault.hasToken()).resolves.toBe(false);
  });

  it("fails closed when OS protection is unavailable", async () => {
    const { vault } = fixture(false);
    expect(vault.isProtectionAvailable()).toBe(false);
    await expect(vault.storeFromTrustedMainProcess("token")).rejects.toThrow("unavailable");
    await expect(vault.hasToken()).resolves.toBe(false);
  });

  it("rejects empty, oversized, and missing tokens", async () => {
    const { vault } = fixture();
    await expect(vault.storeFromTrustedMainProcess("")).rejects.toThrow("Invalid");
    await expect(vault.storeFromTrustedMainProcess("x".repeat(16_385))).rejects.toThrow("Invalid");
    await expect(vault.useFromTrustedMainProcess(async () => undefined)).rejects.toThrow(
      "unavailable",
    );
  });
});
