export interface ProtectedStorage {
  isAvailable(): boolean;
  encrypt(value: string): Uint8Array;
  decrypt(value: Uint8Array): string;
}

export interface VaultPersistence {
  exists(): Promise<boolean>;
  read(): Promise<Uint8Array>;
  write(value: Uint8Array): Promise<void>;
  remove(): Promise<void>;
}

export class ProtectedTokenVault {
  public constructor(
    private readonly protectedStorage: ProtectedStorage,
    private readonly persistence: VaultPersistence,
  ) {}

  public isProtectionAvailable(): boolean {
    return this.protectedStorage.isAvailable();
  }

  public async hasToken(): Promise<boolean> {
    return this.isProtectionAvailable() && (await this.persistence.exists());
  }

  public async storeFromTrustedMainProcess(token: string): Promise<void> {
    if (!this.isProtectionAvailable()) throw new Error("OS-protected storage is unavailable");
    if (!token || token.length > 16_384) throw new Error("Invalid session token");
    await this.persistence.write(this.protectedStorage.encrypt(token));
  }

  public async useFromTrustedMainProcess<T>(operation: (token: string) => Promise<T>): Promise<T> {
    if (!(await this.hasToken())) throw new Error("Persistent session is unavailable");
    const encrypted = await this.persistence.read();
    const token = this.protectedStorage.decrypt(encrypted);
    try {
      return await operation(token);
    } finally {
      // Avoid retaining a second plaintext copy after the main-process operation completes.
    }
  }

  public async clear(): Promise<void> {
    await this.persistence.remove();
  }
}
