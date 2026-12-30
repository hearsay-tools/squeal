import {spawn,execFileSync} from 'node:child_process';
import * as fs from 'node:fs';
import path from 'node:path';
import {randomUUID} from 'node:crypto';
import {pathToFileURL} from 'node:url';
const root=process.env.REVIEW_ROOT, out=process.env.REVIEW_OUT, group=process.env.GROUP, version=process.env.VERSION;
fs.mkdirSync(out,{recursive:true});
const base=fs.mkdtempSync(path.join(process.env.TMPDIR,'review1160-'));
const {startSshd}=await import(pathToFileURL(path.join(root,'test/e2e/remote-sshd.ts')));
const {removeScratch,processIds}=await import(pathToFileURL(path.join(root,'test/helpers/scratch.ts')));
const before=processIds();
const sshd=await startSshd(path.join(base,'sshd'),path.join(base,'guest'));
const bundle=process.env.SQUEAL_BUNDLE;
const packages=path.dirname(path.dirname(path.dirname(path.dirname(bundle))));
const oldCli={base:[path.join(packages,'package-base/squeal')],stable:[process.execPath,path.join(packages,'package-stable/dist/cli/squeal.mjs')]};
const cli=version==='stable'?[process.execPath,bundle]:[process.env.SQUEAL_BIN_PATH];
const clean=s=>String(s).replaceAll(base,'<scratch>').replaceAll(root,'<source>');
const rows=[];
function emit(row){rows.push(row);fs.appendFileSync(path.join(out,'rows.jsonl'),JSON.stringify(row)+'\n');console.log(JSON.stringify(row));}
function write(p,s){fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,s);}
async function command(argv,cwd,env,timeout=65000,input=''){return await new Promise(resolve=>{let stdout='',stderr='';const p=spawn(argv[0],argv.slice(1),{cwd,env,stdio:['pipe','pipe','pipe']});p.stdin.end(input);p.stdout.on('data',x=>stdout+=x);p.stderr.on('data',x=>stderr+=x);const timer=setTimeout(()=>p.kill('SIGTERM'),timeout);p.on('close',(code,signal)=>{clearTimeout(timer);resolve({code,signal,stdout,stderr})});p.on('error',e=>{clearTimeout(timer);resolve({code:-1,stdout,stderr:String(e)})});});}
const sql=`import sqlite3,json,sys\nc=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True)\nprint(json.dumps({t:[dict(zip([d[0] for d in q.description],r)) for r in q] for t in ['runs','results','meta'] for q in [c.execute('select * from '+t)]}))\nc.close()`;
function store(repo){try{return JSON.parse(execFileSync('python3',['-c',sql,path.join(repo,'.git/squeal/store.sqlite')],{encoding:'utf8'}))}catch(e){return {error:clean(e),runs:[],results:[],meta:[]}}}
async function fixture(name,opts={}){
 const dir=path.join(base,randomUUID()),repo=path.join(dir,'repo'), home=path.join(dir,'home');fs.mkdirSync(repo,{recursive:true});fs.mkdirSync(home,{recursive:true});
 const env={...process.env,HOME:home,XDG_CONFIG_HOME:path.join(home,'config'),XDG_STATE_HOME:path.join(home,'state'),XDG_CACHE_HOME:path.join(home,'cache'),XDG_RUNTIME_DIR:path.join(dir,'runtime'),TMPDIR:path.join(dir,'tmp'),PATH:`${sshd.bin}:${process.env.PATH}`,SQUEAL_RUNNER_HOST:bundle};
 for(const k of Object.keys(env))if(/^(HSQ_|CLAUDE|CODEX|PI_SESSION|OPENCODE_SESSION|ANTIGRAVITY|SQUEAL_DAEMON_CHILD)/.test(k))delete env[k];
 const sshPids=path.join(dir,'ssh-pids'),sshBlocked=path.join(dir,'ssh-blocked'),sshFailures=path.join(dir,'ssh-failures');
 if(opts.dropSsh){
  const bin=path.join(dir,'bin');fs.mkdirSync(bin);
  write(path.join(bin,'ssh'),`#!/bin/sh\nif [ -f ${JSON.stringify(sshBlocked)} ]; then echo blocked >> ${JSON.stringify(sshFailures)}; echo 'fixture SSH connection temporarily unavailable' >&2; exit 255; fi\nprintf '%s\\n' "$$" >> ${JSON.stringify(sshPids)}\nexec ${JSON.stringify(path.join(sshd.bin,'ssh'))} "$@"\n`);
  fs.chmodSync(path.join(bin,'ssh'),0o755);env.PATH=bin+':'+env.PATH;
 }
 const dropSSH=()=>{let killed=0;for(const raw of new Set(fs.existsSync(sshPids)?fs.readFileSync(sshPids,'utf8').trim().split(/\s+/):[])){const pid=Number(raw);if(!pid)continue;try{const argv=fs.readFileSync('/proc/'+pid+'/cmdline','utf8');if(argv.includes(sshd.key)){process.kill(pid,'SIGTERM');killed++;}}catch{}}return killed;};
 for(const p of [env.XDG_RUNTIME_DIR,env.TMPDIR])fs.mkdirSync(p,{recursive:true,mode:0o700});
 const ignored=opts.ignore===false?'node_modules/\n': 'node_modules/\noutput/\n';
 write(path.join(repo,'.gitignore'),ignored);
 write(path.join(repo,'package.json'),JSON.stringify({name:'review-probe',type:'module'}));
 fs.mkdirSync(path.join(repo,'node_modules'));for(const name of fs.readdirSync(path.join(root,'node_modules')))fs.symlinkSync(path.join(root,'node_modules',name),path.join(repo,'node_modules',name));
 const setup=`#!/bin/sh\nset -eu\nmkdir -p node_modules\nfor n in ${fs.readdirSync(path.join(root,'node_modules')).map(n=>JSON.stringify(n)).join(' ')}; do [ -e \"node_modules/$n\" ] || ln -s ${JSON.stringify(path.join(root,'node_modules'))}/\"$n\" \"node_modules/$n\"; done\n`;
 const otherRoot=path.join(dir,'other-project');if(opts.seedGuest){fs.mkdirSync(otherRoot);write(path.join(otherRoot,'seed.test.cjs'),"const fs=require('node:fs');const path=require('node:path');const test=require('node:test');test('other project artifact',()=>{fs.mkdirSync(path.dirname(process.env.PROBE_DEST),{recursive:true});fs.writeFileSync(process.env.PROBE_DEST,'export const value=1');});");execFileSync('git',['init','-q'],{cwd:otherRoot});}
 write(path.join(repo,'setup.sh'),setup+(opts.seedGuest?`dest=\"$PWD/output/entry.js\"\n(cd ${JSON.stringify(otherRoot)} && PROBE_DEST=\"$dest\" ${JSON.stringify(process.execPath)} --test seed.test.cjs)\n`:''));fs.chmodSync(path.join(repo,'setup.sh'),0o755);
 const policy={baseline:{onStart:'lookup-only'},coverage:{enabled:false},inputs:['source.txt'],remote:{setup:'setup.sh',ignoredInputs:'refuse'},...(opts.policy??{})};
 write(path.join(repo,'squeal.config.json'),JSON.stringify(policy));
 write(path.join(repo,'source.txt'),'one');
 const target=opts.target??'output/entry.js';
 const event=path.join(dir,'event');
 const building=opts.build??`fs.mkdirSync(${JSON.stringify(path.dirname(target))},{recursive:true});fs.writeFileSync(${JSON.stringify(target)},'export const value="guest";');`;
 write(path.join(repo,'builder.cjs'),`const fs=require('node:fs');fs.mkdirSync('output',{recursive:true});${building}${opts.mutation?`fs.writeFileSync(${JSON.stringify(event)},'ready');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,500);`:''}`);
 const reporter=`import {execFileSync} from 'node:child_process'; export default {plugins:[{name:'build',configureVitest({vitest}){vitest.config.reporters.push({onTestRunStart(){execFileSync(process.execPath,['builder.cjs']);}});}}],test:{include:['*.test.mjs'],${opts.parallel?'maxWorkers:2':'fileParallelism:false,maxWorkers:1'},${opts.setup?"setupFiles:['./setup.mjs'],":''}}};`;
 write(path.join(repo,'vitest.config.mjs'),reporter);
 const imp=`await import(/* @vite-ignore */ ${JSON.stringify('./'+target)}.split('/').join('/'));`;
 const test=`import {it} from 'vitest';import fs from 'node:fs';it('reads',async()=>{fs.appendFileSync('output/runs','a\\n');${opts.pre??''}${opts.importCode??imp}${opts.post??''}});`;
 write(path.join(repo,'a.test.mjs'),test);
 if(opts.other)write(path.join(repo,'b.test.mjs'),opts.other);
 if(opts.setup)write(path.join(repo,'setup.mjs'),opts.setup);
 for(const [p,s] of Object.entries(opts.files??{}))write(path.join(repo,p),s);
 for(const [p,to] of Object.entries(opts.links??{})){fs.mkdirSync(path.dirname(path.join(repo,p)),{recursive:true});fs.symlinkSync(to,path.join(repo,p));}
 const git=(...args)=>execFileSync('git',args,{cwd:repo,stdio:'pipe'});
 git('init','-q');git('add','.');for(const p of opts.force??[])git('add','-f',p);git('-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','fixture');
 const cache=path.join(base,'guest','cache-'+path.basename(dir));
 const guestTmp=path.join(base,'guest-tmp');fs.mkdirSync(guestTmp,{recursive:true});
 const remoteNode=path.join(dir,'remote-node');
 write(remoteNode,`#!/bin/sh\nexport TMPDIR=${JSON.stringify(guestTmp)}\n${opts.oldReport?'set -o pipefail 2>/dev/null || true\n':''}exec ${JSON.stringify(process.execPath)} \"$@\"\n`);fs.chmodSync(remoteNode,0o755);
 if(opts.oldReport){write(remoteNode,`#!/bin/bash\nset -o pipefail\nexport TMPDIR=${JSON.stringify(guestTmp)}\n${JSON.stringify(process.execPath)} \"$@\" | sed -u 's/,\"computedOnly\":\\[[^]]*\\]//g'\n`);fs.chmodSync(remoteNode,0o755);}
 const lane={provider:'ssh',providerConfig:{target:'127.0.0.1',args:['-p',String(sshd.port),'-i',sshd.key,'-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','LogLevel=ERROR'],node:remoteNode,cache},runners:['vitest'],lanes:'all',planning:'remote',environmentMode:'remote-key',start:'on-demand',whenLost:'not-run',diskCheck:{enabled:false}};
 if(!opts.local)write(path.join(env.XDG_CONFIG_HOME,'squeal/pools.json'),JSON.stringify({repositories:{[repo]:lane}}));
 const call=async(...args)=>{let watch;if(opts.mutation&&args[0]==='run'){watch=setInterval(()=>{if(!fs.existsSync(event))return;clearInterval(watch);if(opts.mutation==='appear')write(path.join(repo,target),'export const value=99');if(opts.mutation==='vanish')fs.rmSync(path.join(repo,target),{force:true});if(opts.mutation==='ignore')write(path.join(repo,'output/.gitignore'),'!entry.js\n');},10);}
 const r=await command([...(opts.oldDaemon==='base'?oldCli.base:cli),...args],repo,env);if(watch)clearInterval(watch);fs.appendFileSync(path.join(out,'commands.jsonl'),JSON.stringify({case:name,args,...r,stdout:clean(r.stdout),stderr:clean(r.stderr)})+'\n');return r;};
 const snapshot=async(label)=>{const r=await call('status','--json');let status;try{status=JSON.parse(r.stdout)}catch{status={error:r.stdout}}const s=store(repo);for(const r of s.runs){const folder=path.join(repo,'.git/squeal/runs',r.id);if(fs.existsSync(folder)){const files=fs.readdirSync(folder,{recursive:true});for(const file of files){const src=path.join(folder,file);if(fs.statSync(src).isFile()&&fs.statSync(src).size<262144)write(path.join(out,'run-logs',name,r.id,file),clean(fs.readFileSync(src,'utf8')));}}}fs.appendFileSync(path.join(out,'snapshots.jsonl'),JSON.stringify({case:name,label,status:JSON.parse(clean(JSON.stringify(status))),store:JSON.parse(clean(JSON.stringify(s)))})+'\n');return {status,s};};
 const count=()=>store(repo).runs.length;
 const cleanup=async()=>{await call('stop','--until-start');removeScratch(dir,before);};
 const older=async(which,...args)=>{const oldBundle=path.join(packages,'package-'+which,'dist/cli/squeal.mjs');const r=await command([...oldCli[which],...args],repo,{...env,SQUEAL_RUNNER_HOST:oldBundle});fs.appendFileSync(path.join(out,'commands.jsonl'),JSON.stringify({case:name,version:which,args,...r,stdout:clean(r.stdout),stderr:clean(r.stderr)})+'\n');return r;};
 const session=async()=>{const id=randomUUID();for(const [name,event] of [['session-start','SessionStart'],['post-tool-use','PostToolUse']]){const args=version==='stable'?[process.execPath,path.join(path.dirname(path.dirname(bundle)),name+'.mjs')]:[...cli,'hook','claude-code',name];const payload={cwd:repo,session_id:id,hook_event_name:event,source:'startup',tool_name:'Bash',tool_input:{command:'true'},tool_response:{stdout:'',stderr:'',interrupted:false}};const r=await command(args,repo,{...env,CLAUDE_CODE_SESSION_ATTENDED:'1',SQUEAL_WAITER_TIMEOUT_MS:'50'},5000,JSON.stringify(payload));fs.appendFileSync(path.join(out,'commands.jsonl'),JSON.stringify({case:name,args,...r,stdout:clean(r.stdout),stderr:clean(r.stderr)})+'\n');}};
 await call('start');
 return {repo,env,cache,call,snapshot,count,cleanup,older,session,dropSSH,setSshBlocked:b=>b?write(sshBlocked,'blocked'):fs.rmSync(sshBlocked,{force:true}),failedConnections:()=>fs.existsSync(sshFailures)?fs.readFileSync(sshFailures,'utf8').trim().split(/\s+/).length:0};
}
const cases=[
 ['eligible',{}],
 ['older-report',{oldReport:true}],
 ['leftover',{build:'',seedGuest:true}],
 ['escape-link',{build:`fs.mkdirSync('output',{recursive:true});fs.writeFileSync(${JSON.stringify(path.join(base,'escaped.js'))},'export const value=1');fs.symlinkSync(${JSON.stringify(path.join(base,'escaped.js'))},'output/entry.js');`}],
 ['read-first',{pre:"fs.readFileSync('output/entry.js');"}],
 ['read-last',{post:"fs.readFileSync('output/entry.js');"}],
 ['ordinary-import',{other:"import {it} from 'vitest';import './output/entry.js';it('static',()=>{});",parallel:true}],
 ['other-worker',{other:"import {it} from 'vitest';import fs from 'node:fs';it('ordinary',()=>fs.readFileSync('output/entry.js'));",parallel:true}],
 ['setup-read',{setup:"import fs from 'node:fs';fs.readFileSync('output/entry.js');"}],
 ['not-ignored',{ignore:false}],
 ['host-same',{files:{'output/entry.js':'export const value="guest";'}}],
 ['host-appears',{mutation:'appear'}],
 ['host-vanishes',{mutation:'vanish',files:{'output/entry.js':'export const value=1'}}],
 ['nested-ignore-changes',{ignore:false,files:{'output/.gitignore':'*.js\n'},mutation:'ignore'}],
 ['host-different',{files:{'output/entry.js':'export const value="host";'}}],
 ['node-modules',{target:'output/node_modules/probe/index.js'}],
 ['linked-workspace',{target:'output/pkg/index.js',importCode:"await import(/* @vite-ignore */ ['probe','pkg'].join('-'));",files:{'output/pkg/package.json':'{"name":"probe-pkg","type":"module","exports":"./index.js"}'},build:"fs.mkdirSync('output/pkg',{recursive:true});fs.writeFileSync('output/pkg/package.json','{\"name\":\"probe-pkg\",\"type\":\"module\",\"exports\":\"./index.js\"}');fs.writeFileSync('output/pkg/index.js','export const value=1');if(!fs.existsSync('node_modules/probe-pkg'))fs.symlinkSync('../output/pkg','node_modules/probe-pkg');"}],
 ['tracked-under-ignored',{files:{'output/entry.js':'export const value="host";'},force:['output/entry.js']}],
 ['nested-ignore',{ignore:false,files:{'output/.gitignore':'*.js\n'}}],
];
try{
 if(group==='corners'||group==='smoke'||group==='static'){
  for(let repetition=1;repetition<=(group==='smoke'?1:5);repetition++)for(const [name,opts] of (group==='smoke'?cases.slice(0,1):group==='static'?[["ordinary-seeded",{...cases.find(([n])=>n==='ordinary-import')[1],seedGuest:true}]]:cases)){
   let fx;try{fx=await fixture(name,opts);await fx.call('run','tests','--wait','30000');const {status,s}=await fx.snapshot('end');if(!s.runs.length||status.testFilesListed===false)throw Error('INFRASTRUCTURE: '+JSON.stringify(status));if(version!=='base'&&name==='eligible'&&!s.results.length)throw Error('ELIGIBLE_NO_RESULT: '+JSON.stringify(status));const result={case:name,repetition,version,runs:s.runs.length,results:s.results.length,counts:status.header?.testFileCounts??status.testFileCounts??status.header?.counts,omissions:s.runs.filter(r=>r.test_files.includes('ignoredComputed')).length};emit(result)}catch(e){emit({case:name,repetition,version,error:clean(e.stack)});if(String(e).includes('INFRASTRUCTURE')||name==='eligible')throw e;}finally{if(fx)await fx.cleanup();}
  }
 }
 if(group==='local-cli'){
  const opts={local:true,build:'',files:{'output/entry.js':'export const value=0;'}};
  const fx=await fixture('local-warm',opts);
  try{
   await fx.call('run','tests','--wait','30000');
   let seed=1160;
   for(let i=0;i<60;i++){
    seed=(Math.imul(seed,1664525)+1013904223)>>>0;
    const contents='export const value='+seed+';';write(path.join(fx.repo,'output/entry.js'),contents);
    await fx.call('status','--wait','30000','a.test.mjs','--json');
    const warm=await fx.snapshot('edit-'+i);
    const fresh=await fixture('local-fresh-'+i,{...opts,files:{'output/entry.js':contents}});
    try{await fresh.call('run','tests','--wait','30000');const cold=await fresh.snapshot('fresh-'+i);const keys=s=>[...new Set(s.results.map(r=>r.key))].sort();const latest=warm.s.runs.at(-1)?.id;const currentKeys=[...new Set(warm.s.results.filter(r=>r.run_id===latest).map(r=>r.key))].sort();emit({version,case:'local-cli',edit:i,warmRuns:warm.s.runs.length,freshRuns:cold.s.runs.length,warmKeys:currentKeys,freshKeys:keys(cold.s),equal:currentKeys.length>0&&JSON.stringify(currentKeys)===JSON.stringify(keys(cold.s))});}finally{await fresh.cleanup();}
   }
  }finally{await fx.cleanup();}
 }
 if(group==='compat'||group==='transport'||group==='outage'){
  const perFile=s=>s.runs.filter(r=>JSON.parse(r.test_files).some(f=>f.path==='a.test.mjs')).length;
  for(const name of (group!=='compat'?['persistent-refusal']:['old-daemon','persistent-refusal'])){const fx=await fixture(name,{dropSsh:group!=='compat',oldDaemon:name==='old-daemon'?'base':undefined,pre:name==='persistent-refusal'?"fs.readFileSync('output/entry.js');":'',other:"import {it} from 'vitest';it('control',()=>{});"});try{await fx.call('run','tests','--wait','30000');let x=await fx.snapshot('initial');emit({version,case:name,stage:'initial',runs:x.s.runs.length,aRuns:perFile(x.s),results:x.s.results.length});if(name==='persistent-refusal'){await fx.session();await fx.call('status','--wait','1000','--json');x=await fx.snapshot('session');emit({version,case:name,stage:'session',aRuns:perFile(x.s)});await fx.call('stop');await fx.call('start');await fx.call('status','--wait','1000','--json');x=await fx.snapshot('restart');emit({version,case:name,stage:'restart',aRuns:perFile(x.s)});if(group==='outage'){fx.setSshBlocked(true);fs.appendFileSync(path.join(fx.repo,'b.test.mjs'),'\n// outage control edit\n');for(let tries=0;tries<15&&!fx.failedConnections();tries++){await fx.call('status','--wait','1000','b.test.mjs','--json');await new Promise(r=>setTimeout(r,200));}x=await fx.snapshot('outage');emit({version,case:name,stage:'transport-outage',failedConnections:fx.failedConnections(),aRuns:perFile(x.s)});if(!fx.failedConnections())throw Error('NO_FAILED_SSH_CONNECTION');fx.setSshBlocked(false);await new Promise(r=>setTimeout(r,32000));}else if(group==='transport'){const disconnected=fx.dropSSH();emit({version,case:name,stage:'transport-drop',disconnected});if(!disconnected)throw Error('NO_ACTIVE_SSH_TRANSPORT');await new Promise(r=>setTimeout(r,200));}else await fx.call('pools','sleep');fs.appendFileSync(path.join(fx.repo,'b.test.mjs'),'\n// reconnect control edit\n');await fx.call('status','--wait','30000','b.test.mjs','--json');x=await fx.snapshot('reconnect');if(group==='outage'){for(let wait=0;wait<45&&(!(x.status.remote??'').includes(': awake')||!x.status.testFilesListed||!x.status.testFileCounts?.current);wait++){await new Promise(r=>setTimeout(r,1000));await fx.call('status','--wait','1000','b.test.mjs','--json');x=await fx.snapshot('reconnect-settle'+wait);}if(!(x.status.remote??'').includes(': awake')||!x.status.testFileCounts?.current)throw Error('SSH_NOT_RECOVERED: '+JSON.stringify(x.status));}const aBeforeEdit=perFile(x.s);const text=await fx.call('status');emit({version,case:name,stage:'reconnect',aRuns:perFile(x.s),runs:x.s.runs.length,reasonInText:text.stdout.includes('output/entry.js'),reasonInJson:JSON.stringify(x.status).includes('output/entry.js')});write(path.join(fx.repo,'source.txt'),'material-edit');await fx.call('status','--wait','30000','a.test.mjs','--json');x=await fx.snapshot('material-edit');if(group==='outage'){for(let wait=0;wait<30&&(perFile(x.s)<=aBeforeEdit||x.s.runs.at(-1)?.ended_at==null);wait++){await new Promise(r=>setTimeout(r,500));await fx.call('status','--wait','1000','a.test.mjs','--json');x=await fx.snapshot('material-edit-settle'+wait);}if(perFile(x.s)<=aBeforeEdit)throw Error('MATERIAL_EDIT_DID_NOT_RUN');}emit({version,case:name,stage:'material-edit',aRuns:perFile(x.s),runs:x.s.runs.length});}}finally{await fx.cleanup();}}
 }
 if(group==='round'||group==='declared'){
  for(const name of (group==='declared'?['declared-rewrite']:['build-rewrite-reuse','refusal'])){
   const fx=await fixture(name,{policy:name==='declared-rewrite'?{runtimeFiles:[{project:'',tests:['a.test.mjs'],paths:['output/entry.js'],createdByRun:true}]}:undefined,pre:name==='refusal'?"fs.readFileSync('output/entry.js');":name==='declared-rewrite'?"fs.writeFileSync('output/entry.js','export const value='+JSON.stringify(fs.readFileSync('source.txt','utf8')));fs.readFileSync('output/entry.js');":'',build:"fs.mkdirSync('output',{recursive:true});const n=Number(fs.readFileSync('output/builds',{flag:'a+'}).toString())+1;fs.writeFileSync('output/builds',String(n));if(n<=2)fs.writeFileSync('output/entry.js','export const value='+JSON.stringify(fs.readFileSync('source.txt','utf8')));",other:name==='build-rewrite-reuse'?"import {it} from 'vitest';it('second',async()=>{await import(/* @vite-ignore */ ['.','output','entry.js'].join('/'));});":undefined});
   try{
    await fx.call('run','tests','--wait','30000');let x=await fx.snapshot('initial');if(!x.s.runs.length)throw Error('No fixture run: '+JSON.stringify(x.status));emit({version,case:name,stage:'initial',runs:x.s.runs.length,results:x.s.results.length});
    const n=fx.count();await fx.call('stop');await fx.call('start');if(group==='declared')await fx.session();await fx.call('status','--wait','1000','--json');x=await fx.snapshot('restart');emit({version,case:name,stage:'restart',runs:x.s.runs.length,before:n,results:x.s.results.length});
    for(let i=2;i<=3;i++){write(path.join(fx.repo,'source.txt'),'edit'+i);await fx.call('status','--wait','30000','a.test.mjs',...(name==='build-rewrite-reuse'?['b.test.mjs']:[]),'--json');x=await fx.snapshot('edit'+i);if(group==='declared'&&version!=='base'){for(let wait=0;wait<30&&x.status.testFileCounts?.current!==1;wait++){await new Promise(r=>setTimeout(r,250));await fx.call('status','--wait','1000','a.test.mjs','--json');x=await fx.snapshot('edit'+i+'-settle'+wait);}if(x.status.testFileCounts?.current!==1)throw Error('DECLARED_NOT_CURRENT: '+JSON.stringify(x.status));}emit({version,case:name,stage:'edit'+i,runs:x.s.runs.length,results:x.s.results.length});}
    await fx.session();await fx.call('status','--wait','1000','--json');x=await fx.snapshot('new-session');emit({version,case:name,stage:'new-session',runs:x.s.runs.length,results:x.s.results.length});
    await fx.call('status');
    if(version==='candidate'){await fx.call('stop');for(const old of ['base','stable']){const read=await fx.older(old,'status','--json');emit({version,case:name,stage:'read-'+old,code:read.code,json:!!JSON.parse(read.stdout),runs:fx.count()});}}
   }finally{await fx.cleanup();}
  }
 }
}finally{
 sshd.stop();removeScratch(base,before);write(path.join(out,'summary.json'),JSON.stringify({version,group,rows:rows.length,errors:rows.filter(r=>r.error).length},null,2));
}
