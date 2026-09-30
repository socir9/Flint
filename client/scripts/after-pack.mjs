import { chmod, lstat, readFile, rm, writeFile } from "node:fs/promises";
import yaml from "js-yaml";
import path from "node:path";
import { pathToFileURL } from "node:url";

const startupSmokeMarker = "orbitchat-package-startup-smoke";
const windowsUpdateConfig = "app-update.yml";
const windowsUpdatePublisher = "OrbitChat";
const windowsUpdateCacheDirectory = "updates";

export default async function afterPack(context, environment = process.env, embeddedBuildId) {
  const markerPath = path.join(context.appOutDir, "resources", startupSmokeMarker);
  if (environment.ORBITCHAT_PACKAGE_STARTUP_SMOKE === "1") {
    let buildId = embeddedBuildId;
    if (!buildId) {
      const buildModule = await import(
        pathToFileURL(
          path.resolve(
            import.meta.dirname,
            "../dist/electron/main/package-startup-smoke-build.generated.js",
          ),
        ).href
      );
      buildId = buildModule.packageStartupSmokeBuildId;
    }
    if (!buildId) throw new Error("Smoke marker requires an embedded opt-in build identity");
    const markerContent = `OrbitChat package startup smoke v1\n${buildId}\n`;
    try {
      const existing = await lstat(markerPath);
      if (
        !existing.isFile() ||
        existing.isSymbolicLink() ||
        (await readFile(markerPath, "utf8")) !== markerContent
      )
        throw new Error("Conflicting package startup smoke marker already exists");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      await writeFile(markerPath, markerContent, { flag: "wx", mode: 0o444 });
    }
  } else {
    await rm(markerPath, { force: true });
  }

  if (context.electronPlatformName === "win32") {
    const updateConfigPath = path.join(context.appOutDir, "resources", windowsUpdateConfig);
    let updateConfig;
    try {
      updateConfig = yaml.load(await readFile(updateConfigPath, "utf8"));
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      updateConfig = {};
    }
    if (!updateConfig || typeof updateConfig !== "object" || Array.isArray(updateConfig))
      throw new Error("Windows updater config must be a YAML mapping");
    if (updateConfig.publisherName && updateConfig.publisherName !== windowsUpdatePublisher)
      throw new Error("Windows updater publisher must match the configured OrbitChat signer");
    if (
      updateConfig.updaterCacheDirName &&
      updateConfig.updaterCacheDirName !== windowsUpdateCacheDirectory
    )
      throw new Error("Windows updater cache must remain in the dedicated updates directory");
    if (!updateConfig.publisherName || !updateConfig.updaterCacheDirName) {
      updateConfig.publisherName = windowsUpdatePublisher;
      updateConfig.updaterCacheDirName = windowsUpdateCacheDirectory;
      await writeFile(updateConfigPath, yaml.dump(updateConfig, { sortKeys: true }), {
        flag: "wx",
        mode: 0o444,
      });
    }
  }

  if (context.electronPlatformName === "linux")
    await chmod(path.join(context.appOutDir, "chrome-sandbox"), 0o4755);
}
