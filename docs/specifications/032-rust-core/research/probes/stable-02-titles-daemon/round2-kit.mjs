// Throwaway research fixtures. Actions only. No live stores or installations.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFileSync,spawnSync,spawn} from 'node:child_process';
export const [side, executable, output] = process.argv.slice(2);
export const dir=fs.mkdtempSync(path.join(os.tmpdir(),`s5r2-${side}-`));
export const report={side,cases:{}};
export const fixtures=[];
export const pause=ms=>new Promise(r=>setTimeout(r,ms));
export const alive=pid=>{try{process.kill(pid,0);return !fs.readFileSync(`/proc/${pid}/stat`,'utf8').match(/^.*\) Z /);}catch{return false;}};
export function write(root,name,body){const p=path.join(root,name);fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,body);}
export function run(command,args,options={}){const r=spawnSync(command,args,{encoding:'utf8',timeout:85000,maxBuffer:16<<20,...options});return {code:r.status,signal:r.signal,error:r.error?.message,stdout:r.stdout,stderr:r.stderr};}
export function fixture(name,files={},config={}){
 const root=path.join(dir,name,'work'),home=path.join(dir,name,'private-home'),temp=path.join(dir,name,'private-tmp');
 for(const p of [root,home,temp])fs.mkdirSync(p,{recursive:true});
 const env={...process.env,HOME:home,TMPDIR:temp,TMP:temp,TEMP:temp,XDG_RUNTIME_DIR:path.join(home,'runtime'),XDG_CONFIG_HOME:path.join(home,'config'),XDG_CACHE_HOME:path.join(home,'cache'),XDG_STATE_HOME:path.join(home,'state'),XDG_DATA_HOME:path.join(home,'data'),ORDER_LOG:path.join(temp,'ran.jsonl'),FIXTURE_ROOT:root,GIT_NO_REPLACE_OBJECTS:'1',GIT_TRACE2_EVENT:path.join(temp,'git.jsonl')};
 fs.mkdirSync(env.XDG_RUNTIME_DIR,{mode:0o700});
 write(root,'.gitignore','private-home/\nprivate-tmp/\nnode_modules/\n');
 write(root,'package.json',JSON.stringify({name:'s5-round2-fixture',private:true,type:'module'}));
 write(root,'squeal.config.json',JSON.stringify({nodeTest:[{name:'node',include:['test/*.test.mjs']}],runner:{tierSize:1,backlogTierSize:1},baseline:{onStart:'lookup-only'},...config}));
 for(const [name,body] of Object.entries(files))write(root,name,body);
 const git=(...args)=>execFileSync('git',args,{cwd:root,env,encoding:'utf8'}).trim();
 git('init','-qb','main');git('config','user.email','probe@example.invalid');git('config','user.name','Probe');git('add','.');git('commit','-qm','base');
 const args=a=>side==='stable'?[executable,...a]:a,cmd=side==='stable'?process.execPath:executable;
 const cli=(...a)=>run(cmd,args(a),{cwd:root,env});
 const bg=(...a)=>{const child=spawn(cmd,args(a),{cwd:root,env,stdio:['ignore','pipe','pipe']});let stdout='',stderr='';child.stdout.on('data',s=>stdout+=s);child.stderr.on('data',s=>stderr+=s);const result=new Promise(resolve=>child.on('close',(code,signal)=>resolve({code,signal,stdout,stderr})));return {child,result};};
 const ran=()=>fs.existsSync(env.ORDER_LOG)?fs.readFileSync(env.ORDER_LOG,'utf8').split('\n').filter(Boolean).map(JSON.parse):[];
 const save=()=>{git('add','.');git('commit','-qm','fixture');};
 const f={root,env,git,cli,bg,ran,save};fixtures.push(f);return f;
}
export function test(name,body='') {return `import {test} from 'node:test';import assert from 'node:assert/strict';import * as fs from 'node:fs';test(${JSON.stringify(name)},async()=>{fs.appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:${JSON.stringify(name)},pid:process.pid})+'\\n');${body}});\n`;}
export async function until(fn,ms=20000){const end=Date.now()+ms;while(Date.now()<end){const v=fn();if(v)return v;await pause(40);}return null;}
export async function cell(name,ids,fn){if(process.env.S5_CASES&&!process.env.S5_CASES.split(',').includes(name))return;const row={ids};report.cases[name]=row;try{Object.assign(row,await fn(row));}catch(e){row.error=String(e);row.stack=e.stack;}fs.writeFileSync(output,JSON.stringify(safe(report),null,2)+'\n');}
export function safe(value){let text=JSON.stringify(value);for(const [a,b] of [[dir,'$FIXTURE'],[os.tmpdir(),'$TMPDIR'],[process.env.PROBE_DEPS,'$DEPS'],[process.env.GITHUB_WORKSPACE,'$WORKSPACE'],[process.env.HOME,'~']])if(a)text=text.replaceAll(a,b);return JSON.parse(text);}
export async function finish(){for(const f of fixtures){f.cli('stop');}fs.writeFileSync(output,JSON.stringify(safe(report),null,2)+'\n');console.log(JSON.stringify(safe(report)));fs.rmSync(dir,{recursive:true,force:true});}
export function sql(database,query){return run(process.execPath,['--no-warnings','-e',`const{DatabaseSync}=require('node:sqlite');const d=new DatabaseSync(process.argv[1],{readOnly:true});console.log(JSON.stringify(d.prepare(process.argv[2]).all()));d.close();`,database,query]);}
