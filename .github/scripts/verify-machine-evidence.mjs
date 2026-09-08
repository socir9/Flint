import { readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const demand = (condition, message) => { if (!condition) throw new Error(message); };

// Never accepts PR Markdown. Expected identity comes from Actions context and a
// reviewed repository policy; run/job/artifact existence comes from GitHub's API.
export async function verifyMachineEvidence(records, expected, api) {
  demand(records.length > 0, "No machine evidence");
  demand(/^[\w.-]+\/[\w.-]+$/.test(expected.repository), "Invalid repository");
  demand(/^[a-f0-9]{40}$/.test(expected.commit), "Invalid expected commit");
  const base = `/repos/${expected.repository}/actions/runs/${expected.run}`;
  const run = await api(base);
  demand(run.repository?.full_name === expected.repository, "Wrong repository");
  demand(String(run.id) === String(expected.run), "Wrong run");
  demand(String(run.run_attempt) === String(expected.attempt), "Wrong run attempt");
  demand(run.head_sha === expected.sourceCommit, "Wrong source commit SHA");
  demand(run.name === expected.workflow, "Wrong workflow");
  const jobs = await api(`${base}/attempts/${expected.attempt}/jobs?per_page=100`);
  const artifacts = await api(`${base}/artifacts?per_page=100`);
  demand(jobs.total_count <= 100 && artifacts.total_count <= 100, "Pagination limit exceeded; fail closed");
  const verified = [];
  for (const policy of expected.jobs) {
    const listed = jobs.jobs.filter(j => j.name === policy.name);
    demand(listed.length === 1 && Number.isSafeInteger(listed[0].id) && listed[0].id > 0, `Missing/ambiguous job ${policy.id}`);
    // The attempt-list endpoint can lag behind completed jobs. Confirm the exact job,
    // retaining all identity, outcome, interval and artifact checks below.
    const job = [await api(`/repos/${expected.repository}/actions/jobs/${listed[0].id}`)];
    demand(job[0].id === listed[0].id && job[0].name === policy.name, "Job detail identity mismatch");
    demand(job[0].status === "completed" && job[0].conclusion === "success", `Missing/failed job ${policy.id}`);
    demand(String(job[0].run_id) === String(expected.run), "Wrong job run");
    const artifactName = `machine-evidence-${policy.id}-${expected.run}-${expected.attempt}`;
    const checkArtifact = name => {
      const matches = artifacts.artifacts.filter(a => a.name === name);
      demand(matches.length === 1, `Missing/ambiguous artifact ${name}`);
      const item = matches[0];
      demand(!item.expired && item.size_in_bytes > 0, `Expired/empty artifact ${name}`);
      demand(String(item.workflow_run?.id) === String(expected.run), "Artifact from another run");
      demand(item.workflow_run?.head_sha === expected.sourceCommit, "Artifact from another SHA");
      return { name, id: item.id, digest: item.digest ?? null };
    };
    const provenance = checkArtifact(artifactName);
    for (const suite of policy.suites) {
      const found = records.filter(r => r.job === policy.id && r.suite === suite);
      demand(found.length === 1, `Missing/duplicate suite ${policy.id}/${suite}`);
      const record = found[0];
      demand(record.version === 2 && record.source === "ci-produced", "Manual/local evidence cannot satisfy a CI gate");
      demand(record.repository === expected.repository && record.workflow === expected.workflow, "Manifest repository/workflow mismatch");
      demand(record.commit === expected.commit && record.sourceCommit === expected.sourceCommit, "Manifest commit SHA mismatch");
      demand(String(record.run) === String(expected.run) && String(record.attempt) === String(expected.attempt), "Manifest run/attempt mismatch");
      demand(record.platform === expected.platform, "Wrong platform");
      demand(record.artifact === artifactName, "Wrong machine artifact");
      demand(record._downloadedFrom === artifactName, "Manifest not from expected downloaded artifact");
      demand(record.result === "PASS" && record.exitCode === 0, "Process did not pass");
      demand(typeof record.command === "string" && JSON.parse(record.command).length > 0, "Missing executed command");
      demand(policy.commands?.[suite]?.some(command => command.replaceAll("{sha}", expected.commit) === record.command), `Unexpected command for ${policy.id}/${suite}`);
      demand(Date.parse(record.started) >= Date.parse(job[0].started_at) - 5000 && Date.parse(record.finished) <= Date.parse(job[0].completed_at) + 5000, "Execution outside actual job interval");
      demand(Date.parse(record.finished) >= Date.parse(record.started), "Invalid execution interval");
      for (const name of policy.artifacts ?? []) {
        const expanded = name.replaceAll("{sha}", expected.commit);
        demand(record.artifacts?.includes(expanded), `Manifest missing artifact ${expanded}`);
        checkArtifact(expanded);
      }
      verified.push({ job: policy.id, jobId: job[0].id, suite, platform: record.platform, command: record.command, provenance });
    }
  }
  return { version: 1, source: "github-api-verified", repository: expected.repository, commit: expected.commit, sourceCommit: expected.sourceCommit, run: expected.run, attempt: expected.attempt, platform: expected.platform, result: "PASS", verified };
}

export function githubApi(token, fetcher = fetch) {
  demand(token, "GitHub API token required; cannot verify CI provenance locally without context");
  return async route => {
    demand(route.startsWith("/repos/"), "Unexpected API route");
    const response = await fetcher(`https://api.github.com${route}`, {
      headers: { Authorization: `Bearer ${token}`, Accept: "application/vnd.github+json", "Cache-Control": "no-cache", "X-GitHub-Api-Version": "2022-11-28" },
      signal: AbortSignal.timeout(30000), redirect: "error",
    });
    demand(response.ok, `GitHub API ${response.status}: evidence cannot be established`);
    return response.json();
  };
}

async function main() {
  const [platform, directory, policyPath, output] = process.argv.slice(2);
  demand(["linux", "win32"].includes(platform), "Expected linux or win32");
  const env = process.env;
  demand(env.GITHUB_ACTIONS === "true", "Machine verification requires actual Actions context");
  const policy = JSON.parse(await readFile(policyPath, "utf8"));
  const records = [];
  for (const folder of await readdir(directory, { withFileTypes: true })) {
    if (!folder.isDirectory() || !folder.name.startsWith("machine-evidence-")) continue;
    for (const file of await readdir(path.join(directory, folder.name))) {
      if (!file.endsWith(".json")) continue;
      records.push({ ...JSON.parse(await readFile(path.join(directory, folder.name, file), "utf8")), _downloadedFrom: folder.name });
    }
  }
  const result = await verifyMachineEvidence(records, {
    platform, repository: env.GITHUB_REPOSITORY, commit: env.GITHUB_SHA,
    sourceCommit: env.ORBITCHAT_SOURCE_SHA, run: env.GITHUB_RUN_ID,
    attempt: env.GITHUB_RUN_ATTEMPT, workflow: env.GITHUB_WORKFLOW, jobs: policy[platform],
  }, githubApi(env.GITHUB_TOKEN));
  await writeFile(output, JSON.stringify(result, null, 2) + "\n");
  console.log(`Verified ${result.verified.length} machine suites for ${platform}; PR text was not consulted`);
}
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) await main();
