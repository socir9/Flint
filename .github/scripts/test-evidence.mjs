import { readFile, mkdir, writeFile } from "node:fs/promises";
import { spawn } from "node:child_process";
import path from "node:path";
import { pathToFileURL } from "node:url";

export function validateReport(body) {
  const errors = [];
  const section = body.match(/^## Test Evidence\s*\n([\s\S]*?)(?=^## |$(?![\s\S]))/m)?.[1];
  if (!section) return ["Missing ## Test Evidence section"];
  let report;
  try { report = JSON.parse(section.match(/```json\s*\n([\s\S]*?)```/)?.[1] ?? ""); }
  catch { return ["Test Evidence must contain a valid JSON report"]; }
  if (!report || typeof report !== "object" || report.version !== 1 || !Array.isArray(report.tests) || report.tests.length === 0)
    return ["version: 1 and a nonempty tests array are required"];
  if (!Array.isArray(report.limitations) || report.limitations.some(x => typeof x !== "string"))
    errors.push("limitations must be a string array");
  const covered = new Set();
  for (const [i, t] of report.tests.entries()) {
    const prefix = `tests[${i}]`;
    if (!t || typeof t !== "object") { errors.push(`${prefix}: object required`); continue; }
    if (!["Windows", "Linux", "Other"].includes(t.platform)) errors.push(`${prefix}: platform required`);
    else covered.add(t.platform);
    if (!["automated", "manual"].includes(t.kind)) errors.push(`${prefix}: kind required`);
    if (!["backend", "client", "integration", "visual", "infrastructure"].includes(t.area)) errors.push(`${prefix}: area required`);
    if (!["PASS", "FAIL", "NOT RUN", "SKIPPED"].includes(t.result)) errors.push(`${prefix}: result required`);
    if (t.source !== "self-reported") errors.push(`${prefix}: PR text is SELF-REPORTED only; automated authority comes from the machine-evidence gate`);
    for (const field of ["command", "environment"])
      if (typeof t[field] !== "string" || t[field].trim().length < 3 || /^(tested|works|tests passed)$/i.test(t[field].trim()))
        errors.push(`${prefix}: meaningful ${field} required`);
    if (t.kind === "manual" && t.source !== "self-reported") errors.push(`${prefix}: manual evidence is self-reported`);
    if (t.result !== "PASS" && (typeof t.reason !== "string" || t.reason.trim().length < 3))
      errors.push(`${prefix}: failed/skipped/not-run reason required`);
    if (typeof t.artifact !== "string" || !t.artifact.trim()) errors.push(`${prefix}: artifact/report reference required (or none — reason)`);
    if (t.source === "ci-produced" && (typeof t.ci !== "string" || !/^https:\/\/github\.com\/[^/]+\/[^/]+\/actions\/runs\/\d+(?:\/job\/\d+)?$/.test(t.ci)))
      errors.push(`${prefix}: actual GitHub Actions run/job URL required`);
  }
  for (const platform of ["Windows", "Linux"])
    if (!covered.has(platform)) errors.push(`${platform} coverage required; use NOT RUN with reason`);
  return errors;
}

// Format validation never authenticates a human claim. The execution wrapper obtains
// result from the child exit status and records CI identity separately.
export function redact(text, env = process.env) {
  let result = String(text);
  for (const [key, value] of Object.entries(env))
    if (/(secret|password|token|cookie|credential)/i.test(key) && value?.length >= 6)
      result = result.split(value).join("[redacted]");
  return result.replace(/Bearer\s+[^\s"']+/gi, "Bearer [redacted]")
    .replace(/eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/g, "[redacted-jwt]");
}
export async function executeEvidence(output, command, args, env = process.env) {
  await mkdir(path.dirname(output), { recursive: true });
  const started = new Date().toISOString();
  let launchError;
  const code = await new Promise(resolve => {
    const child = spawn(command, args, { env, stdio: "inherit", windowsHide: true });
    child.once("error", error => { launchError = error.message; resolve(127); });
    child.once("exit", code => resolve(code ?? 1));
  });
  const record = {
    version: 2, source: env.GITHUB_ACTIONS === "true" ? "ci-produced" : "local-process",
    platform: process.platform, architecture: process.arch,
    command: redact(JSON.stringify([command, ...args]), env),
    result: code === 0 ? "PASS" : "FAIL", exitCode: code,
    started, finished: new Date().toISOString(), commit: env.GITHUB_SHA ?? null,
    sourceCommit: env.ORBITCHAT_SOURCE_SHA ?? env.GITHUB_SHA ?? null,
    repository: env.GITHUB_REPOSITORY ?? null,
    workflow: env.GITHUB_WORKFLOW ?? null, job: env.GITHUB_JOB ?? null,
    suite: env.ORBITCHAT_EVIDENCE_SUITE ?? null,
    run: env.GITHUB_RUN_ID ?? null, attempt: env.GITHUB_RUN_ATTEMPT ?? null,
    ci: env.GITHUB_RUN_ID ? `${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID}` : null,
    artifact: env.GITHUB_ACTIONS === "true" ? `machine-evidence-${env.GITHUB_JOB}-${env.GITHUB_RUN_ID}-${env.GITHUB_RUN_ATTEMPT}` : null,
    artifacts: (env.ORBITCHAT_EVIDENCE_ARTIFACTS ?? "").split(",").filter(Boolean),
    ...(launchError ? { reason: redact(launchError, env) } : {}),
  };
  await writeFile(output, JSON.stringify(record, null, 2) + "\n");
  return code;
}
async function main() {
  const [mode, ...args] = process.argv.slice(2);
  if (mode === "validate") {
    const event = JSON.parse(await readFile(args[0] ?? process.env.GITHUB_EVENT_PATH, "utf8"));
    const errors = validateReport(event.pull_request?.body ?? "");
    errors.forEach(error => process.stderr.write(`${error}\n`));
    process.stdout.write("Only report structure is checked; self-reported claims are not proof of execution.\n");
    process.exitCode = errors.length ? 1 : 0;
  } else if (mode === "run" && args[1] === "--" && args[2]) {
    process.exitCode = await executeEvidence(args[0], args[2], args.slice(3));
  } else throw new Error("Usage: test-evidence.mjs validate [event.json] | run result.json -- executable [args]");
}
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) await main();
