import {spawn,execFileSync} from 'node:child_process';
import * as fs from 'node:fs';
import path from 'node:path';
import {randomUUID} from 'node:crypto';
import {pathToFileURL} from 'node:url';
const root=process.env.REVIEW_ROOT, group=process.env.GROUP, version=process.env.VERSION;
const base=fs.mkdtempSync(path.join(process.env.TMPDIR,'s2-'));
const {startSshd}=await import(pathToFileURL(path.join(root,'test/e2e/remote-sshd.ts')));
const {removeScratch,processIds}=await import(pathToFileURL(path.join(root,'test/helpers/scratch.ts')));
const before=processIds();
const sshd=await startSshd(path.join(base,'sshd'),path.join(base,'guest'));
const bundle=process.env.SQUEAL_BUNDLE;
const cli=version==='stable'?[process.execPath,bundle]:[process.env.SQUEAL_BIN_PATH];
const clean=s=>String(s).replaceAll(base,'<scratch>').replaceAll(root,'<source>');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
function emit(...args){console.log('S2',version,...args.map(a=>clean(JSON.stringify(a))))}
function write(p,s){fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,s);}
async function command(argv,cwd,env,timeout=65000,input=''){return await new Promise(resolve=>{let stdout='',stderr='';const p=spawn(argv[0],argv.slice(1),{cwd,env,stdio:['pipe','pipe','pipe']});p.stdin.end(input);p.stdout.on('data',x=>stdout+=x);p.stderr.on('data',x=>stderr+=x);const timer=setTimeout(()=>p.kill('SIGTERM'),timeout);p.on('close',(code,signal)=>{clearTimeout(timer);resolve({code,signal,stdout,stderr})});p.on('error',e=>{clearTimeout(timer);resolve({code:-1,stdout,stderr:String(e)})});});}
async function fixture(name,opts={}){
 const dir=path.join(base,randomUUID().slice(0,6)),repo=path.join(dir,'repo'), home=path.join(dir,'home');fs.mkdirSync(repo,{recursive:true});fs.mkdirSync(home,{recursive:true});
 const env={...process.env,HOME:home,XDG_CONFIG_HOME:path.join(home,'config'),XDG_STATE_HOME:path.join(home,'state'),XDG_CACHE_HOME:path.join(home,'cache'),XDG_RUNTIME_DIR:path.join(dir,'runtime'),TMPDIR:path.join(dir,'tmp'),PATH:`${sshd.bin}:${process.env.PATH}`,SQUEAL_RUNNER_HOST:bundle};
 for(const k of Object.keys(env))if(/^(HSQ_|CLAUDE|CODEX|PI_SESSION|OPENCODE_SESSION|ANTIGRAVITY|SQUEAL_DAEMON_CHILD)/.test(k))delete env[k];
 for(const p of [env.XDG_RUNTIME_DIR,env.TMPDIR])fs.mkdirSync(p,{recursive:true,mode:0o700});
 const ignored=opts.ignore===false?'node_modules/\n': 'node_modules/\noutput/\n';
 write(path.join(repo,'.gitignore'),ignored);
 write(path.join(repo,'package.json'),JSON.stringify({name:'s2',type:'module'}));
 fs.mkdirSync(path.join(repo,'node_modules'));for(const name of fs.readdirSync(path.join(root,'node_modules')))fs.symlinkSync(path.join(root,'node_modules',name),path.join(repo,'node_modules',name));
 const setup=`#!/bin/sh\nset -eu\nmkdir -p node_modules\nfor n in ${fs.readdirSync(path.join(root,'node_modules')).map(n=>JSON.stringify(n)).join(' ')}; do [ -e \"node_modules/$n\" ] || ln -s ${JSON.stringify(path.join(root,'node_modules'))}/\"$n\" \"node_modules/$n\"; done\n`;
 write(path.join(repo,'setup.sh'),setup);fs.chmodSync(path.join(repo,'setup.sh'),0o755);
 const policy={baseline:{onStart:'lookup-only'},coverage:{enabled:false},runner:{hostIdleMinutes:1},remote:{setup:'setup.sh',alwaysLocal:['a.test.mjs']}};
 write(path.join(repo,'squeal.config.json'),JSON.stringify(policy));
 write(path.join(repo,'vitest.config.mjs'),`export default {test:{include:['*.test.mjs'],fileParallelism:false,maxWorkers:1}};`);
 const mark=path.join(dir,'events');
 const body=(name,after='')=>`import {it} from 'vitest';import fs from 'node:fs';it('where',()=>{fs.appendFileSync(${JSON.stringify(mark)},JSON.stringify(['${name}',process.cwd(),process.pid,process.ppid])+'\\n');${after}});`;
 const events=()=>fs.existsSync(mark)?fs.readFileSync(mark,'utf8').trim().split('\n').map(l=>JSON.parse(l)):[];
 if(name==='route')write(path.join(repo,'a.test.mjs'),body('a'));
 write(path.join(repo,'b.test.mjs'),body('b',name==='cpu'?`if(process.cwd()!==${JSON.stringify(repo)})throw new Error('fatal: not a git repository');`:''));
 const git=(...args)=>execFileSync('git',args,{cwd:repo,stdio:'pipe'});
 git('init','-q');git('add','.');for(const p of opts.force??[])git('add','-f',p);git('-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','fixture');
 const cache=path.join(base,'guest','cache-'+path.basename(dir));
 const guestTmp=path.join(base,'guest-tmp');fs.mkdirSync(guestTmp,{recursive:true});
 const remoteNode=path.join(dir,'remote-node');
 write(remoteNode,`#!/bin/sh\nexport TMPDIR=${JSON.stringify(guestTmp)}\nexec ${JSON.stringify(process.execPath)} \"$@\"\n`);fs.chmodSync(remoteNode,0o755);
 const lane={provider:'ssh',providerConfig:{target:'127.0.0.1',args:['-p',String(sshd.port),'-i',sshd.key,'-o','StrictHostKeyChecking=no','-o','UserKnownHostsFile=/dev/null','-o','LogLevel=ERROR'],node:remoteNode,cache},runners:['vitest'],lanes:'all',planning:'remote',environmentMode:'remote-key',start:'on-demand',whenLost:'not-run',diskCheck:{enabled:false}};
 let settings={repositories:{[repo]:lane}};
 if(name==='cpu'){
 lane.whenLost='local';write(path.join(env.XDG_CONFIG_HOME,'squeal/config.json'),JSON.stringify({capacity:{hostSlots:1}}));
 }
 if(opts.full){delete lane.start;lane.maxLeases=1;settings={pools:{box:lane},repositories:{[repo]:{stack:['box'],whenFull:opts.full,start:'on-demand'}}};}
 write(path.join(env.XDG_CONFIG_HOME,'squeal/pools.json'),JSON.stringify(settings));
 const call=async(...args)=>{const r=await command([...cli,...args],repo,env);return r;};
 const snapshot=async(label)=>{let r=await call('status','--json');const st=JSON.parse(r.stdout); const procs=[];for(const p of processIds()){try{const argv=fs.readFileSync('/proc/'+p+'/cmdline','utf8').split('\0');if(argv.includes('runner-host')&&argv.includes(bundle))procs.push(p)}catch{}}
 emit(label,{listed:st.testFilesListed,counts:st.testFileCounts,remote:st.remote,events:events(),localHosts:procs});return st;};
 const cleanup=async()=>{await call('stop','--until-start');removeScratch(dir,before);};
 const start=await call('start');emit('start',start.code,start.stdout.slice(0,400),start.stderr.slice(0,400));
 return {repo,dir,env,events,body,cache,call,snapshot,cleanup};
}
try{
 const f=await fixture('route');
 try{
 const r=await f.call('run','tests','--wait','30000');emit('ran',r.code,r.stdout.slice(0,1200),r.stderr.slice(0,800));
 const st=await f.snapshot('proof');
 if(!f.events().some(([n,p])=>n==='a'&&p===f.repo)||!f.events().some(([n,p])=>n==='b'&&p.startsWith(f.cache))||!st.testFileCounts?.current)throw Error('route not proven');
 if(group==='compare'){
 for(let i=1;i<=5;i++){await pause(14000);fs.appendFileSync(path.join(f.repo,'b.test.mjs'),'\n// edit '+i+'\n');const wait=await f.call('status','--wait','10000','b.test.mjs');emit('wait',i,wait.code);}
 await f.snapshot('idle');
 }
 }finally{await f.cleanup()}
 if(group==='compare'){
 const cpu=await fixture('cpu');
 try{
 const gate=path.join(cpu.dir,'gate');fs.mkdirSync(gate);execFileSync('git',['init','-q'],{cwd:gate});
 const hold=command([...cli,'hold','--','sh','-c','touch got; sleep 13'],gate,cpu.env);
 await pause(1200);emit('gate',fs.existsSync(path.join(gate,'got')));
 const asked=cpu.call('run','--all','--force','--wait','30000');await pause(6000);
 const text=await cpu.call('status','--full');emit('cpu',text.stdout.slice(0,2000),cpu.events());
 emit('hold',await hold);const r=await asked;emit('fallback',r.code,r.stdout.slice(0,500));await cpu.snapshot('returned');
 }finally{await cpu.cleanup()}
 for(const full of ['wait','not-run']){
 const x=await fixture(full,{full}); const other=path.join(x.dir,'other');
 const b=(...a)=>command([...cli,...a],other,x.env);
 try{
 execFileSync('git',['worktree','add','--detach',other],{cwd:x.repo});
 fs.cpSync(path.join(x.repo,'node_modules'),path.join(other,'node_modules'),{recursive:true,verbatimSymlinks:true});
 const first=await x.call('run','tests','--wait','20000');emit(full,'first',first.code);await x.snapshot('holder');
 emit('startB',(await b('start')).code);await pause(2300);
 fs.appendFileSync(path.join(other,'b.test.mjs'),'\n// changed on B\n');await pause(1500);
 for(const req of [['status','--wait','7000','b.test.mjs'],['run','--all','--wait','7000']]){
 const then=Date.now();const r=await b(...req);emit(full,req[0],r.code,Date.now()-then,r.stdout.slice(0,1050),r.stderr.slice(0,500));}
 async function state(label){const s=JSON.parse((await b('status','--json')).stdout);emit(full,label,s.remote??null,s.testFileCounts??null,s.fullSuite??null,x.events())}
 await state('blocked');emit('stopA',(await x.call('stop','--until-start')).code);
 await pause(12500);await state('after');
 }finally{await b('stop','--until-start');await x.cleanup()}
 }
 }
}finally{sshd.stop();removeScratch(base,before)}
