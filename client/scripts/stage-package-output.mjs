import { stagePackageOutput } from "./package-output.mjs";

const target = process.argv[2];
const artifacts = await stagePackageOutput(target);
for (const artifact of artifacts) process.stdout.write(`Staged package: ${artifact}\n`);
