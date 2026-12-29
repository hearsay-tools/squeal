import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,existsSync,appendFileSync,openSync,closeSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {spawnSync,spawn} from 'node:child_process';
import {createHash,randomUUID} from 'node:crypto';
import {DatabaseSync} from 'node:sqlite';
const [bin,stable,out,side,mode]=process.argv.slice(2), plugin=resolve('plugins/claude-code'), probeRoot=process.cwd();
const temp=mkdtempSync(join(tmpdir(),'review1118-')), root=join(temp,'a');mkdirSync(root);
const env={...process.env,HOME:join(temp,'home'),XDG_RUNTIME_DIR:join(temp,'run'),XDG_CACHE_HOME:join(temp,'cache'),XDG_DATA_HOME:join(temp,'data'),XDG_CONFIG_HOME:join(temp,'config'),SQUEAL_RUNNER_HOST:join(plugin,'dist/cli/squeal.mjs'),SQUEAL_DISABLE_UPDATE:'1'};
for(const key of ['HOME','XDG_RUNTIME_DIR','XDG_CACHE_HOME','XDG_DATA_HOME','XDG_CONFIG_HOME'])mkdirSync(env[key],{recursive:true,mode:0o700});
const roots=[root,join(temp,'b'),join(temp,'c')];let active=roots.slice(), leg='rust';
const id=r=>createHash('sha256').update(r).digest('hex').slice(0,16);
function cmd(exe,args,cwd=root,input){const r=spawnSync(exe,args,{cwd,env,input,encoding:'utf8',timeout:45000,maxBuffer:8*1024*1024});if(r.error)throw r.error;return r;}
function git(args,cwd=root){const r=cmd('git',args,cwd);if(r.status)throw Error(r.stderr);return r.stdout;}
const text=(bad,n)=>`import test from 'node:test';import assert from 'node:assert/strict';test('independent-case',()=>{assert.equal(${bad?0:1},1)});// ${n}\n`;
writeFileSync(join(root,'uncovered.mjs'),'export const uncovered=1;\n');writeFileSync(join(root,'x.test.mjs'),text(false,0));writeFileSync(join(root,'package.json'),'{}');
writeFileSync(join(root,'.gitignore'),'node_modules/\n');
writeFileSync(join(root,'squeal.config.json'),JSON.stringify({nodeTest:[{name:'app',node:process.execPath,include:['**/*.test.mjs']}],baseline:{onStart:'lookup-then-run-missing'},delivery:{uncoveredEdits:true},coverage:{enabled:false},complexity:{enabled:false},lint:{enabled:false}}));
git(['init','-q']);git(['config','user.email','probe@example.invalid']);git(['config','user.name','Probe']);git(['add','x.test.mjs','uncovered.mjs','package.json','.gitignore','squeal.config.json']);git(['commit','-qm','fixture']);
for(const r of roots.slice(1))git(['worktree','add','-q','--detach',r]);for(const r of roots)mkdirSync(join(r,'node_modules'));
const dbpath=join(root,'.git/squeal/store.sqlite');
function sql(q,args=[]){if(!existsSync(dbpath))return [];const db=new DatabaseSync(dbpath,{readOnly:true});try{return db.prepare(q).all(...args)}catch(e){if(/no such table|locked/.test(e.message))return [];throw e}finally{db.close()}}
function hook(r,name,event,extra={}){const data={cwd:r,session_id:'review-'+id(r),hook_event_name:event,...extra};const p=leg==='rust'?plugin:stable;const [exe,...args]=leg==='rust'?[bin,'hook','claude-code',name]:[join(p,'hooks/run'),process.execPath,'--disable-warning=ExperimentalWarning',join(p,'dist',name+'.mjs')];const henv={CLAUDE_PLUGIN_ROOT:p,CLAUDE_PROJECT_DIR:r};const old={};for(const [k,v]of Object.entries(henv)){old[k]=env[k];env[k]=v;}const result=cmd(exe,args,r,JSON.stringify(data));for(const [k,v]of Object.entries(old))v===undefined?delete env[k]:env[k]=v;
appendFileSync(join(out,`hooks-${side}.jsonl`),JSON.stringify({leg,root:roots.indexOf(r),event,status:result.status,stdout:result.stdout,stderr:result.stderr})+'\n');if(result.status)throw Error(`hook ${event} ${result.status}: ${result.stderr}`);return result.stdout;}
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
function current(r){return sql(`SELECT k.key,k.revision,k.pending,s.outcome,s.validity,r.run_id,r.recorded_at FROM test_file_keys k JOIN checks c ON c.project=k.project AND c.test_path=k.path AND c.kind='test' AND c.full_name='independent-case' JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id JOIN results r ON r.check_id=c.id AND r.key=k.key AND r.outcome=s.outcome WHERE k.worktree_id=? AND k.path='x.test.mjs' AND s.validity='current' AND k.pending IS NULL`,[id(r)]);}
async function until(f,label,ms=90000){const end=Date.now()+ms;while(Date.now()<end){const v=await f();if(v)return v;await sleep(100)}throw Error('TIMEOUT '+label+' '+JSON.stringify(sql('SELECT * FROM test_file_keys')));}
function batch(r,edit){return hook(r,'post-tool-batch','PostToolBatch',{tool_calls:[{tool_name:edit?'Edit':'Read',tool_use_id:randomUUID(),tool_input:edit??{file_path:join(r,'x.test.mjs')}}]});}
async function start(){for(const r of active)hook(r,'session-start','SessionStart',{source:'startup'});for(const r of active)await until(()=>current(r).some(x=>x.outcome==='pass'),'initial current');await sleep(1000);for(const r of active)batch(r);}
async function stop(){for(const r of active){const q=leg==='rust'?cmd(bin,['stop'],r):cmd(process.execPath,['--disable-warning=ExperimentalWarning',join(stable,'dist/cli/squeal.mjs'),'stop'],r);if(q.status)throw Error('stop '+q.stderr);}await sleep(1000);}
function rows(label){const tables={};for(const t of ['test_files','test_file_keys','test_file_list_walks','transitions','worktrees'])tables[t]=sql('SELECT * FROM '+t);const image={label,leg,...tables};appendFileSync(join(out,`rows-${side}.jsonl`),JSON.stringify(image)+'\n');return image;}
function raw(label){const image=rows(label);console.log('RAW',JSON.stringify(image));return image;}
async function phase(bad,n,remove=false){const want=bad?'fail':'pass', marker=bad?'PASS -> FAIL':'FAIL -> PASS';const before=new Map(active.map(r=>[r,current(r)[0]?.key]));const heard=new Map(active.map(r=>[r,0]));
rows('before-phase-'+n);for(const r of active){const edit={file_path:join(r,'x.test.mjs'),old_string:readFileSync(join(r,'x.test.mjs'),'utf8'),new_string:text(bad,n)};hook(r,'pre-tool-use','PreToolUse',{tool_name:'Edit',tool_input:edit});writeFileSync(edit.file_path,edit.new_string);const h=batch(r,edit);if(h.includes(marker))heard.set(r,heard.get(r)+1);}
if(remove){const gone=active.pop();const s=cmd(bin,['stop'],gone);if(s.status)throw Error(s.stderr);git(['worktree','remove','--force',gone]);console.log('REMOVED while edits open',roots.indexOf(gone));}
for(const r of active){await until(()=>{const h=batch(r);if(h.includes(marker))heard.set(r,heard.get(r)+1);const q=current(r)[0];return q&&q.key!==before.get(r)&&q.outcome===want},'edit '+n+' '+roots.indexOf(r));const plain=cmd(process.execPath,['--test','x.test.mjs'],r);if((plain.status===0)!==!bad)throw Error('plain mismatch');}
for(let poll=0;poll<20;poll++){for(const r of active){const h=batch(r);if(h.includes(marker))heard.set(r,heard.get(r)+1);}if(active.every(r=>heard.get(r)>=1)&&poll>=2)break;await sleep(200);}
for(const r of active)if(heard.get(r)!==1)throw Error(`delivery ${want} round=${n} root=${roots.indexOf(r)} count=${heard.get(r)}`);
for(let poll=0;poll<2;poll++)for(const r of active){const h=batch(r);if(h.includes('PASS -> FAIL')||h.includes('FAIL -> PASS'))throw Error('duplicate delivery');}
console.log(JSON.stringify({leg,n,want,roots:active.length,heard:[...heard.values()],current:active.map(current)}));rows(`${leg}-${n}-${want}`);}
async function hint() {
  await start();
  const producer=sql("SELECT updated_by FROM test_files WHERE path='x.test.mjs'")[0].updated_by;
  const owner=active.find(r=>id(r)===producer), target=active.find(r=>r!==owner);
  if(!owner||!target)throw Error('missing producer');
  const before=current(target)[0].revision;
  const edit={file_path:join(target,'uncovered.mjs'),old_string:'export const uncovered=1;\n',new_string:'export const uncovered=2;\n'};
  writeFileSync(edit.file_path,edit.new_string);
  await until(()=>current(target).some(r=>r.revision>before),'uncovered edit publication');
  // The target has published. On base it is now the list writer; head can retain owner.
  raw('before-owner-loss');
  writeFileSync(join(owner,'squeal.config.json'),'{bad config');
  await until(()=>sql("SELECT count(*) n FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL",[id(owner)])[0]?.n===0,'owner withdrawal');
  let warnings=0;
  for(let n=0;n<6;n++) {
    const h=batch(target,edit), count=h.split('No result for uncovered.mjs').length-1;
    warnings+=count;console.log('UNCOVERED',n,'warned',count>0,h);
    raw('owner-lost-hook-'+n);await sleep(1000);
  }
  console.log('UNCOVERED TOTAL',side,warnings);
  if(warnings!==1)throw Error(`uncovered warning count=${warnings}, expected exactly one on ${side}`);
  await stop();
}
async function mixedRandom() {
  // Stable creates the actual store first. The Rust probe owns it only while
  // no stable daemon is serving; it closes its connections at the handshake.
  leg='stable';delete env.SQUEAL_RUNNER_HOST;
  await start();raw('mixed-stable-baseline');await stop();
  const ready=join(out,`${side}.ready`), done=join(out,`${side}.done`), trace=join(out,`${side}.tsv`);
  if(existsSync(ready)||existsSync(done))throw Error('mixed-random handshake files already exist');
  const log=join(out,`mixed-random-${side}.log`), fd=openSync(log,'w');
  let cargo;
  try {
    cargo=spawn('timeout',['1200','cargo','test','--manifest-path','rust/Cargo.toml','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','review_random_1000','--','--nocapture','--test-threads=1'],{
      cwd:probeRoot,
      env:{...process.env,REVIEW_SHARED_DB:dbpath,REVIEW_READY:ready,REVIEW_DONE:done,REVIEW_TRACE:trace},
      stdio:['ignore',fd,fd],
    });
  } finally {closeSync(fd);}
  let cargoOutcome=null;
  const exited=new Promise(resolveExit=>{
    const finish=outcome=>{if(cargoOutcome===null){cargoOutcome=outcome;resolveExit(outcome);}};
    cargo.once('error',error=>finish({error:error.message}));
    cargo.once('exit',(code,signal)=>finish({code,signal}));
  });
  try {
    await until(()=>{
      if(cargoOutcome!==null)throw Error('Rust random probe ended before its handshake: '+JSON.stringify(cargoOutcome));
      return existsSync(ready);
    },'Rust seed 500 step 30 handshake',1200000);
    console.log('MIXED READY',side,readFileSync(ready,'utf8'));
    raw('mixed-before-stable-takeover');
    await start();
    const target=active[0], before=current(target)[0]?.key;
    if(!before)throw Error('stable takeover has no current named result');
    const edit={file_path:join(target,'x.test.mjs'),old_string:readFileSync(join(target,'x.test.mjs'),'utf8'),new_string:text(false,2000001)};
    hook(target,'pre-tool-use','PreToolUse',{tool_name:'Edit',tool_input:edit});
    const editedAt=Date.now();writeFileSync(edit.file_path,edit.new_string);batch(target,edit);
    const saved=await until(()=>{
      batch(target);const q=current(target)[0];
      return q&&q.key!==before&&q.outcome==='pass'&&q.recorded_at>=editedAt?q:null;
    },'stable publication inside random series');
    const versions=sql('SELECT id,daemon_version FROM worktrees ORDER BY id');
    console.log('STABLE PUBLICATION',JSON.stringify({side,before,editedAt,saved,versions}));
    if(!versions.some(v=>v.id===id(target)&&v.daemon_version==='0.1.812'))throw Error('target is not served by stable 0.1.812');
    raw('mixed-stable-publication');
    await stop();
    writeFileSync(done,JSON.stringify({side,key:saved.key,recordedAt:saved.recorded_at,stableVersion:'0.1.812'})+'\n');
    const result=await exited;
    console.log('MIXED RUST EXIT',side,JSON.stringify(result));
    if(result.code!==0||result.signal)throw Error('Rust random probe failed: '+JSON.stringify(result));
    raw('mixed-random-finished');
    console.log('MIXED RANDOM COMPLETE',side,'1000 series with a real stable publication at seed 500 step 30');
  } catch(error) {
    if(cargoOutcome===null)cargo.kill('SIGTERM');
    throw error;
  }
}
try{if(mode==='hint'){await hint();}else if(mode==='mixed-random'){await mixedRandom();}else{await start();for(let n=1;n<=50;n++){await phase(true,n*2,n===25);await phase(false,n*2+1);}await stop();leg='stable';delete env.SQUEAL_RUNNER_HOST;await start();await phase(true,1001);await phase(false,1002);await stop();leg='rust';env.SQUEAL_RUNNER_HOST=join(plugin,'dist/cli/squeal.mjs');await start();await phase(true,1003);await phase(false,1004);rows('final');console.log('INTEGRITY',sql('PRAGMA integrity_check'));console.log('E2E COMPLETE',side,'50 rounds each; stable takeover; head return');await stop();}}catch(e){console.error(e.stack);console.error('CONFIG',readFileSync(join(root,'squeal.config.json'),'utf8'));rows('ERROR');try{await stop()}catch{}process.exitCode=1;}
