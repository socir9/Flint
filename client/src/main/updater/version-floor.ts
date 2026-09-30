import { randomUUID } from "node:crypto";
import { lstat, mkdir, open, readFile, realpath, rename, rm } from "node:fs/promises";
import path from "node:path";

import semver from "semver";
import { z } from "zod";

const floorSchema = z
  .object({ schemaVersion: z.literal(1), highestReleaseVersion: z.string() })
  .strict();

export class UpdateRollbackError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "UpdateRollbackError";
  }
}

export class FileVersionFloorStore {
  private readonly updateDirectory: string;
  private readonly floorPath: string;

  constructor(userDataPath: string) {
    const canonicalUserData = path.resolve(userDataPath);
    this.updateDirectory = path.join(canonicalUserData, "updates");
    this.floorPath = path.join(this.updateDirectory, "manifest-version.json");
  }

  async read(): Promise<string | null> {
    await this.ensureUpdateDirectory();
    let details;
    try {
      details = await lstat(this.floorPath);
    } catch (error) {
      if (typeof error === "object" && error !== null && "code" in error && error.code === "ENOENT")
        return null;
      throw error;
    }
    if (
      !details.isFile() ||
      details.isSymbolicLink() ||
      (await realpath(this.floorPath)) !== this.floorPath
    )
      throw new UpdateRollbackError("Stored update version floor is redirected");

    let parsed;
    try {
      parsed = floorSchema.parse(JSON.parse(await readFile(this.floorPath, "utf8")));
    } catch {
      throw new UpdateRollbackError("Stored update version floor is invalid");
    }
    const highest = semver.valid(parsed.highestReleaseVersion);
    if (!highest) throw new UpdateRollbackError("Stored update version floor is invalid");
    return highest;
  }

  async assertNotOlder(releaseVersion: string): Promise<void> {
    const currentFloor = await this.read();
    if (currentFloor && semver.lt(releaseVersion, currentFloor))
      throw new UpdateRollbackError(
        "Signed update manifest is older than a previously observed release",
      );
  }

  async raise(releaseVersion: string): Promise<void> {
    const validVersion = semver.valid(releaseVersion);
    if (!validVersion) throw new UpdateRollbackError("Cannot persist an invalid release version");
    await this.ensureUpdateDirectory();
    const currentFloor = await this.read();
    if (currentFloor && semver.gte(currentFloor, validVersion)) return;

    const temporaryPath = path.join(this.updateDirectory, `.manifest-version-${randomUUID()}.tmp`);
    const descriptor = await open(temporaryPath, "wx", 0o600);
    try {
      await descriptor.writeFile(
        JSON.stringify({ schemaVersion: 1, highestReleaseVersion: validVersion }),
        "utf8",
      );
      await descriptor.sync();
    } finally {
      await descriptor.close();
    }
    try {
      await rename(temporaryPath, this.floorPath);
    } catch (error) {
      await rm(temporaryPath, { force: true });
      throw error;
    }
  }

  private async ensureUpdateDirectory(): Promise<void> {
    const userData = path.dirname(this.updateDirectory);
    const userDataDetails = await lstat(userData);
    if (
      !userDataDetails.isDirectory() ||
      userDataDetails.isSymbolicLink() ||
      (await realpath(userData)) !== userData
    )
      throw new UpdateRollbackError("Application data directory is redirected");

    await mkdir(this.updateDirectory, { recursive: true, mode: 0o700 });
    const details = await lstat(this.updateDirectory);
    if (
      !details.isDirectory() ||
      details.isSymbolicLink() ||
      (await realpath(this.updateDirectory)) !== this.updateDirectory
    )
      throw new UpdateRollbackError("Update state directory is redirected");
  }
}
