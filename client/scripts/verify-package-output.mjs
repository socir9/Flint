import { verifyPackageOutput } from "./package-output.mjs";

const target = process.argv[2];
const artifacts = await verifyPackageOutput(target);
for (const artifact of artifacts) process.stdout.write(`Verified package: ${artifact}\n`);
