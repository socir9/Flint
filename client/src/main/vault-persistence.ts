import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import type { VaultPersistence } from "./token-vault.js";

export class FileVaultPersistence implements VaultPersistence {
  public constructor(private readonly filePath: string) {}

  public async exists(): Promise<boolean> {
    try {
      await readFile(this.filePath);
      return true;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
      throw error;
    }
  }

  public async read(): Promise<Uint8Array> {
    return readFile(this.filePath);
  }

  public async write(value: Uint8Array): Promise<void> {
    await mkdir(path.dirname(this.filePath), { recursive: true });
    await writeFile(this.filePath, value, { mode: 0o600 });
  }

  public async remove(): Promise<void> {
    await rm(this.filePath, { force: true });
  }
}
