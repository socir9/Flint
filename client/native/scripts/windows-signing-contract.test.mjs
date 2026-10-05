import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { join, resolve, sep } from "node:path";
import { spawnSync } from "node:child_process";
import yaml from "js-yaml";

const root = new URL("../../../", import.meta.url);
const workflow = yaml.load(
  readFileSync(new URL(".github/workflows/windows-release-signing.yml", root), "utf8"),
);
const scripts = (job) =>
  job.steps
    .filter((step) => step.run)
    .map((step) => step.run)
    .join("\n");

test("native release signs both executables in a credential-isolated job", () => {
  assert.deepEqual(Object.keys(workflow.jobs), [
    "build-unsigned",
    "sign-application",
    "package-native",
  ]);
  const signer = workflow.jobs["sign-application"];
  assert.equal(signer.environment, "release-signing");
  assert.deepEqual(signer.permissions, {});
  assert.equal(signer.needs, "build-unsigned");
  assert.equal(
    signer.if,
    "github.ref == 'refs/heads/main' || startsWith(github.ref, 'refs/tags/v')",
  );
  assert.ok(!signer.steps.some((step) => /checkout|setup-|cache/.test(step.uses ?? "")));
  assert.doesNotMatch(
    scripts(signer),
    /(?:npm|cargo|python|node|\.ps1)\b|Start-Process|Invoke-Expression/i,
  );
  const credentialSteps = signer.steps.filter((step) =>
    Object.values(step.env ?? {}).some((value) => String(value).includes("secrets.")),
  );
  assert.equal(credentialSteps.length, 1);
  const signing = credentialSteps[0].run;
  const canonical = readFileSync(new URL("client/native/scripts/windows-authenticode-sign.ps1", root), "utf8").replace(/\r\n/g,"\n");
  assert.ok(signing.replace(/\r\n/g,"\n").includes(canonical.slice(canonical.indexOf("$ErrorActionPreference='Stop'"))), "workflow credential step must use the exact canonical signer body");
  assert.match(signing, /@\('orbitchat\.exe',\s*'orbitchat-update\.exe'\)/);
  assert.match(signing, /\/fd SHA256 \/td SHA256 \/tr/);
  assert.match(signing, /\$LASTEXITCODE -ne 0/);
  assert.match(signing, /finally\s*\{/);
  assert.match(signing, /SetEnvironmentVariable\(\$key,\$null,'Process'\)/);
  assert.doesNotMatch(signing, /\/p\s+\$env:/);
  assert.match(signing, /\$ownedKey\.Key\.Delete\(\)/);
  assert.match(
    signing,
    /GetNameInfo\(\[Security\.Cryptography\.X509Certificates\.X509NameType\]::SimpleName,\s*\$false\) -cne \$policy\.name/,
  );
  assert.match(scripts(signer), /unsigned_archive_sha256/);
  assert.match(scripts(signer), /inventory_sha256/);
  for (const expected of [
    "EXPECTED_REPOSITORY",
    "EXPECTED_SHA",
    "EXPECTED_REF",
    "EXPECTED_RUN_ID",
    "EXPECTED_RUN_ATTEMPT",
  ]) {
    assert.ok(scripts(signer).includes(`$env:${expected}`));
  }
});

test("native packaging uses same-run unsigned and signed artifacts without credentials", () => {
  for (const job of Object.values(workflow.jobs)) {
    for (const step of job.steps.filter((step) => step.uses))
      assert.match(step.uses, /@[a-f0-9]{40}$/);
  }
  const builder = workflow.jobs["build-unsigned"];
  assert.match(scripts(builder), /cargo build --release --workspace --locked/);
  assert.match(scripts(builder), /rustup toolchain install 1\.98\.0/);
  assert.match(scripts(builder), /scripts\/prepare-gstreamer-windows\.py/);
  const packager = workflow.jobs["package-native"];
  assert.deepEqual(packager.needs, ["build-unsigned", "sign-application"]);
  for (const job of [builder, packager]) {
    const checkout = job.steps.find((step) => step.uses?.startsWith("actions/checkout@"));
    assert.equal(checkout.with.ref, "${{ github.sha }}");
    assert.equal(checkout.with["persist-credentials"], false);
    assert.doesNotMatch(JSON.stringify(job), /secrets\./);
  }
  const downloads = packager.steps.filter((step) =>
    step.uses?.startsWith("actions/download-artifact@"),
  );
  assert.deepEqual(
    downloads.map((step) => step.with.name),
    ["windows-unsigned-application", "windows-signed-application"],
  );
  assert.match(scripts(packager), /repack-signed-windows\.py/);
  assert.match(scripts(packager), /native-release-provenance\.ps1.*-Mode\s+final/s);
  assert.match(scripts(packager), /-PublicTrust unsigned-input\/public-update-trust\.json/);
  assert.match(scripts(packager), /-SignedManifest/);
  assert.match(scripts(packager), /-UnsignedArchive/);
  const upload = packager.steps.find((step) => step.uses?.startsWith("actions/upload-artifact@"));
  assert.equal(upload.with.name, "orbitchat-windows-signed");
  assert.equal(upload.with["retention-days"], 14);
  assert.equal(upload.with["if-no-files-found"], "error");
  assert.doesNotMatch(scripts(packager), /NSIS|electron-builder|gh release|cargo build/i);
});

// These are unsigned data fixtures, not executable programs or signature proof.
const fixtureSource = String.raw`
import hashlib,json,struct,sys,zipfile
from pathlib import Path
root=Path(sys.argv[1]);case=sys.argv[2];stage=root/'signing-input';stage.mkdir()
def pe_data(marker):
 # Synthetic PE data with no entry point; never executed and never certificate-signed.
 data=bytearray(1024);data[:2]=b'MZ';struct.pack_into('<I',data,0x3c,128);data[128:132]=b'PE\0\0'
 struct.pack_into('<HHIIIHH',data,132,0x8664,1,0,0,0,240,0x22)
 optional=152;struct.pack_into('<H',data,optional,0x20b);struct.pack_into('<I',data,optional+8,512)
 struct.pack_into('<Q',data,optional+24,0x140000000);struct.pack_into('<II',data,optional+32,4096,512)
 struct.pack_into('<HH',data,optional+40,6,0);struct.pack_into('<HH',data,optional+48,6,0)
 struct.pack_into('<II',data,optional+56,8192,512);struct.pack_into('<H',data,optional+68,3)
 struct.pack_into('<QQQQ',data,optional+72,1048576,4096,1048576,4096);struct.pack_into('<I',data,optional+108,16)
 section=optional+240;data[section:section+8]=b'.data\0\0\0';struct.pack_into('<IIII',data,section+8,len(marker),4096,512,512)
 struct.pack_into('<I',data,section+36,0x40000040);data[512:512+len(marker)]=marker
 return bytes(data)
files={'orbitchat.exe':pe_data(b'unsigned client fixture'),'orbitchat-update.exe':pe_data(b'unsigned updater fixture'),'licenses/NOTICE':b'owned license'}
if case=='reserved':files['NUL.txt']=b'unsafe'
if case=='alias':files['licenses/NOTICE.']=b'unsafe'
items=[{'path':name,'size':len(data),'sha256':hashlib.sha256(data).hexdigest(),'executable':False} for name,data in files.items()]
if case=='stale':items[-1]['sha256']='0'*64
inventory=json.dumps({'schema':1,'runtime':'Rust','name':'OrbitChat','version':'0.1.0','files':items}).encode()
files['native-install.json']=inventory
archive=stage/'windows-unsigned-payload.zip'
with zipfile.ZipFile(archive,'w') as z:
 for name,data in files.items():z.writestr(name,data)
 if case=='unowned':z.writestr('injected.dll',b'not owned')
 if case=='case-duplicate':z.writestr('OrbitChat.exe',b'case alias')
 if case=='symlink':
  info=zipfile.ZipInfo('escape');info.create_system=3;info.external_attr=0o120777<<16;z.writestr(info,b'../outside')
manifest={'schema':3,'runtime':'Rust','stage':'unsigned','repository':'fixture/OrbitChat','commit':'a'*40,'ref':'refs/heads/main','run_id':'12','run_attempt':'3','archive_sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'inventory_sha256':hashlib.sha256(inventory).hexdigest(),'executables':{name:{'size':len(files[name]),'sha256':hashlib.sha256(files[name]).hexdigest()} for name in ['orbitchat.exe','orbitchat-update.exe']}}
if case.startswith('origin:'):manifest[case.split(':')[1]]='different-run'
(stage/'UNSIGNED_PROVENANCE.json').write_text(json.dumps(manifest),encoding='utf-8')
(stage/'public-update-trust.json').write_text(json.dumps({'profile':'production','source':'https://updates.example/native/','keys':{'fixture':'public-key-placeholder'},'windowsPublisher':{'name':'OrbitChat','thumbprints':['A'*40],'requireTimestamp':True}}),encoding='utf-8')
`;
const verifyInline = workflow.jobs["sign-application"].steps.find(
  (step) => step.run && step.env?.EXPECTED_REPOSITORY,
).run;
const fixtureEnvironment = {
  ...process.env,
  DISABLE_TELEMETRY: "1",
  EXPECTED_REPOSITORY: "fixture/OrbitChat",
  EXPECTED_SHA: "a".repeat(40),
  EXPECTED_REF: "refs/heads/main",
  EXPECTED_RUN_ID: "12",
  EXPECTED_RUN_ATTEMPT: "3",
};
const withFixture = (fixture, action) => {
  const temporaryBase = resolve(tmpdir());
  const directory = mkdtempSync(join(temporaryBase, "orbitchat-native-signing-test-"));
  try {
    const created = spawnSync("python", ["-c", fixtureSource, directory, fixture], {
      encoding: "utf8",
      env: fixtureEnvironment,
    });
    assert.equal(created.status, 0, created.stderr);
    return action(directory);
  } finally {
    assert.ok(
      resolve(directory).startsWith(temporaryBase + sep + "orbitchat-native-signing-test-"),
    );
    rmSync(directory, { recursive: true, force: true });
  }
};

test(
  "actual inline signer verification rejects foreign run origins before signing",
  { skip: process.platform !== "win32" },
  () => {
    for (const field of ["repository", "commit", "ref", "run_id", "run_attempt"]) {
      withFixture(`origin:${field}`, (directory) => {
        const result = spawnSync(
          "pwsh",
          ["-NoProfile", "-NonInteractive", "-Command", verifyInline],
          { cwd: directory, env: fixtureEnvironment, encoding: "utf8" },
        );
        assert.notEqual(result.status, 0, field);
        assert.match(result.stderr, /Unsigned native origin does not match/, field);
      });
    }
  },
);

test(
  "actual inline signer verification accepts complete unsigned PE data without executing it",
  { skip: process.platform !== "win32" },
  () => {
    withFixture("valid", (directory) => {
      const result = spawnSync(
        "pwsh",
        ["-NoProfile", "-NonInteractive", "-Command", verifyInline],
        { cwd: directory, env: fixtureEnvironment, encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      for (const name of ["orbitchat.exe", "orbitchat-update.exe"])
        assert.equal(
          readFileSync(join(directory, "signing-work", name))
            .subarray(0, 2)
            .toString(),
          "MZ",
        );
      assert.equal(
        readFileSync(join(directory, "signing-work/licenses/NOTICE"), "utf8"),
        "owned license",
      );
    });
  },
);

test(
  "every inline release PowerShell step parses before hosted execution",
  { skip: process.platform !== "win32" },
  () => {
    const parser =
      "$tokens=$null; $errors=$null; [System.Management.Automation.Language.Parser]::ParseInput($env:ORBITCHAT_SCRIPT_UNDER_TEST,[ref]$tokens,[ref]$errors) | Out-Null; if ($errors.Count) {$errors | Format-List | Out-String | Write-Error; exit 1}";
    for (const [jobId, job] of Object.entries(workflow.jobs)) {
      for (const step of job.steps.filter((step) => step.run && step.shell === "pwsh")) {
        const result = spawnSync("pwsh", ["-NoProfile", "-NonInteractive", "-Command", parser], {
          encoding: "utf8",
          env: { ...fixtureEnvironment, ORBITCHAT_SCRIPT_UNDER_TEST: step.run },
        });
        assert.equal(result.status, 0, `${jobId}: ${step.name}: ${result.stderr}`);
      }
    }
  },
);

test(
  "actual inline signer verification rejects stale inventory and unsafe owned archives",
  { skip: process.platform !== "win32" },
  () => {
    for (const [fixture, reason] of [
      ["stale", /Native owned-file integrity mismatch/],
      ["unowned", /Native owned-file set mismatch/],
      ["case-duplicate", /Unsafe native archive namespace/],
      ["reserved", /Unsafe native archive path/],
      ["alias", /Unsafe native archive path/],
      ["symlink", /Unsafe native archive namespace/],
    ]) {
      withFixture(fixture, (directory) => {
        const result = spawnSync(
          "pwsh",
          ["-NoProfile", "-NonInteractive", "-Command", verifyInline],
          { cwd: directory, env: fixtureEnvironment, encoding: "utf8" },
        );
        assert.notEqual(result.status, 0, fixture);
        assert.match(result.stderr, reason, fixture);
      });
    }
  },
);

test(
  "unsigned provenance helper records complete controlled inventory and rejects stale bytes",
  { skip: process.platform !== "win32" },
  () => {
    const helper = fileURLToPath(
      new URL("client/native/scripts/native-release-provenance.ps1", root),
    );
    for (const fixture of ["valid", "stale"]) {
      withFixture(fixture, (directory) => {
        const output = join(directory, "RECORDED.json");
        const result = spawnSync(
          "pwsh",
          [
            "-NoProfile",
            "-NonInteractive",
            "-File",
            helper,
            "-Mode",
            "unsigned",
            "-Payload",
            join(directory, "signing-input/windows-unsigned-payload.zip"),
            "-Output",
            output,
          ],
          { cwd: directory, env: fixtureEnvironment, encoding: "utf8" },
        );
        if (fixture === "stale") {
          assert.notEqual(result.status, 0);
          assert.match(result.stderr, /Native owned-file integrity mismatch/);
        } else {
          assert.equal(result.status, 0, result.stderr);
          const original = JSON.parse(
            readFileSync(join(directory, "signing-input/UNSIGNED_PROVENANCE.json"), "utf8"),
          );
          const actual = JSON.parse(readFileSync(output, "utf8").replace(/^\uFEFF/, ""));
          assert.equal(actual.archive_sha256, original.archive_sha256);
          assert.equal(actual.inventory_sha256, original.inventory_sha256);
          assert.deepEqual(Object.keys(actual.executables).sort(), [
            "orbitchat-update.exe",
            "orbitchat.exe",
          ]);
          for (const [name, expected] of Object.entries(original.executables)) {
            assert.equal(actual.executables[name].sha256, expected.sha256);
            assert.equal(actual.executables[name].size, expected.size);
          }
        }
      });
    }
  },
);
