import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { executeEvidence, validateReport } from "./test-evidence.mjs";
import { verifyMachineEvidence, githubApi } from "./verify-machine-evidence.mjs";

const sha = "a".repeat(40);
const command = JSON.stringify([process.execPath, "-e", "process.exit(0)"]);
const name = "machine-evidence-linux-quality-42-1";
const expected = { repository: "socir9/OrbitChat", commit: sha, sourceCommit: sha, run: "42", attempt: "1", workflow: "Client", platform: "linux", jobs: [{id:"linux-quality",name:"Linux quality",suites:["quality"],commands:{quality:[command]},artifacts:["linux-quality-{sha}"]}] };
const start = "2026-09-08T10:00:00Z", finish = "2026-09-08T10:10:00Z";
function fixture() {
  const record = { version:2,source:"ci-produced",repository:expected.repository,commit:sha,sourceCommit:sha,run:"42",attempt:"1",workflow:"Client",platform:"linux",job:"linux-quality",suite:"quality",command,result:"PASS",exitCode:0,artifact:name,artifacts:[`linux-quality-${sha}`],_downloadedFrom:name,started:start,finished:finish };
  const data = {
    run:{id:42,run_attempt:1,name:"Client",head_sha:sha,repository:{full_name:expected.repository}},
    jobs:{total_count:1,jobs:[{id:7,run_id:42,name:"Linux quality",status:"completed",conclusion:"success",started_at:start,completed_at:finish}]},
    artifacts:{total_count:2,artifacts:[name,`linux-quality-${sha}`].map((name,i)=>({id:i+1,name,size_in_bytes:100,expired:false,workflow_run:{id:42,head_sha:sha}}))},
  };
  return {record,data,api:async route => structuredClone(route.includes("/actions/jobs/")?data.jobs.jobs.find(j=>route.endsWith("/"+j.id)):route.includes("/jobs?")?data.jobs:route.includes("/artifacts?")?data.artifacts:data.run)};
}
test("bare PASS and invented CI URL cannot establish automated evidence",()=>{
  assert.ok(validateReport("PASS").length);
  const f=fixture();
  const tests=["Windows","Linux"].map(platform=>({platform,kind:"automated",area:"client",command:"npm run test:release",environment:"claimed runner",result:"PASS",source:"ci-produced",artifact:"fake",ci:"https://github.com/socir9/OrbitChat/actions/runs/42/job/7"}));
  assert.ok(validateReport(`## Test Evidence\n\`\`\`json\n${JSON.stringify({version:1,tests,limitations:[]})}\n\`\`\``).length);
  assert.equal(f.record.source,"ci-produced");
});
for (const [name, mutate] of [
  ["nonexistent job", f=>{f.data.jobs.jobs=[];}],
  ["nonexistent artifact", f=>{f.data.artifacts.artifacts=[];}],
  ["wrong commit SHA", f=>{f.record.commit="b".repeat(40);}],
  ["wrong source SHA", f=>{f.data.run.head_sha="b".repeat(40);}],
  ["another platform", f=>{f.record.platform="win32";}],
  ["manual evidence", f=>{f.record.source="self-reported";}],
  ["failed actual job", f=>{f.data.jobs.jobs[0].conclusion="failure";}],
  ["failed process", f=>{f.record.exitCode=7;}],
  ["different repository", f=>{f.data.run.repository.full_name="other/repo";}],
  ["stale attempt", f=>{f.record.attempt="2";}],
  ["wrong downloaded artifact", f=>{f.record._downloadedFrom="forged";}],
  ["substituted command", f=>{f.record.command=JSON.stringify(["echo","PASS"]);}],
  ["missing output artifact", f=>{f.data.artifacts.artifacts.pop();}],
  ["expired artifact", f=>{f.data.artifacts.artifacts[0].expired=true;}],
]) test(`${name} cannot satisfy platform gate`,async()=>{const f=fixture();mutate(f);await assert.rejects(verifyMachineEvidence([f.record],expected,f.api));});
test("stale job listing requires successful matching job detail, never an assumed PASS",async()=>{
  const f=fixture();
  const api=async route=>{
    if(route.includes("/jobs?")) {
      const result=await f.api(route);
      result.jobs[0].status="in_progress";result.jobs[0].conclusion=null;result.jobs[0].completed_at=null;
      return result;
    }
    return f.api(route);
  };
  assert.equal((await verifyMachineEvidence([f.record],expected,api)).result,"PASS");
  for(const change of [
    j=>{j.status="in_progress";j.conclusion=null;},
    j=>{j.conclusion="failure";},
    j=>{j.id=99;},
    j=>{j.name="Another job";},
    j=>{j.run_id=99;},
  ]) {
    const invalidApi=async route=>{
      const result=await api(route);
      if(route.includes("/actions/jobs/"))change(result);
      return result;
    };
    await assert.rejects(verifyMachineEvidence([f.record],expected,invalidApi));
  }
});
test("nonexistent run/API denial fails closed",async()=>{
  const f=fixture();
  for(const status of [403,404])await assert.rejects(verifyMachineEvidence([f.record],expected,githubApi("fake",async()=>({ok:false,status}))));
});
test("manual claims remain self-reported and cannot enter machine verification",async()=>{
  const tests=["Windows","Linux"].map(platform=>({platform,kind:"manual",area:"visual",command:"Inspect screenshot",environment:"local desktop",result:"PASS",source:"self-reported",artifact:"review.png"}));
  assert.deepEqual(validateReport(`## Test Evidence\n\`\`\`json\n${JSON.stringify({version:1,tests,limitations:[]})}\n\`\`\``),[]);
  const f=fixture();f.record.source="self-reported";await assert.rejects(verifyMachineEvidence([f.record],expected,f.api));
});
test("genuine wrapper execution accepted against matching API fixture; this is NOT a live CI run",async()=>{
  const dir=await mkdtemp(path.join(tmpdir(),"orbit-machine-evidence-"));
  try {
    const output=path.join(dir,"result.json");
    const env={...process.env,GITHUB_ACTIONS:"true",GITHUB_REPOSITORY:expected.repository,GITHUB_SHA:sha,ORBITCHAT_SOURCE_SHA:sha,GITHUB_RUN_ID:"42",GITHUB_RUN_ATTEMPT:"1",GITHUB_WORKFLOW:"Client",GITHUB_JOB:"linux-quality",ORBITCHAT_EVIDENCE_SUITE:"quality",ORBITCHAT_EVIDENCE_ARTIFACTS:`linux-quality-${sha}`};
    assert.equal(await executeEvidence(output,process.execPath,["-e","process.exit(0)"],env),0);
    const record=JSON.parse(await readFile(output,"utf8"));record._downloadedFrom=name;
    const f=fixture();f.data.jobs.jobs[0].started_at=record.started;f.data.jobs.jobs[0].completed_at=record.finished;
    const result=await verifyMachineEvidence([record],{...expected,platform:process.platform},f.api);
    assert.equal(result.result,"PASS");assert.equal(result.verified[0].jobId,7);
  } finally {await rm(dir,{recursive:true,force:true});}
});
