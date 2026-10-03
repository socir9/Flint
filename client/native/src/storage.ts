import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { homedir } from "node:os";
import type { MessageDraftStorage } from "../../src/renderer/features/messages/draft-store";

export function dataDirectory(): string {
  return (
    process.env.ORBITCHAT_NATIVE_DATA_DIR ??
    join(
      process.platform === "win32"
        ? (process.env.APPDATA ?? homedir())
        : (process.env.XDG_DATA_HOME ?? join(homedir(), ".local/share")),
      "orbitchat-native",
    )
  );
}

// Drafts/preferences only. Credentials belong in the OS keyring.
export class FilePreferences implements MessageDraftStorage {
  private values: Record<string, string> = {};
  private timer: ReturnType<typeof setTimeout> | undefined;
  constructor(
    private readonly path = join(dataDirectory(), "preferences.json"),
    private readonly onError: (error: unknown) => void = (error) =>
      console.error("Could not save native preferences:", error),
  ) {
    try {
      const parsed: unknown = JSON.parse(readFileSync(path, "utf8"));
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed))
        this.values = Object.fromEntries(
          Object.entries(parsed).filter(
            (entry): entry is [string, string] => typeof entry[1] === "string",
          ),
        );
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
  }
  getItem(key: string): string | null {
    return this.values[key] ?? null;
  }
  setItem(key: string, value: string): void {
    this.values[key] = value;
    this.schedule();
  }
  removeItem(key: string): void {
    delete this.values[key];
    this.schedule();
  }
  private schedule(): void {
    if (this.timer) return;
    this.timer = setTimeout(() => {
      this.timer = undefined;
      try {
        this.flush();
      } catch (error) {
        this.onError(error);
      }
    }, 300);
  }
  flush(): void {
    if (this.timer) clearTimeout(this.timer);
    this.timer = undefined;
    mkdirSync(dirname(this.path), { recursive: true, mode: 0o700 });
    const temporary = `${this.path}.${process.pid}.tmp`;
    writeFileSync(temporary, JSON.stringify(this.values), { mode: 0o600 });
    renameSync(temporary, this.path);
  }
}
