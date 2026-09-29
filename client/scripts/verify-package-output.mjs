import { pathToFileURL } from "node:url";
import path from "node:path";

import { verifyPackageOutput } from "./package-output.mjs";

const target = process.argv[2];
const allowStartupSmoke = process.env.ORBITCHAT_PACKAGE_STARTUP_SMOKE === "1";
let expectedStartupSmokeBuildId;
if (allowStartupSmoke) {
  const buildModule = await import(
    pathToFileURL(
      path.resolve(
        import.meta.dirname,
        "../dist/electron/main/package-startup-smoke-build.generated.js",
      ),
    ).href
  );
  expectedStartupSmokeBuildId = buildModule.packageStartupSmokeBuildId;
}
const artifacts = await verifyPackageOutput(target, undefined, {
  allowStartupSmoke,
  expectedStartupSmokeBuildId,
});
for (const artifact of artifacts) process.stdout.write(`Verified package: ${artifact}\n`);
