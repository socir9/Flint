import { preparePackageOutput } from "./package-output.mjs";

const target = process.argv[2];
const paths = await preparePackageOutput(target);
process.stdout.write(`Prepared package output directory: ${paths.artifactDirectory}\n`);
