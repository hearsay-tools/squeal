// Throwaway public-process/commit/import probes. Isolated Actions runners only.
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {spawn} from 'node:child_process';
import os from 'node:os';
import {side,dir,report,fixture,test,write,run,cell,finish,sql,pause,until,alive} from './round2-kit.mjs';
const vitest=f=>{fs.symlinkSync(process.env.PROBE_DEPS,path.join(f.root,'node_modules'),'dir');write(f.root,'vitest.config.mjs',"import{defineConfig}from'vitest/config';export default defineConfig({test:{include:['test/*.test.mjs']}});\n");};
const config=(f,edit)=>{const p=path.join(f.root,'squeal.config.json'),c=JSON.parse(fs.readFileSync(p,'utf8'));edit(c);fs.writeFileSync(p,JSON.stringify(c));};
const pidOf=f=>{try{const p=JSON.parse(f.cli('ps','--repo','--json').stdout);return p.repositories.flatMap(r=>r.daemons).find(d=>d.root===f.root)?.pid;}catch{return null;}};
const signal=(pid,s)=>{if(pid&&alive(pid))process.kill(pid,s);};
const stateQuery="SELECT s.worktree_id,s.threshold,s.outcome,count(*) AS n FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path LIKE 'src/%' AND s.measure='complexity' GROUP BY 1,2,3";
async function ciFixture(name,{partial=false,flavor=false,shared=false,reads=false}={}){
 const files={'src/a.mjs':'export const a=1;\n','src/generated.txt':'original\n','install.cjs':"const fs=require('node:fs');if(process.env.S5_CHECKOUT_FAIL==='1'){console.error('S5-INSTALL-TAIL');process.exit(7)}if(process.env.S5_MUTATE_CHECKOUT==='1')fs.writeFileSync('src/generated.txt','changed\\n');\n"};
 for(const n of reads?['a','b','c']:['a','plain'])files[`test/${n}.test.mjs`]=`import{test}from'node:test';import assert from'node:assert/strict';import{a}from'../src/a.mjs';${reads?"import{readFileSync}from'node:fs';":''}test('${n}',()=>{assert.equal(a,1);${flavor?"assert.equal(process.env.S5_FLAVOR,'ci');":''}${reads?"assert.equal(readFileSync(new URL('../data/input.txt',import.meta.url),'utf8'),'good\\n');":''}});\n`;
 if(reads)files['data/input.txt']='good\n';
 const f=fixture(name,files,{coverage:{enabled:false},env:{allowlist:flavor?['S5_FLAVOR']:[]},...(shared?{shared:{ref:'refs/squeal'}}:{})});
 write(f.root,'package.json',JSON.stringify({name:'s5-round2-fixture',private:true,type:'module',scripts:{preinstall:'node install.cjs'}}));
 const lock=run('npm',['install','--package-lock-only','--ignore-scripts','--offline'],{cwd:f.root,env:f.env});f.save();
 const a=f.git('rev-parse','HEAD');Object.assign(f.env,{CI:'true',GITHUB_REPOSITORY:'s5/fixture',GITHUB_RUN_ID:'7',GITHUB_REF:'refs/heads/main',GITHUB_EVENT_NAME:'push',GITHUB_SHA:a});if(flavor)f.env.S5_FLAVOR='ci';
 const parts=path.join(f.env.TMPDIR,'parts'),bundle=path.join(f.env.TMPDIR,'results.json.gz');
 const tests=partial?['test/plain.test.mjs']:Object.keys(files).filter(n=>n.endsWith('.test.mjs'));
 await pause(2300);
 f.env.S5_NODE=process.execPath;
 const record=f.cli('ci','record','--out',parts,'--','sh','-c','exec "$S5_NODE" --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr "$@"','s5-node-tests',...tests),exported=f.cli('ci','export','--parts',parts,'--out',bundle);
 const data=fs.existsSync(bundle)?JSON.parse(gunzipSync(fs.readFileSync(bundle))):null;
 const partFiles=fs.existsSync(parts)?fs.readdirSync(parts).filter(n=>n.endsWith('.json')).map(n=>JSON.parse(fs.readFileSync(path.join(parts,n),'utf8'))):[];
 const recordedFiles=partFiles.reduce((n,p)=>n+(p.testFiles?.length??0),0);
 if(recordedFiles===0||!data?.testFiles?.length||!data?.results?.length)throw Error('CI precondition failed: '+JSON.stringify({recordedFiles,record,exported,bundleFiles:data?.testFiles?.length,bundleResults:data?.results?.length}));
 return {f,a,parts,bundle,setup:{lock,record,recordedFiles,exported,bundle:data}};
}
function origin(f){const p=path.join(dir,path.basename(path.dirname(f.root))+'-origin.git');run('git',['init','--bare','-b','main',p],{env:f.env});f.git('remote','add','origin',p);f.git('push','-u','origin','main');f.git('fetch','origin');f.git('remote','set-head','origin','main');return p;}
const snapshot=f=>({refs:f.git('for-each-ref','--format=%(refname) %(objectname)'),config:fs.readFileSync(path.join(f.root,'.git/config'),'utf8'),fetch:fs.existsSync(path.join(f.root,'.git/FETCH_HEAD'))?fs.readFileSync(path.join(f.root,'.git/FETCH_HEAD'),'utf8'):null});
try{
 await cell('loaded-gate-rerun',[2844,2846],async()=>{
  const f=fixture('loaded-rerun',{'src/value.mjs':'export function value(){return 1+1;}\n'}, {nodeTest:[]});vitest(f);const marker=path.join(f.env.TMPDIR,'first-run');
  write(f.root,'test/a.test.mjs',`import{it,expect}from'vitest';import{existsSync,writeFileSync,appendFileSync}from'node:fs';import{value}from'../src/value.mjs';it('warm retry',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'retry'})+'\\n');if(!existsSync(${JSON.stringify(marker)})){writeFileSync(${JSON.stringify(marker)},'');throw Error('cold first run')}expect(value()).toBe(2);});\n`);f.save();write(f.root,'src/value.mjs','export function value(){return 2;}\n');
  const cpus=os.cpus().length,workers=[];let first,second,loadBefore;
  try{for(let i=0;i<Math.min(cpus*3,24);i++)workers.push(spawn('nice',['-n','19',process.execPath,'-e','const until=Date.now()+180000;while(Date.now()<until){Math.sqrt(Math.random())}'],{stdio:'ignore'}));
   const threshold=await until(()=>os.loadavg()[0]>=cpus+0.5?os.loadavg():null,150000);loadBefore={load:os.loadavg(),cpus};if(!threshold)return{unexercised:'load threshold not reached in150s',loadBefore};
   first=f.cli('code','--base','HEAD','--json');const afterFirst=f.ran();second=f.cli('code','--base','HEAD','--json');return{loadBefore,first,afterFirst,loadAfter:os.loadavg(),second,afterSecond:f.ran()};
  }finally{for(const child of workers)child.kill('SIGKILL');}
 });
 await cell('marked-leftover',[244,240],async()=>{
  const f=fixture('marked',{}, {nodeTest:[]});vitest(f);const marker=path.join(f.env.TMPDIR,'child.json');
  const body=`process.on('SIGTERM',()=>{});require('node:fs').writeFileSync(${JSON.stringify(marker)},JSON.stringify({pid:process.pid,mark:process.env.SQUEAL_DAEMON_CHILD}));setInterval(()=>{},1000);`;
  write(f.root,'test/a.test.mjs',`import{it,expect}from'vitest';import{spawn}from'node:child_process';import{existsSync,readFileSync}from'node:fs';it('spawns marked',async()=>{const c=spawn(process.execPath,['-e',${JSON.stringify(body)}],{env:process.env,detached:true,stdio:'ignore'});c.unref();for(let i=0;i<500&&!existsSync(${JSON.stringify(marker)});i++)await new Promise(r=>setTimeout(r,10));expect(existsSync(${JSON.stringify(marker)})).toBe(true);await new Promise(r=>setTimeout(r,500));});\n`);f.save();
  const control=spawn('/bin/sleep',['120'],{env:{PATH:process.env.PATH},stdio:'ignore'});let child;
  try{const start=f.cli('start'),flight=f.bg('run','--all','--wait','30000');await until(()=>fs.existsSync(marker));child=fs.existsSync(marker)?JSON.parse(fs.readFileSync(marker,'utf8')):null;const before=child?{alive:alive(child.pid),env:fs.readFileSync(`/proc/${child.pid}/environ`,'utf8').split('\0').filter(s=>s.startsWith('SQUEAL_'))}:null;const result=await flight.result;await until(()=>child&&!alive(child.pid),10000);const after=child?alive(child.pid):null;return {start,child,before,run:result,after,controlAlive:alive(control.pid),status:f.cli('status','--full')};}finally{signal(child?.pid,'SIGKILL');control.kill('SIGKILL');f.cli('stop');}
 });
 await cell('unmarked-leftover-warning',[440,444,239],async()=>{
  const f=fixture('unmarked',{}, {nodeTest:[]});vitest(f);const marker=path.join(f.env.TMPDIR,'child.json');write(f.root,'test/a.test.mjs',`import{it}from'vitest';import{spawn}from'node:child_process';import{writeFileSync}from'node:fs';it('held',()=>{const c=spawn('/usr/bin/env',['-i','PATH=/usr/bin:/bin','/bin/sleep','120'],{detached:true,stdio:'ignore'});c.unref();writeFileSync(${JSON.stringify(marker)},JSON.stringify({worker:process.pid,child:c.pid,mark:process.env.SQUEAL_DAEMON_CHILD}));Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0);});\n`);f.save();let child;
  try{const start=f.cli('start'),flight=f.bg('run','--all','--wait','25000');await until(()=>fs.existsSync(marker));child=fs.existsSync(marker)?JSON.parse(fs.readFileSync(marker,'utf8')):null;const before=child?{alive:alive(child.child),stat:fs.readFileSync(`/proc/${child.child}/stat`,'utf8'),env:fs.readFileSync(`/proc/${child.child}/environ`,'utf8').split('\0')}:null;const stop=f.cli('stop');await pause(500);return {start,child,before,stop,run:await flight.result,after:child?alive(child.child):null,notes:sql(path.join(f.root,'.git/squeal/store.sqlite'),"SELECT key,value FROM meta WHERE key LIKE '%note%' ORDER BY key")};}finally{signal(child?.child,'SIGKILL');signal(child?.worker,'SIGKILL');f.cli('stop');}
 });
 await cell('group-unread',[645,3260],async()=>{const f=fixture('group',{'test/a.test.mjs':test('a')});const start=f.cli('start');f.cli('status','--wait','1000');const pid=pidOf(f);if(!pid)return {start,unexercised:'daemon PID unavailable'};try{signal(pid,'SIGSTOP');const flight=f.bg('run','tests','--wait','2500');await pause(3500);signal(pid,'SIGCONT');return {start,pid,run:await flight.result,status:f.cli('status','--full')};}finally{signal(pid,'SIGCONT');f.cli('stop');}});
 await cell('code-pass-daemon-loss',[3184,3183],async()=>{
  const files={'test/a.test.mjs':test('a')};for(let n=0;n<600;n++)files[`src/f${String(n).padStart(4,'0')}.ts`]=Array.from({length:8},(_,j)=>`export function f${j}(x:number){\n`+Array.from({length:21},(_,k)=>`if(x===${n*1000+j*30+k})return ${k};`).join('\n')+'\nreturn 99;}').join('\n');
  const f=fixture('code-loss',files,{complexity:{enabled:true,threshold:20},coverage:{enabled:false},lint:{enabled:false}}),p=path.join(f.root,'.git/squeal/code.sqlite');
  const sample=()=>{if(!fs.existsSync(p))return null;const r=sql(p,stateQuery);try{return JSON.parse(r.stdout);}catch{return null;}};
  const start=f.cli('start');const base=await until(()=>{const a=sample();return a?.some(r=>!r.worktree_id.endsWith(' recount')&&r.n===4800)?a:null;},90000);if(!base)return {start,unexercised:'4800 baseline states not reached',last:sample(),status:f.cli('status','--full')};
  const pid=pidOf(f);config(f,c=>c.complexity.threshold=30);let cut=null;await until(()=>{const s=sample();if(s?.some(r=>r.worktree_id.endsWith(' recount')&&r.n>0)){signal(pid,'SIGSTOP');cut=sample();return true;}return false;},45000);if(!cut)return {start,base,unexercised:'no partial staging window observed',last:sample(),pid};
  signal(pid,'SIGKILL');await pause(400);const afterKill=sample();config(f,c=>c.complexity.threshold=10);const restart=f.cli('start');const final=await until(()=>{const a=sample();return a?.some(r=>!r.worktree_id.endsWith(' recount')&&r.threshold===10&&r.n===4800)&&!a.some(r=>r.worktree_id.endsWith(' recount'))?a:null;},90000);
  return {start,base,pid,cut,afterKill,restart,final,last:sample(),status:f.cli('status','--full')};
 });
 for(const variant of ['complete','partial','environment','remote'])await cell(`ci-${variant}`,variant==='complete'?[1449]:variant==='partial'?[1450]:variant==='environment'?[1451]:[1452],async row=>{
  const {f,a,bundle,setup}=await ciFixture(`ci-${variant}`,{partial:variant==='partial',flavor:variant==='environment',shared:variant==='remote'});row.setup=setup;origin(f);const publish=f.cli('ci','publish',bundle);row.publish=publish;const ref=`refs/squeal/${a}`;
  if(variant!=='remote')f.git('fetch','--no-write-fetch-head','origin',`${ref}:${ref}`);else f.git('update-ref','-d',ref);
  write(f.root,'src/a.mjs','export const a=2;\n');f.save();if(variant==='environment')f.env.S5_FLAVOR='developer';
  const start=f.cli('start');await pause(1000);const current=f.cli('status','--json');const before=snapshot(f),began=Date.now();if(variant==='complete')f.env.S5_CHECKOUT_FAIL='1';
  const query=f.cli('status','--at',a,'test/a.test.mjs','test/plain.test.mjs','--json'),after=snapshot(f);delete f.env.S5_CHECKOUT_FAIL;
  let fetches=[];if(fs.existsSync(f.env.GIT_TRACE2_EVENT))fetches=fs.readFileSync(f.env.GIT_TRACE2_EVENT,'utf8').split('\n').filter(Boolean).map(JSON.parse).filter(e=>e.event==='start'&&Date.parse(e.time)>=began&&e.argv?.includes('fetch')).map(e=>e.argv);
  return {a,setup,publish,start,current,before,query,after,fetches,noPaths:variant==='partial'?f.cli('status','--at',a,'--json'):null};
 });
 await cell('install-failure',[1394],async()=>{const{f,a,setup}=await ciFixture('install-failure');write(f.root,'src/a.mjs','export const a=2;\n');f.save();const start=f.cli('start');await pause(800);f.env.S5_CHECKOUT_FAIL='1';return {setup,start,a,query:f.cli('status','--at',a,'test/a.test.mjs','--json')};});
 await cell('checkout-unlisted',[1558],async()=>{const{f,setup}=await ciFixture('unlisted');config(f,c=>c.nodeTest[0].include=['test/a.test.mjs']);write(f.root,'test/new.test.mjs',"import{test}from'node:test';test('new',()=>{});\n");f.save();const a=f.git('rev-parse','HEAD');config(f,c=>c.nodeTest[0].include=['test/*.test.mjs']);f.save();const start=f.cli('start');await pause(1000);const current=f.cli('status','--json');f.env.S5_MUTATE_CHECKOUT='1';return {setup,start,a,current,query:f.cli('status','--at',a,'test/a.test.mjs','test/new.test.mjs','test/missing.test.mjs','--json')};});
 await cell('import-busy-rekey',[2030,2044],async()=>{const{f,bundle,setup}=await ciFixture('import-busy',{reads:true});const start=f.cli('start');await pause(1000);const before=f.cli('status','--json');const ready=path.join(f.env.TMPDIR,'lock.ready');const holder=spawn('python3',['-c',"import sqlite3,sys,time;d=sqlite3.connect(sys.argv[1]);d.execute('BEGIN IMMEDIATE');open(sys.argv[2],'w').write('ready');time.sleep(2);d.rollback();d.close()",path.join(f.root,'.git/squeal/store.sqlite'),ready],{stdio:['ignore','pipe','pipe']});const closed=new Promise(r=>holder.on('close',(code,signal)=>r({code,signal})));await until(()=>fs.existsSync(ready),5000);const began=Date.now(),flight=f.bg('import',bundle);const during=f.cli('status','--full');const imported=await flight.result,lock=await closed;const samples=[];for(let i=0;i<8;i++){samples.push({ms:Date.now()-began,status:f.cli('status','--json')});await pause(300);}return {setup,start,before,during,imported,lock,samples,after:f.cli('status','--full')};});
}finally{await finish();}
