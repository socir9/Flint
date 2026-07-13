import { chmod } from "node:fs/promises";
import path from "node:path";

export default async function afterPack(context) {
  if (context.electronPlatformName !== "linux") return;
  await chmod(path.join(context.appOutDir, "chrome-sandbox"), 0o4755);
}
