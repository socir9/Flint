import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import yaml from "js-yaml";
const root = new URL("../../", import.meta.url);
const workflow = yaml.load(readFileSync(new URL(".github/workflows/client.yml", root), "utf8"));
const policy = JSON.parse(
  readFileSync(new URL(".github/scripts/client-evidence-policy.json", root), "utf8"),
);
const read = (file) => readFileSync(new URL(file, root), "utf8");
const expression = (value) => "$" + "{{ " + value + " }}";
test("Arch package job independently gates Linux and uploads only compiled release files", () => {
  const job = workflow.jobs["arch-package"];
  assert.ok(workflow.jobs["linux-required"].needs.includes("arch-package"));
  assert.equal(job["continue-on-error"], undefined);
  assert.ok(job.steps.some((step) => step.run?.includes("Dockerfile.arch")));
  const lifecycle = job.steps.find((step) => step.run?.includes("--name orbitchat-arch"));
  assert.match(lifecycle.run, /test-evidence\.mjs run/);
  assert.match(lifecycle.run, /seccomp=client\/scripts\/chromium-seccomp\.json/);
  assert.doesNotMatch(lifecycle.run, /--privileged|--no-sandbox|--device|--volume/);
  const upload = job.steps.find((step) => step.name === "Upload standalone Arch package");
  assert.equal(upload.with["if-no-files-found"], "error");
  assert.match(upload.with.path, /dist\/arch\/\*\.pkg\.tar\.zst/);
  assert.match(upload.with.path, /dist\/arch\/SHA256SUMS\.txt/);
});
test("ordinary client CI retains evidence packaging without release signing credentials", () => {
  const source = read(".github/workflows/client.yml");
  const pkg = JSON.parse(read("client/package.json"));
  assert.doesNotMatch(source, /secrets\.WIN_CSC|sign_windows|dist:win:signed/);
  assert.equal(pkg.scripts["dist:win:signed"], undefined);
  assert.ok(pkg.scripts["contracts:install"]);
  const packaging = workflow.jobs["windows-package"].steps.find(
    (step) => step.env?.ORBITCHAT_EVIDENCE_SUITE === "packaging",
  );
  assert.equal(packaging.if, undefined);
  assert.equal(packaging.env.WIN_CSC_LINK, "");
  assert.equal(packaging.env.WIN_CSC_KEY_PASSWORD, "");
  assert.match(packaging.run, /test-evidence\.mjs run/);
  assert.deepEqual(
    policy.win32.find((entry) => entry.id === "windows-package").commands.packaging,
    [JSON.stringify(["cmd", "/d", "/s", "/c", "npm", "run", "dist:win"])],
  );
});
function verify(w, p) {
  assert.equal(w.concurrency["cancel-in-progress"], false);
  assert.equal(
    w.env.ORBITCHAT_SOURCE_SHA,
    expression("github.event.pull_request.head.sha || github.sha"),
  );
  for (const [platform, entries] of Object.entries(p)) {
    const label = platform === "win32" ? "windows" : "linux";
    const other = label === "windows" ? "linux" : "windows";
    assert.ok(entries.length >= 6);
    const gate = w.jobs[label + "-machine-evidence"];
    assert.equal(gate.permissions.actions, "read");
    assert.match(
      gate.steps.find((s) => s.run?.includes("verify-machine-evidence.mjs")).run,
      new RegExp(" " + platform + " machine-evidence "),
    );
    assert.ok(
      gate.steps.some(
        (s) =>
          s.uses?.startsWith("actions/download-artifact@") && s.with["merge-multiple"] === false,
      ),
    );
    assert.ok(w.jobs[label + "-required"].needs.includes(label + "-machine-evidence"));
    for (const entry of entries) {
      const job = w.jobs[entry.id];
      assert.equal(job.name, entry.name);
      assert.ok(gate.needs.includes(entry.id));
      assert.ok(w.jobs[label + "-required"].needs.includes(entry.id));
      assert.ok(!(job.needs ?? []).some((id) => id.startsWith(other + "-")));
      assert.ok(!job.strategy?.matrix || job.strategy["fail-fast"] === false);
      const uploads = job.steps.filter((s) => s.uses?.startsWith("actions/upload-artifact@"));
      assert.ok(
        uploads.some(
          (s) =>
            s.with.name ===
              "machine-evidence-" +
                entry.id +
                "-" +
                expression("github.run_id") +
                "-" +
                expression("github.run_attempt") &&
            s.with.path === "client/artifacts/evidence" &&
            s.with["if-no-files-found"] === "error",
        ),
      );
      for (const name of entry.artifacts) {
        const expanded = name.replaceAll("{sha}", expression("github.sha"));
        assert.ok(uploads.some((s) => s.with.name === expanded));
        assert.ok(job.env.ORBITCHAT_EVIDENCE_ARTIFACTS.split(",").includes(expanded));
      }
      for (const suite of entry.suites) {
        const steps = job.steps.filter((s) => s.env?.ORBITCHAT_EVIDENCE_SUITE === suite);
        assert.ok(steps.length > 0);
        for (const step of steps) {
          const line = step.run.split("\n").find((l) => l.includes("test-evidence.mjs run"));
          const args = line
            .split(" -- ")[1]
            .replaceAll(expression("github.sha"), "{sha}")
            .trim()
            .split(/\s+/);
          assert.ok(
            entry.commands[suite].includes(JSON.stringify(args)),
            JSON.stringify({ job: entry.id, suite, args, expected: entry.commands[suite] }),
          );
        }
      }
    }
  }
}
test("independent platform commands manifests artifacts and API gates match reviewed policy", () =>
  verify(workflow, policy));
test("production endpoint smoke runs after the production build on both platforms", () => {
  for (const platform of ["windows", "linux"]) {
    const job = workflow.jobs[platform + "-quality"];
    const buildIndex = job.steps.findIndex(
      (step) => step.env?.ORBITCHAT_EVIDENCE_SUITE === "production-build",
    );
    const smokeIndex = job.steps.findIndex(
      (step) => step.env?.ORBITCHAT_EVIDENCE_SUITE === "production-endpoint-smoke",
    );
    assert.ok(buildIndex >= 0 && smokeIndex > buildIndex);
    assert.equal(job.steps[smokeIndex].env.ORBITCHAT_E2E_PRODUCTION_RENDERER, "1");
    assert.match(job.steps[smokeIndex].run, /test:e2e:electron:production-endpoint/);
  }
});
test("platform required checks have stable names and release readiness requires both", () => {
  const windowsRequired = workflow.jobs["windows-required"];
  const linuxRequired = workflow.jobs["linux-required"];
  assert.equal(windowsRequired.name, "Windows required");
  assert.equal(linuxRequired.name, "Linux required");

  for (const job of [windowsRequired, linuxRequired]) {
    assert.equal(job.if, expression("always()"));
    assert.equal(job["continue-on-error"], undefined);
    assert.match(job.steps[0].run, /job\.result\s*!==\s*["']success["']/);
  }

  const readiness = workflow.jobs["release-ready"];
  assert.ok(readiness.needs.includes("windows-required"));
  assert.ok(readiness.needs.includes("linux-required"));
  assert.match(readiness.steps[0].run, /WINDOWS.*= success.*&&.*LINUX.*= success/);
});
for (const [name, mutate] of [
  [
    "cross-platform cancellation",
    (w) => {
      w.concurrency["cancel-in-progress"] = true;
    },
  ],
  [
    "missing machine gate",
    (w) => {
      w.jobs["linux-required"].needs = ["linux-quality"];
    },
  ],
  [
    "substituted command",
    (w) => {
      w.jobs["linux-quality"].steps.find((s) => s.env?.ORBITCHAT_EVIDENCE_SUITE).run += " forged";
    },
  ],
  [
    "missing machine upload",
    (w) => {
      w.jobs["windows-quality"].steps.pop();
    },
  ],
  [
    "cross-platform dependency",
    (w) => {
      w.jobs["linux-quality"].needs = ["windows-quality"];
    },
  ],
])
  test("workflow contract rejects " + name, () => {
    const w = JSON.parse(JSON.stringify(workflow));
    mutate(w);
    assert.throws(() => verify(w, policy));
  });
test("separate visual and media jobs run real stack and negative probe", () => {
  for (const platform of ["windows", "linux"]) {
    const visual = workflow.jobs["visual-two-account-" + platform];
    const media = workflow.jobs[platform + "-media"];
    assert.equal(visual.env.ORBITCHAT_VISUAL_NEGATIVE, "1");
    assert.equal(media.env.ORBITCHAT_VISUAL_NEGATIVE, "0");
    assert.ok(
      media.steps.some((s) => s.run?.includes("run-visual-stack.mjs --project=dark-desktop")),
    );
  }
});
test("GPU job requires explicit render device and cannot be silently skipped on request", () => {
  const gpu = workflow.jobs["linux-gpu"];
  assert.match(gpu.if, /inputs.gpu == true/);
  assert.equal(gpu.env.ORBITCHAT_RENDER_PROFILE, "gpu");
  assert.equal(gpu.env.ORBITCHAT_GPU_DEVICE, expression("vars.ORBITCHAT_GPU_DEVICE"));
  assert.ok(workflow.jobs["release-ready"].needs.includes("linux-gpu"));
  assert.match(workflow.jobs["release-ready"].steps[0].run, /GPU.*success/);
  assert.match(read("client/scripts/package-graphical-smoke.mjs"), /assertRenderProfile\(profile,/);
});
test("only isolated installer jobs build opt-in smoke packages and never upload them as releases", () => {
  const windowsInstaller = workflow.jobs["windows-installer"];
  const linuxSmoke = workflow.jobs["linux-package-smoke"];
  const windowsBuild = windowsInstaller.steps.find((step) =>
    step.name?.includes("opt-in packaged startup-smoke"),
  );
  const linuxBuild = linuxSmoke.steps.find((step) =>
    step.name?.includes("opt-in packaged startup-smoke"),
  );
  assert.equal(windowsInstaller.needs, undefined);
  assert.equal(linuxSmoke.needs, undefined);
  assert.equal(windowsBuild.env.ORBITCHAT_PACKAGE_STARTUP_SMOKE, "1");
  assert.equal(linuxBuild.env.ORBITCHAT_PACKAGE_STARTUP_SMOKE, "1");
  assert.match(windowsBuild.run, /npm run dist:win/);
  assert.match(linuxBuild.run, /npm run dist:linux/);
  assert.ok(
    !windowsInstaller.steps.some((step) => step.uses?.startsWith("actions/download-artifact@")),
  );
  assert.ok(!linuxSmoke.steps.some((step) => step.uses?.startsWith("actions/download-artifact@")));
  for (const [job, artifactName] of [
    [windowsInstaller, "windows-x64-installer-"],
    [linuxSmoke, "linux-x64-installed-"],
  ]) {
    const upload = job.steps.find((step) => step.uses?.startsWith("actions/upload-artifact@"));
    assert.match(upload.with.name, new RegExp(artifactName));
    assert.doesNotMatch(upload.with.path, /dist\/(?:windows|linux)/);
  }
  for (const job of [
    workflow.jobs["windows-package"],
    workflow.jobs["linux-package"],
    workflow.jobs["arch-package"],
  ]) {
    assert.equal(job.env?.ORBITCHAT_PACKAGE_STARTUP_SMOKE, undefined);
    assert.ok(job.steps.every((step) => step.env?.ORBITCHAT_PACKAGE_STARTUP_SMOKE === undefined));
  }
  const signingText = read(".github/workflows/windows-release-signing.yml");
  const signing = yaml.load(signingText);
  assert.doesNotMatch(signingText, /ORBITCHAT_PACKAGE_STARTUP_SMOKE/);
  const releaseSteps = signing.jobs["build-unsigned"].steps;
  const buildIndex = releaseSteps.findIndex(
    (step) => step.name === "Build unpacked application without signing credentials",
  );
  const guardIndex = releaseSteps.findIndex(
    (step) => step.name === "Reject startup-smoke-only release inputs",
  );
  const provenanceIndex = releaseSteps.findIndex(
    (step) => step.name === "Record payload origin and integrity",
  );
  assert.ok(buildIndex >= 0 && buildIndex < guardIndex && guardIndex < provenanceIndex);
  const releaseGuard = releaseSteps[guardIndex].run;
  assert.match(releaseGuard, /packageStartupSmokeBuildId = null/);
  assert.match(releaseGuard, /dist\/win-unpacked\/resources\/orbitchat-package-startup-smoke/);
  assert.match(releaseGuard, /publisherName: OrbitChat/);
  const windowsSmoke = read("client/scripts/windows-installer-smoke.ps1");
  assert.match(windowsSmoke, /package-startup-smoke\.mjs/);
  assert.match(windowsSmoke, /finally\s*\{/);
  assert.match(windowsSmoke, /Remove-Item -LiteralPath \$actualRoot -Recurse -Force/);
  assert.match(windowsSmoke, /FileAttributes\]::ReparsePoint/);
  assert.match(
    windowsSmoke,
    /currentUninstaller\.Attributes -band \[IO\.FileAttributes\]::ReparsePoint/,
  );
  assert.match(windowsSmoke, /GetDirectoryName\(\$uninstallerPath\)/);
  const smoke = read("client/scripts/linux-package-smoke.sh");
  assert.ok(!smoke.includes("\r"), "Linux lifecycle shell script must use LF endings");
  for (const fragment of [
    "--appimage-extract",
    "sudo apt-get install",
    "sudo apt-get remove",
    "trap cleanup EXIT",
    "package-startup-smoke.mjs",
    "orbitchat-package-startup-smoke",
  ])
    assert.ok(smoke.includes(fragment));
  const pkg = JSON.parse(read("client/package.json"));
  assert.ok(pkg.scripts["dist:win"].includes("--win"));
  assert.ok(pkg.scripts["dist:linux"].includes("--linux"));
  assert.deepEqual(
    policy.win32.find((entry) => entry.id === "windows-installer").commands[
      "build-opt-in-startup-smoke-package"
    ],
    [JSON.stringify(["cmd", "/d", "/s", "/c", "npm", "run", "dist:win"])],
  );
  assert.deepEqual(
    policy.linux.find((entry) => entry.id === "linux-package-smoke").commands[
      "build-opt-in-startup-smoke-packages"
    ],
    [JSON.stringify(["npm", "run", "dist:linux"])],
  );
});

test("Windows visual and media use native real services on the standard runner", () => {
  for (const id of ["visual-two-account-windows", "windows-media"]) {
    const job = workflow.jobs[id];
    assert.equal(job["runs-on"], "windows-2022");
    assert.equal(
      job.steps.find((step) => step.uses?.startsWith("actions/setup-python@")).with[
        "python-version"
      ],
      "3.12.10",
    );
    assert.ok(job.steps.some((step) => step.uses?.startsWith("actions/setup-python@")));
    assert.ok(!job.steps.some((step) => step.run?.includes("docker info")));
    assert.ok(job.steps.some((step) => step.run?.includes("test-evidence.mjs run")));
  }
  assert.match(read("client/scripts/run-visual-stack.mjs"), /startWindowsServices/);
  assert.doesNotMatch(read(".github/workflows/client.yml"), /ORBITCHAT_WINDOWS_VISUAL_RUNNER/);
});

test("service integration shares isolated TLS media and sanitized cleanup orchestration", () => {
  const integration = yaml.load(read(".github/workflows/integration.yml"));
  const job = integration.jobs["real-stack-e2e"];
  assert.equal(job.env.ORBITCHAT_E2E_SUITE, "integration");
  assert.ok(job.steps.some((step) => step.run === "node client/scripts/run-visual-stack.mjs"));
  assert.ok(job.steps.some((step) => step.with?.path === "client/artifacts/visual-stack/*/public"));
  assert.ok(!job.steps.some((step) => step.run?.includes("--env-file .env.example up")));
  const smoke = read("client/scripts/linux-package-smoke.sh");
  assert.ok(
    smoke.indexOf("sudo chmod 4755 squashfs-root/chrome-sandbox") <
      smoke.indexOf("dbus-run-session"),
  );
  assert.match(smoke, /0:0:4755/);
});
