// Throwaway deterministic research probe. No SSH, remote host, or test runner.
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { shareMachine, FreshMachine } from '../../../../../../src/core/runner-host/remote/machine-share.ts';
import { withRemoteLane } from '../../../../../../src/core/runner-host/remote/lane.ts';
import { NO_TRAITS } from '../../../../../../src/core/types/runner-traits.ts';

const dir = mkdtempSync(fileURLToPath(new URL('./scratch-', import.meta.url)));
const hook = `${dir}/hook.mjs`;
writeFileSync(hook, `if (process.argv[2] === 'acquire') console.log(JSON.stringify({v:1,id:'mock',destination:'unused.invalid',sleepOnIdle:true}));`);
let clock = 0, probes = 0, connects = 0, localCalls = 0, lostCalls = 0;
let measured = 21;
const events = [];
const env = { ...process.env, XDG_STATE_HOME: `${dir}/state`, HOME: `${dir}/home` };
const laneConfig = {
  provider: 'command', providerConfig: Object.fromEntries(['acquire','wake','sleep','release'].map(k => [k,[process.execPath,hook,k]])),
  runners:['vitest'], lanes:['background'], planning:'remote', coverage:'off', environmentMode:'match-local',
  diskCheck:{enabled:true,maxWriteMs:10,onSlowDisk:'refuse'}, whenLost:'not-run', node:'node', cache:'.cache', idleSleepMinutes:10,
};
const share = shareMachine({lane:laneConfig, env, now:()=>clock, daemonLive:()=> 'alive', request:{repositoryKey:dir,worktreeId:'probe',worktreeRoot:dir,commonDir:`${dir}/.git`,remoteUrls:[],nodeVersion:process.version,env,log:line=>events.push(line)}});
const deniedLocal = async()=>{localCalls++; throw new Error('Unexpected local planning');};
const local = {name:'vitest',adapterVersion:'probe',traits:NO_TRAITS,testFiles:deniedLocal,environment:deniedLocal,affected:deniedLocal,closure:deniedLocal,enumerate:deniedLocal,run:deniedLocal,invalidate:async()=>({recreatedProjects:[]}),close:async()=>{}};
const disk = async()=>{probes++; return {medianMs:measured,samplesMs:[measured]};};
const connect = async()=>{
  connects++;
  const check = async()=>{const {machine}=await share.reach(); await share.checkDisk(machine,disk);};
  await check().catch(async error=>{if(error instanceof FreshMachine) return check(); throw error;});
  throw new Error('Probe stops before starting a remote host');
};
const lane = withRemoteLane({root:dir,version:'0.1.704',local,target:'mock',planning:'remote',whenLost:'not-run',eager:false,now:()=>clock,connect,activity:()=>share.activity(),lost:()=>{lostCalls++;share.lost();},status:line=>events.push(line),log:line=>events.push(line)});
share.join(lane);
const snapshots=[];
const ask=async(at)=>{
  clock=at;
  const error=await lane.testFiles().then(()=>null,e=>e.message);
  snapshots.push({at,connects,probes,localCalls,lostCalls,error,report:lane.report()});
};
try {
  await ask(0);
  assert.equal(probes, 2);
  await ask(299_999);
  assert.equal(connects, 1);
  await ask(300_000);
  assert.equal(probes, 4);
  assert.equal(lane.report().nextCheckAt, 600_000);
  await ask(600_000);
  assert.equal(probes, 5);
  assert.equal(lane.report().nextCheckAt, 900_000);
  measured = 0.5;
  await ask(900_000);
  assert.equal(probes, 6);
  assert.equal(localCalls, 0);
  assert.equal(snapshots.at(-1).error.includes('Probe stops before starting a remote host'), true);
  console.log(JSON.stringify({version:'0.1.704', simulationMinutes:15, snapshots,
    acceptedHealthyDisk:true, limitation:'No remote runner starts; final connection error is the deliberate probe stop.'}, null, 2));
} finally {
  await lane.close();
  await share.release();
  rmSync(dir,{recursive:true,force:true});
}
