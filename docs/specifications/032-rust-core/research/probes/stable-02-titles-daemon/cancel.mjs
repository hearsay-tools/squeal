// Throwaway public-CLI probes. Run on an isolated GitHub runner, never a live checkout.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {execFileSync, spawnSync, spawn} from 'node:child_process';
const [side, executable, output] = process.argv.slice(2);
const dir = fs.mkdtempSync(path.join(os.tmpdir(), `s5-${side}-`));
const report = {side};
function safe(value) {
  let text = JSON.stringify(value);
  for (const [from,to] of [[dir,'$FIXTURE'],[os.tmpdir(),'$TMPDIR'],[process.env.GITHUB_WORKSPACE,'$WORKSPACE'],[process.env.HOME,'~']]) {
    if (from) text=text.replaceAll(from,to);
  }
  return JSON.parse(text);
}
function fixture(name, files, extra={}) {
  const root=path.join(dir,name), home=path.join(root,'private-home'), temp=path.join(root,'private-tmp');
  for (const p of [root,home,temp,path.join(root,'test')]) fs.mkdirSync(p,{recursive:true});
  const log=path.join(temp,'ran.jsonl');
  const env={...process.env,HOME:home,TMPDIR:temp,XDG_RUNTIME_DIR:path.join(home,'runtime'),XDG_CONFIG_HOME:path.join(home,'config'),XDG_CACHE_HOME:path.join(home,'cache'),XDG_STATE_HOME:path.join(home,'state'),XDG_DATA_HOME:path.join(home,'data'),ORDER_LOG:log,FIXTURE_ROOT:root,GIT_NO_REPLACE_OBJECTS:'1',GIT_TRACE2_EVENT:path.join(temp,'git.jsonl')};
  fs.mkdirSync(env.XDG_RUNTIME_DIR,{mode:0o700});
  fs.writeFileSync(path.join(root,'.gitignore'),'private-home/\nprivate-tmp/\nnode_modules/\n');
  fs.writeFileSync(path.join(root,'package.json'),JSON.stringify({name:'s5-fixture',private:true,type:'module'}));
  fs.writeFileSync(path.join(root,'squeal.config.json'),JSON.stringify({nodeTest:[{name:'node',include:['test/*.test.mjs']}],runner:{tierSize:1,backlogTierSize:1},baseline:{onStart:'lookup-only'},...extra}));
  for (const name of files) fs.writeFileSync(path.join(root,'test',`${name}.test.mjs`),`import {test} from 'node:test';\nimport {appendFileSync} from 'node:fs';\ntest('${name}',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'${name}',side:process.cwd()===process.env.FIXTURE_ROOT?'work':'commit'})+'\\n');});\n`);
  const git=(...args)=>execFileSync('git',args,{cwd:root,env,encoding:'utf8'}).trim();
  git('init','-q');git('config','user.email','probe@example.invalid');git('config','user.name','Probe');git('add','.');git('commit','-qm','fixture');
  const prefix=side==='stable'?[executable]:[];
  const cli=(...args)=>{
    const r=spawnSync(side==='stable'?process.execPath:executable,[...prefix,...args],{cwd:root,env,encoding:'utf8',timeout:110000,maxBuffer:16<<20});
    return {code:r.status,signal:r.signal,error:r.error?.message,stdout:r.stdout,stderr:r.stderr};
  };
  const ran=()=>fs.existsSync(log)?fs.readFileSync(log,'utf8').trim().split('\n').filter(Boolean).map(JSON.parse):[];
  const background=(...args)=>{const child=spawn(side==='stable'?process.execPath:executable,[...prefix,...args],{cwd:root,env,stdio:['ignore','pipe','pipe']});let stdout='',stderr='';child.stdout.on('data',s=>stdout+=s);child.stderr.on('data',s=>stderr+=s);return new Promise(resolve=>child.on('close',(code,signal)=>resolve({code,signal,stdout,stderr})));};
  const hook=(event)=>{const payload=JSON.stringify({session_id:'s5-ps-probe',cwd:root});const args=side==='stable'?[path.resolve(path.dirname(executable),'..',event+'.mjs')]:['hook','claude-code',event];const r=spawnSync(side==='stable'?process.execPath:executable,args,{cwd:root,env,input:payload,encoding:'utf8',timeout:15000});return {code:r.status,stdout:r.stdout,stderr:r.stderr};};
  return {root,env,git,cli,ran,background,hook};
}
const running=[];
const pause=ms=>new Promise(r=>setTimeout(r,ms));
function configure(f,edit){const p=path.join(f.root,'squeal.config.json');const config=JSON.parse(fs.readFileSync(p,'utf8'));edit(config);fs.writeFileSync(p,JSON.stringify(config));f.git('add','.');f.git('commit','-qm','configure');}
try {
  const f=fixture('cancel',['a']);running.push(f);
  const marker=path.join(f.root,'private-tmp','prepare.json');
  fs.writeFileSync(path.join(f.root,'prepare.cjs'),"const fs=require('node:fs');const {spawn}=require('node:child_process');const child=spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{stdio:'ignore'});fs.writeFileSync(process.env.PREPARE_MARKER,JSON.stringify({parent:process.pid,child:child.pid}));setInterval(()=>{},1000);\n");
  f.env.PREPARE_MARKER=marker;
  configure(f,c=>c.nodeTest[0].prepare={command:[process.execPath,'prepare.cjs']});
  let ended=null, stdout='',stderr='';
  const child=spawn(side==='stable'?process.execPath:executable,[...(side==='stable'?[executable]:[]),'code','--base','HEAD','--test','test/a.test.mjs','--json'],{cwd:f.root,env:f.env,stdio:['ignore','pipe','pipe']});
  child.stdout.on('data',s=>stdout+=s);child.stderr.on('data',s=>stderr+=s);
  child.on('exit',(code,signal)=>ended={code,signal});
  const end=Date.now()+15000;
  while(!fs.existsSync(marker)&&!ended&&Date.now()<end)await pause(50);
  if(!fs.existsSync(marker))throw Error('prepare did not start: '+stderr);
  const pids=JSON.parse(fs.readFileSync(marker,'utf8'));
  const live=pid=>{try {const stat=fs.readFileSync('/proc/'+pid+'/stat','utf8');return !/^\d+ \(.*\) Z /.test(stat);}catch{return false;}};
  report.cancel={pids,before:Object.fromEntries(Object.entries(pids).map(([k,p])=>[k,live(p)]))};
  child.kill('SIGINT');
  const stopped=Date.now()+10000;while(!ended&&Date.now()<stopped)await pause(50);
  await pause(500);
  report.cancel.ended=ended;report.cancel.after=Object.fromEntries(Object.entries(pids).map(([k,p])=>[k,live(p)]));report.cancel.stdout=stdout;report.cancel.stderr=stderr;
  if(!ended)child.kill('SIGKILL');
  for(const pid of Object.values(pids)){try{process.kill(-pid,'SIGKILL');}catch{}try{process.kill(pid,'SIGKILL');}catch{}}
} catch(e) {report.error=String(e);process.exitCode=1;}
finally {
  for(const f of running) f.cli('stop');
  fs.writeFileSync(output,JSON.stringify(safe(report),null,2)+'\n');
  console.log(JSON.stringify(safe(report)));
  fs.rmSync(dir,{recursive:true,force:true});
}
