import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync, symlinkSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { it, expect } from 'vitest';
import { project, temp, reporterPair } from './runners/node-test/ci-record-kit.js';
import { installJest } from './helpers/jest-env.js';
import { openHarness } from './scheduler/vitest-harness.js';
import { openRepoStore } from './scheduler/repo.js';
import { daemonCoverage } from './ci/export-harness.js';
import { createNodeTestAdapter } from '../src/runners/node-test/adapter.js';
import { createJestAdapter } from '../src/runners/jest/adapter.js';
import { ciCommand } from '../src/cli/ci.js';
import { settled } from './ci/settled.js';
import { unobservedEnv } from '../src/runners/observe/runtime.js';
import { readPart } from '../src/core/ci/parts.js';
import { headerOf } from './ci/export-harness.js';
import { exportResults } from '../src/core/store/transfer.js';
import { TS_WORKER } from './code/coverage/payloads.js';
import { buildRecord } from '../src/core/code/coverage/record.js';
import { worktreeIdFor } from '../src/core/fs/git-layout.js';

const ROOT=resolve(import.meta.dirname,'..');
const DEST=process.env.REVIEW_SNAPSHOT!;
const MODE=process.env.REVIEW_MODE ?? 'plain';
const modes=MODE==='plain'?['plain']:['spy','throw','fake'];
const pools=['threads','forks','vmThreads'];
const nt={name:'nt',include:['nt/*.test.cjs'],argv:[],env:{}};
const jest={name:'jest',config:'jest.config.cjs',include:[],exclude:[],args:[],env:{}};
const actionNames=['self','spawn-inherit','spawn-own','exec-inherit','exec-own','fork-inherit','fork-own','execFileSync-inherit','execFileSync-own','worker-inherit','worker-own','worker-shared'];
const actions=`const cp=require('node:child_process'),fs=require('node:fs'),path=require('node:path');
const { Worker,SHARE_ENV }=require('node:worker_threads');
const {once}=require('node:events');
exports.run=async function(tag,dynamic){
  const dir=__dirname;
  const read=(name)=>fs.readFileSync(path.join(dir,'data',tag+'-'+name+'.txt'),'utf8');
  read('self');
  if(dynamic) await import(require('node:url').pathToFileURL(path.join(dir,'dynamic.mjs')).href);
  for(const own of [false,true]){
    const env=own?{env:{}}:{}; const suffix=own?'own':'inherit';
    const args=(name)=>[path.join(dir,'child.cjs'),tag+'-'+name+'-'+suffix];
    await new Promise((ok,bad)=>{ const c=cp.spawn(process.execPath,args('spawn'),env); c.on('error',bad);c.on('exit',c=>c===0?ok():bad(new Error('spawn '+c))); });
    await new Promise((ok,bad)=>cp.exec('"'+process.execPath+'" "'+args('exec')[0]+'" '+args('exec')[1],env,(e)=>e?bad(e):ok()));
    await new Promise((ok,bad)=>{const a=args('fork'); const c=cp.fork(a[0],[a[1]],{...env,silent:true});c.on('error',bad);c.on('exit',c=>c===0?ok():bad(new Error('fork '+c)));});
    cp.execFileSync(process.execPath,args('execFileSync'),env);
    await new Promise((ok,bad)=>{const w=new Worker(path.join(dir,'worker.cjs'),{...env,execArgv:[],workerData:tag+'-worker-'+suffix});w.on('error',bad);w.on('exit',c=>c===0?ok():bad(new Error('worker '+c)));});
  }
  await new Promise((ok,bad)=>{const w=new Worker(path.join(dir,'worker.cjs'),{env:SHARE_ENV,execArgv:[],workerData:tag+'-worker-shared'});w.on('error',bad);w.on('exit',c=>c===0?ok():bad(new Error('worker shared '+c)));});
};
`;
function testSource(runner:string,tag:string,mode:string){
  const vit=runner!=='nt'&&runner!=='jest';
  const pre=vit?`import {test,vi} from 'vitest';` : runner==='nt'?`const {test,mock}=require('node:test');`:'';
  const spy=vit?'vi.spyOn':runner==='nt'?'mock.method':'jest.spyOn';
  const fake=vit?`vi.useFakeTimers({toFake:['Date'],now:0});`:runner==='nt'?`mock.timers.enable({apis:['Date'],now:0});`:`jest.useFakeTimers({now:0,doNotFake:['hrtime','nextTick','performance','queueMicrotask','setImmediate','clearImmediate','setTimeout','clearTimeout','setInterval','clearInterval']});`;
  const unFake=vit?'vi.useRealTimers();':runner==='nt'?'mock.timers.reset();':'jest.useRealTimers();';
  const restore=runner==='nt'?'mock.restoreAll();':'p.mockRestore();s.mockRestore();';
  return `${pre}
const {run}=require('../actions.cjs');
test('records ${tag}',async()=>{
 const originalP=JSON.parse,originalS=JSON.stringify;
 ${mode==='spy'?`const p=${spy}(JSON,'parse'),s=${spy}(JSON,'stringify');`:''}
 ${mode==='throw'?`JSON.parse=()=>{throw new Error('test parse replacement');};JSON.stringify=()=>{throw new Error('test stringify replacement');};`:''}
 ${mode==='fake'?fake:''}
 try {
  ${mode==='spy'?`JSON.parse('{"mine":1}');JSON.stringify({mine:1});`:''}
  await run('${tag}',${runner!=='jest'});
  ${mode==='spy'?`if(p.mock.calls.length!==1||s.mock.calls.length!==1)throw new Error('spy counts '+p.mock.calls.length+','+s.mock.calls.length);`:''}
 }finally{
 ${mode==='spy'?restore:''}
 ${mode==='throw'?'JSON.parse=originalP;JSON.stringify=originalS;':''}
 ${mode==='fake'?unFake:''}
 }
},60000);
`;
}
function normalize(x:any, root:string):any {
 if(typeof x==='string')return x.replaceAll(root,'<root>');
 if(Array.isArray(x))return x.map(v=>normalize(v,root)).sort((a,b)=>JSON.stringify(a).localeCompare(JSON.stringify(b)));
 if(x&&typeof x==='object')return Object.fromEntries(Object.keys(x).sort().filter(k=>!['durationMs','createdAt','cost','o','firstSeen','lastSeen','runId'].includes(k)).map(k=>[k,normalize(x[k],root)]));
 return x;
}
function evidenceChecks(observed:any[],files:string[],label:string){
 for(const file of files){
  const o=observed.find(o=>o.testFile?.path===file);
  expect(o,`${label} ${file} observation`).toBeDefined();
  const all=JSON.stringify(o);
  const tag=file.split('/').at(-1)!.split('.')[0];
  for(const name of actionNames)expect(all,`${label} ${file} ${name}`).toContain(`data/${tag}-${name}.txt`);
  for(const name of ['child.cjs','worker.cjs'])expect(all,`${label} ${file} child ${name}`).toContain(name);
 }
}
for(const mode of modes)it(`independent mixed recording ${mode}`,{timeout:480000},async()=>{
 const files:any={
  'package.json':'{"name":"independent-json-probe","private":true}',
  'vitest.config.mjs':`export default {test:{fileParallelism:false,maxWorkers:1,projects:${JSON.stringify(pools.map(pool=>({test:{name:pool,pool,include:[`vt-${pool}/*.test.ts`],maxWorkers:1,fileParallelism:false}})))}}};`,
  'jest.config.cjs':`module.exports={testEnvironment:'node',testMatch:['<rootDir>/jt/*.test.cjs'],maxWorkers:1};`,
  'squeal.config.json':JSON.stringify({nodeTest:[nt],jest:[jest],observe:{runtimeInputs:true},coverage:{enabled:true,children:true}}),
  'actions.cjs':actions,
  'child.cjs':`require('node:fs').readFileSync(require('node:path').join(__dirname,'data',process.argv[2]+'.txt'));require('./child-module.cjs');`,
  'worker.cjs':`require('node:fs').readFileSync(require('node:path').join(__dirname,'data',require('node:worker_threads').workerData+'.txt'));require('./worker-module.cjs');`,
  'child-module.cjs':'module.exports=1;', 'worker-module.cjs':'module.exports=2;',
  'dynamic.mjs':`import fs from 'node:fs'; fs.readFileSync(new URL('./dynamic.txt',import.meta.url));export const value=1;`,
  'dynamic.txt':'dynamic',
 };
 const testFiles:string[]=[];
 for(const runner of [...pools,'nt','jest'])for(const sibling of ['a','b']){
  const tag=runner+'-'+sibling; const folder=runner==='nt'?'nt':runner==='jest'?'jt':`vt-${runner}`;
  const file=folder+'/'+tag+'.test.'+(['nt','jest'].includes(runner)?'cjs':'ts');
  files[file]=testSource(runner,tag,mode);testFiles.push(file);
  for(const action of actionNames)files[`data/${tag}-${action}.txt`]=`${tag}-${action}`;
 }
 const root=project(files);
 symlinkSync(join(ROOT,'node_modules/vitest'),join(root,'node_modules/vitest'));
 const savedTemp=process.env.TMPDIR;mkdirSync('/tmp/row1116-shared-jest',{recursive:true});process.env.TMPDIR='/tmp/row1116-shared-jest';let jestInstall;try{jestInstall=installJest(30);}finally{if(savedTemp===undefined)delete process.env.TMPDIR;else process.env.TMPDIR=savedTemp;}
 symlinkSync(join(jestInstall,'node_modules/jest'),join(root,'node_modules/jest'));
 const collected:any[]=[];
 const basicCoverage={enabled:()=>true,children:()=>true,collected:(r:any)=>collected.push(r)};
 const node=await createNodeTestAdapter(nt,{root,coverage:basicCoverage});
 const jestAdapter=await createJestAdapter(jest,{root,coverage:basicCoverage,cacheDir:temp(),warm:false});
 const reports:any[]=[];
 const capture=(a:any)=>({...a,run:async(f:any,o:any)=>{const r=await a.run(f,{...o,observeIgnored:true});reports.push(r);return r;}});
 const common=join(root,'.git');
 const h=await openHarness(root,openRepoStore(common),common,{observe:true,coverage:{...daemonCoverage(),children:()=>true,collected:(r:any)=>collected.push(r)},adapters:[capture(node),capture(jestAdapter)],policy:{observe:{runtimeInputs:true},baseline:{onStart:'lookup-only'},nodeTest:[nt],jest:[jest]}});
 const runVitest=h.runner.run.bind(h.runner);h.runner.run=(files,options)=>runVitest(files,{...options,observeIgnored:true});
 await h.scheduler.start();await h.scheduler.requestFullSuite();await h.quiet({limitMs:240000});
 reports.push(...h.runner.runs.map(r=>r.report));
 const failures=reports.flatMap(r=>r.results.filter((x:any)=>x.outcome!=='pass').map((x:any)=>({file:x.check.testPath,errors:x.errors,outcome:x.outcome})));
 console.log('DAEMON',mode,'reports',reports.length,'completed',reports.flatMap(r=>r.completedFiles).length,'coverage',collected.length,'failures',JSON.stringify(failures));
 expect(failures).toEqual([]);
 const observed=reports.flatMap(r=>r.observed??[]);
 console.log('DAEMON-OBSERVED',mode,JSON.stringify(observed));
 const reads=reports.flatMap(r=>r.reads??r.observed??[]);
 evidenceChecks(reads,testFiles.filter(f=>!f.includes('vmThreads')),'daemon');
 const {bundle}=exportResults(h.store,worktreeIdFor(root),await headerOf(root));
 console.log('DAEMON-EXPORT',mode,'files',bundle.testFiles.length);
 expect(bundle.testFiles.length).toBeGreaterThanOrEqual(8);
 const records=collected.flatMap(run=>run.files.map((file:any)=>({testFile:file.testFile,sources:buildRecord(file,JSON.parse(readFileSync(file.payload,'utf8')).result,'sha1',new Map()).sources})));
 console.log('DAEMON-RECORDS',mode,records.length);
 expect(records.length).toBeGreaterThanOrEqual(8);
 const daemon={environments:bundle.environments,observed,reads,loaded:reports.flatMap(r=>r.loaded??[]),testFiles:bundle.testFiles,coverage:records};
 const out=join(temp(),'parts');
 const env=settled({...process.env,...unobservedEnv(process.env)});
 const io={cwd:root,env,stdout:(s:string)=>console.log('CI-OUT',s),stderr:(s:string)=>console.log('CI-ERR',s)};
 const commands=[
  [process.execPath,join(root,'node_modules/vitest/vitest.mjs'),'run'],
  [process.execPath,'--test','--test-reporter=spec','--test-reporter-destination=stdout',...reporterPair(),...testFiles.filter(f=>f.startsWith('nt/'))],
  [process.execPath,join(root,'node_modules/jest/bin/jest.js'),'--runInBand'],
 ];
 for(const command of commands){const code=await ciCommand(['record','--out',out,'--',...command],io,{mapWorker:TS_WORKER});expect(code,command.join(' ')).toBe(0);}
 const parts=readdirSync(out).map(f=>readPart(join(out,f))) as any[];
 const ciObserved=parts.flatMap(p=>p.testFiles.map((f:any)=>({testFile:{project:f.project,path:f.path},...f.observed})));
 evidenceChecks(ciObserved,testFiles.filter(f=>!f.startsWith('jt/')&&!f.startsWith('nt/')&&!f.includes('vmThreads')),'ci');
 const allEvidence=JSON.stringify(parts.map(p=>p.evidence));
 for(const path of testFiles.filter(f=>f.startsWith('nt/'))){const tag=path.split('/').at(-1)!.split('.')[0];for(const name of actionNames)expect(allEvidence,`ci evidence ${tag} ${name}`).toContain(`data/${tag}-${name}.txt`);}
 const file=join(temp(),'export.json.gz');
 expect(await ciCommand(['export','--parts',out,'--out',file],io,{tempDir:temp()})).toBe(0);
 const exported=JSON.parse(gunzipSync(readFileSync(file)).toString());
 expect(exported.testFiles.length).toBeGreaterThan(0);
 const ciRecords=parts.flatMap(p=>p.coverage?.records??[]).length;
 console.log('CI-SUMMARY',mode,'parts',parts.length,'files',parts.flatMap(p=>p.testFiles).length,'exported',exported.testFiles.length,'coverage',ciRecords);
 expect(ciRecords).toBeGreaterThanOrEqual(4);
 const coverageOf=(p:any,r:any)=>({...r,sources:r.sources.map((i:number)=>p.coverage.sources[i])});
 const ci={files:parts.flatMap(p=>p.testFiles.map((f:any)=>({...f,...(f.record===undefined?{}:{record:coverageOf(p,p.coverage.records[f.record])})}))),evidence:parts.map(p=>p.evidence),exportedFiles:exported.testFiles,coverage:parts.map(p=>p.coverage===undefined?undefined:{...p.coverage,records:p.coverage.records.map((r:any)=>coverageOf(p,r))})};
 mkdirSync(DEST,{recursive:true});writeFileSync(join(DEST,mode+'.json'),JSON.stringify(normalize({daemon,ci},root),null,2));
});

if(MODE==='plain'&&ROOT==='/tmp/head')it('new isolation-none validity case preserves output',{timeout:240000},async()=>{
 const {compareTrees}=await import('./keys/validity/compare.js');
 const {CASES}=await import('./keys/validity/cases/index.js');
 const cases=CASES.filter(c=>c.name.includes('(032-1116)'));
 expect(cases).toHaveLength(1);
 const compared=await compareTrees({baseline:'/tmp/base',candidate:'/tmp/head',cases,work:temp()});
 console.log('VALIDITY-1116',JSON.stringify(compared.cases.map(c=>({name:c.name,keysEqual:c.keysEqual,outputsEqual:c.outputsEqual,baseline:c.baseline.outputs,candidate:c.candidate.outputs,wording:c.candidate.wording}))));
 expect(compared.cases).toHaveLength(1);
 expect(compared.cases[0].keysEqual).toBe(true);expect(compared.cases[0].outputsEqual).toBe(true);
});
