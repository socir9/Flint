import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import yaml from "js-yaml";
const root = new URL("../../../", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");

test("canonical client CI has two native platforms and explicit process/publication gates", () => {
  const workflow = yaml.load(read(".github/workflows/client.yml"));
  assert.deepEqual(Object.keys(workflow.jobs).sort(), [
    "native-machine-evidence",
    "rust-arch",
    "rust-windows",
  ]);
  assert.equal(workflow.concurrency["cancel-in-progress"], false);
  for (const id of ["rust-windows", "rust-arch"]) {
    const job = workflow.jobs[id];
    assert.equal(job["continue-on-error"], undefined);
    for (const step of job.steps.filter((s) => s.run?.includes("test-evidence.mjs run"))) {
      assert.equal(step["continue-on-error"], undefined);
      assert.ok(step.env?.ORBITCHAT_EVIDENCE_SUITE);
    }
    const upload = job.steps.find((s) => s.uses?.startsWith("actions/upload-artifact@"));
    assert.equal(upload["continue-on-error"], true);
    assert.equal(upload.with["if-no-files-found"], "error");
  }
  assert.match(
    JSON.stringify(workflow.jobs["native-machine-evidence"]),
    /NATIVE_RESULT.*PUBLICATION/s,
  );
  assert.doesNotMatch(
    JSON.stringify(workflow),
    /electron|playwright|vite|run-visual-stack|dist:win|dist:arch/i,
  );
  assert.match(
    read("client/native/scripts/verify-arch.sh"),
    /native-dependency-audit\.json.*audit-dependencies\.py/,
  );
  assert.match(read("client/native/packaging/Dockerfile.arch"), /cargo-audit/);
});

test("integration retains Compose and actual native two-account service coverage", () => {
  const workflow = yaml.load(read(".github/workflows/integration.yml"));
  assert.ok(workflow.jobs["compose-validation"]);
  const integration = JSON.stringify(workflow.jobs["real-stack-e2e"]);
  assert.match(integration, /verify-ci-backend\.py/);
  assert.match(integration, /cargo.*build|run-arch-ci|verify\.py/);
  assert.doesNotMatch(integration, /run-visual-stack|playwright|electron/);
  assert.match(JSON.stringify(workflow.jobs["integration-evidence"]), /TESTS.*PUBLICATION/s);
  assert.ok(workflow.jobs["real-stack-e2e"].steps.some((step) => step.uses?.startsWith("actions/cache@")),
    "integration compilation should restore its own source-validated Cargo intermediates");
});

test("shared contracts and security fixtures survive the runtime retirement", () => {
  assert.ok(yaml.load(read(".github/workflows/backend.yml")).jobs.verify);
  assert.match(read("client/scripts/generate-contracts.mjs"), /contracts.*generated/);
  const dependencies = JSON.parse(read("client/package.json"));
  assert.deepEqual(dependencies.dependencies ?? {}, {});
  for (const name of Object.keys(dependencies.devDependencies ?? {})) {
    assert.doesNotMatch(name, /react|electron|vite|playwright|livekit-client|zustand/);
  }
  const references = JSON.parse(read("client/native/tests/reference/deferred-behaviors.json"));
  assert.equal(Object.keys(references.contracts).length, 3);
  for (const entry of Object.values(references.contracts)) {
    assert.match(entry.native_equivalent, /NOT IMPLEMENTED/);
    assert.match(entry.followup_issue, /issues\/12[234]$/);
  }
});

test("local full-suite entry points use native Compose and fail on child errors", () => {
  const compose = yaml.load(read("compose.e2e.yaml"));
  assert.ok(compose.services["native-quality"]);
  const quality = compose.services["native-quality"].command.join(" ");
  assert.ok(quality.indexOf("test-evidence.mjs") < quality.indexOf("run-with-cargo-cache.py"),
    "process evidence must include the cache wrapper's final source-validity result");
  for (const file of ["scripts/test-all.sh", "scripts/test-all.ps1"]) {
    const script = read(file);
    assert.match(script, /native-quality/);
    assert.doesNotMatch(script, /renderer-test|electron-e2e/);
  }
  assert.match(read("scripts/test-all.ps1"), /LASTEXITCODE.*exit/s);
});

test("native quality runs classified tooling once and retains Cargo tests and strict Clippy", () => {
  const script = read("client/native/scripts/verify.py");
  assert.match(script, /run-tooling-tests\.py/);
  assert.doesNotMatch(script, /\["python", "scripts\/test_/);
  assert.doesNotMatch(script, /\["cargo", "check"/);
  assert.match(script, /run-rust-tests\.py/);
  const rust = read("client/native/scripts/run-rust-tests.py");
  assert.match(rust, /"test", "--workspace", "--no-run", "--locked"/);
  assert.match(rust, /"test", "--workspace", "--doc", "--locked"/);
  assert.match(script, /"clippy".*"--all-targets".*"-D", "warnings"/);
});

test("backend contracts execute in the full pytest coverage run without a second suite", () => {
  const workflow = read(".github/workflows/backend.yml");
  assert.match(workflow, /export_openapi\.py/);
  assert.match(workflow, /diff -u/);
  assert.match(workflow, /--cov-fail-under=90/);
  assert.doesNotMatch(workflow, /^\s*(?:uv run )?pytest[^\n]*tests\/contract/m);
});
