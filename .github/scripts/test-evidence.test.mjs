import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { validateReport, executeEvidence, redact } from "./test-evidence.mjs";
const entry = platform => ({platform, kind:"automated", area:"client", command:"npm run test:unit", environment:"Node 22 disposable runner", result:"PASS", source:"self-reported",artifact:"local/unit.log"});
const body = tests => `## Test Evidence\n\n\`\`\`json\n${JSON.stringify({version:1, tests, limitations:[]})}\n\`\`\`\n\n## Other\n`;
test("valid report", () => assert.deepEqual(validateReport(body([entry("Windows"),entry("Linux")])),[]));
test("missing section and malformed JSON", () => { assert.ok(validateReport("tested").length); assert.ok(validateReport("## Test Evidence\n```json\n{\n```").length); });
test("ambiguous claim rejected", () => assert.ok(validateReport(body([{...entry("Windows"), command:"tested"},entry("Linux")])).length));
for(const result of ["SKIPPED","FAIL","NOT RUN"]) test(`${result} requires reason`, () => {
 const t={...entry("Linux"),result}; assert.ok(validateReport(body([entry("Windows"),t])).length);
 assert.deepEqual(validateReport(body([entry("Windows"),{...t,reason:"Runner unavailable"}])),[]);
});
for(const platform of ["Windows","Linux"]) test(`${platform}-only must acknowledge other platform`, () => assert.ok(validateReport(body([entry(platform)])).length));
test("CI URL is structural, not proof",()=>{
 const t={...entry("Linux"),source:"ci-produced"}; assert.ok(validateReport(body([entry("Windows"),t])).length);
 assert.ok(validateReport(body([entry("Windows"),{...t,ci:"https://github.com/socir9/OrbitChat/actions/runs/123/job/456"}])).length);
});
test("manual is explicitly self-reported",()=>{
 const t={...entry("Linux"),kind:"manual", command:"Open settings; check focus order"};
 assert.deepEqual(validateReport(body([entry("Windows"),t])),[]);
 assert.ok(validateReport(body([entry("Windows"),{...t,source:"ci-produced"}])).length);
});
test("process result is derived from actual execution",async()=>{
 const dir=await mkdtemp(path.join(tmpdir(),"orbit-evidence-"));
 try { for(const code of [0,7]) {
 const output=path.join(dir,`result-${code}.json`);
 assert.equal(await executeEvidence(output,process.execPath,["-e",`process.exit(${code})`],{}),code);
 const record=JSON.parse(await readFile(output,"utf8")); assert.equal(record.result,code?"FAIL":"PASS"); assert.equal(record.source,"local-process");
 } } finally { await rm(dir,{recursive:true,force:true}); }
});
test("credential redaction",()=>assert.equal(redact("Bearer abc secretvalue",{TEST_PASSWORD:"secretvalue"}),"Bearer [redacted] [redacted]"));

test("null report is rejected without crashing",()=>assert.ok(validateReport("## Test Evidence\n```json\nnull\n```\n").length));
