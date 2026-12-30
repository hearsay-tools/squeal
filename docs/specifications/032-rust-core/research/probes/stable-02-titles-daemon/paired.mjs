// Throwaway public-CLI probes. Run on an isolated GitHub runner, never a live checkout.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {execFileSync, spawnSync} from 'node:child_process';
const [side, executable, output] = process.argv.slice(2);
const dir = fs.mkdtempSync(path.join(os.tmpdir(), `s5-${side}-`));
const report = {side, version: null, smoke: null, idle: null, order: null, gate: null};
function safe(value) {
  let text = JSON.stringify(value);
  for (const [from,to] of [[dir,'$FIXTURE'],[os.tmpdir(),'$TMPDIR'],[process.env.GITHUB_WORKSPACE,'$WORKSPACE'],[process.env.HOME,'~']]) {
    if (from) text=text.replaceAll(from,to);
  }
  return JSON.parse(text);
}
function fixture(name, files) {
  const root=path.join(dir,name), home=path.join(root,'private-home'), temp=path.join(root,'private-tmp');
  for (const p of [root,home,temp,path.join(root,'test')]) fs.mkdirSync(p,{recursive:true});
  const log=path.join(temp,'ran.jsonl');
  const env={...process.env,HOME:home,TMPDIR:temp,XDG_RUNTIME_DIR:path.join(home,'runtime'),XDG_CONFIG_HOME:path.join(home,'config'),XDG_CACHE_HOME:path.join(home,'cache'),XDG_STATE_HOME:path.join(home,'state'),XDG_DATA_HOME:path.join(home,'data'),ORDER_LOG:log,FIXTURE_ROOT:root,GIT_NO_REPLACE_OBJECTS:'1',GIT_TRACE2_EVENT:path.join(temp,'git.jsonl')};
  fs.mkdirSync(env.XDG_RUNTIME_DIR,{mode:0o700});
  fs.writeFileSync(path.join(root,'.gitignore'),'private-home/\nprivate-tmp/\nnode_modules/\n');
  fs.writeFileSync(path.join(root,'package.json'),JSON.stringify({name:'s5-fixture',private:true,type:'module'}));
  fs.writeFileSync(path.join(root,'squeal.config.json'),JSON.stringify({nodeTest:[{name:'node',include:['test/*.test.mjs'],slots:{max:1}}],runner:{tierSize:1,backlogTierSize:1},baseline:{onStart:'lookup-only'}}));
  for (const name of files) fs.writeFileSync(path.join(root,'test',`${name}.test.mjs`),`import {test} from 'node:test';\nimport {appendFileSync} from 'node:fs';\ntest('${name}',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'${name}',side:process.cwd()===process.env.FIXTURE_ROOT?'work':'commit'})+'\\n');});\n`);
  const git=(...args)=>execFileSync('git',args,{cwd:root,env,encoding:'utf8'}).trim();
  git('init','-q');git('config','user.email','probe@example.invalid');git('config','user.name','Probe');git('add','.');git('commit','-qm','fixture');
  const prefix=side==='stable'?[executable]:[];
  const cli=(...args)=>{
    const r=spawnSync(side==='stable'?process.execPath:executable,[...prefix,...args],{cwd:root,env,encoding:'utf8',timeout:110000,maxBuffer:16<<20});
    return {code:r.status,signal:r.signal,error:r.error?.message,stdout:r.stdout,stderr:r.stderr};
  };
  const ran=()=>fs.existsSync(log)?fs.readFileSync(log,'utf8').trim().split('\n').filter(Boolean).map(JSON.parse):[];
  return {root,env,git,cli,ran};
}
const running=[];
try {
  const idle=fixture('idle',['smoke']);running.push(idle);
  report.version=idle.cli('--version');
  report.smoke={start:idle.cli('start'),run:idle.cli('run','--all','--wait','60000'),ran:idle.ran()};
  if(report.smoke.start.code!==0||report.smoke.run.code!==0||!report.smoke.ran.length) throw Error('smoke did not prove a running Squeal with an executed passing test');
  const began=Date.now();
  await new Promise(resolve=>setTimeout(resolve,100000));
  const events=fs.readFileSync(idle.env.GIT_TRACE2_EVENT,'utf8').split('\n').filter(Boolean).map(JSON.parse);
  report.idle={durationMs:Date.now()-began,gitStarts:events.filter(e=>e.event==='start'&&Date.parse(e.time)>=began).map(e=>({ms:Date.parse(e.time)-began,argv:e.argv}))};
  report.idle.stop=idle.cli('stop');
  const order=fixture('order',['z','a','m']);running.push(order);
  order.git('commit','--allow-empty','-qm','second');
  report.order={requested:['z','a','m'],result:order.cli('status','--at','HEAD~1','test/z.test.mjs','test/a.test.mjs','test/m.test.mjs','--run','--wait','60000','--json'),ran:order.ran()};
  report.order.stopCommit=order.cli('stop','--at','HEAD~1');
  report.order.stop=order.cli('stop');
  const gate=fixture('gate',['a']);running.push(gate);
  report.gate={first:gate.cli('code','--base','HEAD','--test','test/a.test.mjs','--json'),afterFirst:gate.ran()};
  report.gate.second=gate.cli('code','--base','HEAD','--test','test/a.test.mjs','--json');
  report.gate.afterSecond=gate.ran();
} catch(e) {report.error=String(e);process.exitCode=1;}
finally {
  for(const f of running) f.cli('stop');
  fs.writeFileSync(output,JSON.stringify(safe(report),null,2)+'\n');
  console.log(JSON.stringify(safe(report)));
  fs.rmSync(dir,{recursive:true,force:true});
}
