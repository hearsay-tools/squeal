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
  const ps=fixture('ps',['delay']);running.push(ps);
  fs.appendFileSync(path.join(ps.root,'test/delay.test.mjs'),"test('delay',async()=>{await new Promise(r=>setTimeout(r,5000));});\n");
  ps.git('add','.');ps.git('commit','-qm','delay');
  report.ps={start:ps.cli('start'),hook:ps.hook('session-start')};
  const flight=ps.background('run','--all','--wait','60000');
  const until=Date.now()+25000;while(!ps.ran().length&&Date.now()<until)await pause(50);
  report.ps.during=ps.cli('ps','--repo','--json');report.ps.run=await flight;
  report.ps.after=ps.cli('ps','--repo','--json');report.ps.hookEnd=ps.hook('session-end');
  report.ps.stop=ps.cli('stop');
  const required=fixture('required',['smoke'],{requires:{commands:['sh','s5-absent-command']}});running.push(required);
  report.required={start:required.cli('start'),run:required.cli('run','--all','--wait','60000'),status:required.cli('status','--full')};
  report.required.stop=required.cli('stop');
  const folder=fixture('folder',['reads']);running.push(folder);
  fs.mkdirSync(path.join(folder.root,'data'));fs.writeFileSync(path.join(folder.root,'data/a.txt'),'a');
  fs.writeFileSync(path.join(folder.root,'test/reads.test.mjs'),"import {test} from 'node:test';import {readdirSync} from 'node:fs';test('reads',()=>{readdirSync('data');});\n");
  folder.git('add','.');folder.git('commit','-qm','folder');
  report.folder={start:folder.cli('start'),run:folder.cli('run','--all','--wait','60000'),first:folder.cli('status','--at','HEAD','--run','--wait','60000','--json'),second:folder.cli('status','--at','HEAD','--json')};
  report.folder.stopCommit=folder.cli('stop','--at','HEAD');report.folder.stop=folder.cli('stop');
  const off=fixture('off',['smoke'],{complexity:{enabled:false},coverage:{enabled:true}});running.push(off);
  report.off={start:off.cli('start'),run:off.cli('run','--all','--wait','60000')};
  await pause(1500);report.off.codeStore=fs.existsSync(path.join(off.root,'.git/squeal/code.sqlite'));report.off.status=off.cli('status','--full');report.off.stop=off.cli('stop');
  const containers=fixture('containers',['smoke']);running.push(containers);
  report.containers={start:containers.cli('start'),run:containers.cli('run','--all','--wait','60000'),stopBeforeSeed:containers.cli('stop')};
  const seed="const {DatabaseSync}=require('node:sqlite');const {createHash}=require('node:crypto');const root=process.cwd();const db=new DatabaseSync(root+'/.git/squeal/store.sqlite');const id=createHash('sha256').update(root).digest('hex').slice(0,16);db.prepare('INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)').run('container-summary:'+id,'S5 STALE CONTAINER SUMMARY');db.close();";
  const seeded=spawnSync(process.execPath,['-e',seed],{cwd:containers.root,env:containers.env,encoding:'utf8'});report.containers.seed={code:seeded.status,stderr:seeded.stderr};
  report.containers.restart=containers.cli('start');report.containers.status=containers.cli('status','--full');report.containers.stop=containers.cli('stop');
  const prepared=fixture('prepared',['a']);running.push(prepared);
  configure(prepared,c=>c.nodeTest[0].prepare={command:[process.execPath,'-e',"console.log('PREPARE-PROBE')"]});
  report.prepared={result:prepared.cli('code','--base','HEAD','--test','test/a.test.mjs','--json'),ran:prepared.ran()};
} catch(e) {report.error=String(e);process.exitCode=1;}
finally {
  for(const f of running) f.cli('stop');
  fs.writeFileSync(output,JSON.stringify(safe(report),null,2)+'\n');
  console.log(JSON.stringify(safe(report)));
  fs.rmSync(dir,{recursive:true,force:true});
}
