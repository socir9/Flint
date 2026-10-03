import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { open, stat } from "node:fs/promises";
import { basename, extname } from "node:path";
import { randomUUID } from "node:crypto";
import {
  filePickerRequestSchema,
  readFileChunkRequestSchema,
  saveFileRequestSchema,
  type FilePickerRequest,
  type ReadFileChunkRequest,
  type SaveFileRequest,
} from "../../src/shared/ipc";

const execute = promisify(execFile);
const types: Record<string, string> = {
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".txt": "text/plain",
  ".pdf": "application/pdf",
  ".webm": "audio/webm",
  ".ogg": "audio/ogg",
  ".wav": "audio/wav",
  ".mp3": "audio/mpeg",
};

export class NativeFiles {
  private handles = new Map<string, string>();
  constructor(
    private readonly choose: (
      save: boolean,
      multiple: boolean,
      name?: string,
    ) => Promise<string[]> = (save, multiple, name) => this.dialog(save, multiple, name),
  ) {}
  async pickFiles(input: FilePickerRequest) {
    const request = filePickerRequestSchema.parse(input);
    const paths = await this.choose(false, request.multiple);
    const files = [];
    for (const path of paths) {
      const metadata = await stat(path);
      if (!metadata.isFile()) continue;
      const id = randomUUID();
      this.handles.set(id, path);
      files.push({
        id,
        name: basename(path),
        size: metadata.size,
        type: types[extname(path).toLowerCase()] ?? "application/octet-stream",
        lastModified: metadata.mtimeMs,
      });
    }
    while (this.handles.size > 128) this.handles.delete(this.handles.keys().next().value!);
    return files;
  }
  async readFileChunk(input: ReadFileChunkRequest): Promise<Uint8Array> {
    const request = readFileChunkRequestSchema.parse(input);
    const path = this.handles.get(request.id);
    if (!path) throw new Error("Unknown native file handle");
    const file = await open(path, "r");
    try {
      const bytes = Buffer.alloc(request.length);
      const result = await file.read(bytes, 0, request.length, request.offset);
      return bytes.subarray(0, result.bytesRead);
    } finally {
      await file.close();
    }
  }
  async saveFile(input: SaveFileRequest): Promise<{ status: "saved" | "cancelled" }> {
    const request = saveFileRequestSchema.parse(input);
    const [path] = await this.choose(true, false, basename(request.suggestedName));
    if (!path) return { status: "cancelled" };
    const file = await open(path, "w", 0o600);
    try {
      await file.writeFile(request.bytes);
    } finally {
      await file.close();
    }
    return { status: "saved" };
  }
  clear(): void {
    this.handles.clear();
  }
  private async dialog(save: boolean, multiple: boolean, name = ""): Promise<string[]> {
    try {
      if (process.platform === "linux") {
        const args = [
          "--file-selection",
          "--title=OrbitChat",
          ...(save ? ["--save", "--confirm-overwrite", `--filename=${name}`] : []),
          ...(multiple ? ["--multiple", "--separator=\n"] : []),
        ];
        const { stdout } = await execute("zenity", args, { maxBuffer: 65536 });
        return stdout.trimEnd().split("\n").filter(Boolean);
      }
      if (process.platform === "win32") {
        const script = `Add-Type -AssemblyName System.Windows.Forms; $dialog = New-Object System.Windows.Forms.${save ? "SaveFileDialog" : "OpenFileDialog"}; ${save ? "$dialog.FileName = $env:ORBITCHAT_SAVE_NAME;" : `$dialog.Multiselect = $${multiple ? "true" : "false"};`} if ($dialog.ShowDialog() -eq 'OK') { ConvertTo-Json -Compress -InputObject @($dialog.FileNames) }`;
        const { stdout } = await execute(
          "powershell.exe",
          ["-NoProfile", "-STA", "-Command", script],
          { env: { ...process.env, ORBITCHAT_SAVE_NAME: name }, maxBuffer: 65536 },
        );
        return stdout.trim() ? (JSON.parse(stdout) as string[]) : [];
      }
      throw new Error("Native file dialogs are unavailable on this platform.");
    } catch (error) {
      if ((error as { code?: number }).code === 1) return [];
      throw error;
    }
  }
}
