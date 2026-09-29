import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { z } from "zod";

const storedPreferencesSchema = z.object({ closeToTray: z.boolean() }).strict();

export interface DesktopPreferences {
  closeToTray: boolean;
}

export interface DesktopPreferencesSnapshot extends DesktopPreferences {
  trayAvailable: boolean;
}

export class DesktopPreferencesStore {
  private preferences: DesktopPreferences = { closeToTray: false };

  public constructor(private readonly filePath: string) {}

  public async load(): Promise<void> {
    try {
      const raw: unknown = JSON.parse(await readFile(this.filePath, "utf8"));
      const parsed = storedPreferencesSchema.safeParse(raw);
      this.preferences = parsed.success ? parsed.data : { closeToTray: false };
    } catch {
      this.preferences = { closeToTray: false };
    }
  }

  public getCloseToTray(): boolean {
    return this.preferences.closeToTray;
  }

  public snapshot(trayAvailable: boolean): DesktopPreferencesSnapshot {
    return { ...this.preferences, trayAvailable };
  }

  public async setCloseToTray(
    closeToTray: boolean,
    trayAvailable: boolean,
  ): Promise<DesktopPreferencesSnapshot> {
    const next = { closeToTray };
    const directory = path.dirname(this.filePath);
    const temporaryPath = `${this.filePath}.${process.pid}.tmp`;
    await mkdir(directory, { recursive: true });
    try {
      await writeFile(temporaryPath, JSON.stringify(next), { mode: 0o600 });
      await rename(temporaryPath, this.filePath);
    } catch (error) {
      await rm(temporaryPath, { force: true }).catch(() => undefined);
      throw error;
    }
    this.preferences = next;
    return this.snapshot(trayAvailable);
  }
}
