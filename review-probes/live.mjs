import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,existsSync,rmSync,chmodSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
const binary=resolve('rust/target/debug/squeal'),bundle=resolve('stable-tag/plugins/claude-code/dist'), caseName=process.env.CASE ?? 'selector';
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const base=mkdtempSync(join(tmpdir(),'review1123-live-'));
const cases={empty:'',json:'{\n',folder:null,unreadable:'{}',large:'{'+ ' '.repeat(1048576),deep:'{"x":'+ '['.repeat(1100)+'0'+']'.repeat(1100)+'}',duplicate:'{"runner":{"tierSize":1},"runner":{"tierSize":2}}',bom:'\ufeff{}',comments:'{/*comment*/}',selector:'selector',rapid:'rapid',simultaneous:'simultaneous',restart:'restart',worktrees:'worktrees',prepare:'prepare'};
const cfg={nodeTest:[{name:'p',include:['*.test.mjs']}],baseline:{onStart:'lookup-then-run-missing'},observe:{runtimeInputs:false},coverage:{enabled:false},complexity:{enabled:false},checks:[{name:'held',runner:'nodeTest',project:'p',tests:['a.test.mjs','b.test.mjs'],at:'manual'}]};
const cp=(args,cwd,env,input='')=>{let r=spawnSync(args[0],args.slice(1),{cwd,env,input,encoding:'utf8',timeout:45000,maxBuffer:4e6});return {code:r.status,out:r.stdout,err:r.stderr,error:r.error?.message};};
for(const kind of ['stable','rust']) {
 const root=join(base,kind),home=join(base,kind+'-home');mkdirSync(root);mkdirSync(home);mkdirSync(join(home,'.config/squeal'),{recursive:true});
 let env={PATH:process.env.PATH,HOME:home,XDG_CONFIG_HOME:join(home,'.config'),TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',GIT_CONFIG_NOSYSTEM:'1',SQUEAL_WAITER_TIMEOUT_MS:'1000'};
 const cli=args=>cp(kind==='rust'?[binary,...args]:[process.execPath,join(bundle,'cli/squeal.mjs'),...args],root,env);
 const hook=(event='post-tool-batch',session='review')=>cp(kind==='rust'?[binary,'hook','claude-code',event]:[process.execPath,join(bundle,event+'.mjs')],root,env,JSON.stringify({session_id:session,cwd:root,hook_event_name:event==='session-start'?'SessionStart':'PostToolBatch',source:'startup',tool_calls:[{tool_name:'Edit'}]}));
 const config=join(root,'squeal.config.json'),personal=join(home,'.config/squeal/config.json');
 const put=(p,v)=>{if(existsSync(p)){chmodSync(p,0o700);rmSync(p,{recursive:true});} if(v===null)mkdirSync(p);else {writeFileSync(p,v);}};
 const log=(phase,v)=>console.log(JSON.stringify({kind:'live',case:caseName,engine:kind,phase,...v}));
 const mark=()=>{try{return readFileSync(join(root,'.review-runs'),'utf8').trim().split('\n').filter(Boolean)}catch{return[]}};
 const snap=()=>{let r=cli(['status','--json']);let s;try{s=JSON.parse(r.out)}catch{}return{...r,status:s,runs:mark()}};
 const sampleHooks=async phase=>{for(let i=0;i<4;i++){log(phase,{i,...hook(i===0?'session-start':'post-tool-batch')});await pause(150)}log(phase+'-status',snap())};
 try {
  cp(['git','init','-q'],root,env);cp(['git','config','user.email','probe@example.invalid'],root,env);cp(['git','config','user.name','Probe'],root,env);
  writeFileSync(join(root,'.gitignore'),'.review-runs\n');writeFileSync(join(root,'package.json'),'{"type":"module"}');writeFileSync(join(root,'.node-version'),process.versions.node);writeFileSync(join(root,'helper.mjs'),"export default 'good';\n");
  for(const name of ['a','b','free'])writeFileSync(join(root,name+'.test.mjs'),`import {appendFileSync} from 'node:fs';import test from 'node:test';import value from './helper.mjs';test('${name}',()=>{appendFileSync('.review-runs','${name}\\n');if(value==='bad')throw Error('review failure');});\n`);
  put(config,JSON.stringify(cfg));cp(['git','add','.'],root,env);cp(['git','commit','-qm','fixture'],root,env);
  const personalCase=caseName.startsWith('personal-'),name=caseName.replace('personal-','');
  const cold=!(name==='selector'||name==='rapid'||name==='simultaneous'||name==='restart'||name==='worktrees'||name==='prepare');
  if(cold) {put(personalCase?personal:config,cases[name]);if(name==='unreadable')chmodSync(personalCase?personal:config,0o000);log('cold-start',hook('session-start'));await pause(2000);await sampleHooks('cold');put(personalCase?personal:config,personalCase?'{}':JSON.stringify(cfg));await sampleHooks('repair');}
  else {
   log('good-start',hook('session-start'));await pause(2000);log('good-status',snap());
   if(name==='selector')put(config,JSON.stringify({...cfg,checks:[{...cfg.checks[0],tests:['a.test.mjs',7]}]}));
   if(name==='rapid'){for(const text of ['{',JSON.stringify({...cfg,runner:{tierSize:0}}),'{\n']){put(config,text);await pause(50)}}
   if(name==='simultaneous'){put(config,'{\n');writeFileSync(join(root,'helper.mjs'),"export default 'bad';\n")}
   if(name==='restart'){log('stopped',cli(['stop']));put(config,'{\n');}
   if(name==='worktrees'){const peer=join(base,kind+'-peer');cp(['git','worktree','add','-qb','peer',peer],root,env);put(config,'{\n');const r=cp(kind==='rust'?[binary,'hook','claude-code','session-start']:[process.execPath,join(bundle,'session-start.mjs')],peer,env,JSON.stringify({session_id:'peer',cwd:peer,hook_event_name:'SessionStart',source:'startup'}));log('peer-start',r);}
   if(name==='prepare')put(config,JSON.stringify({...cfg,nodeTest:[{...cfg.nodeTest[0],prepare:{command:['node','prepare.mjs']}}]}));
   await pause(2000);await sampleHooks('mistake');
   writeFileSync(join(root,'helper.mjs'),"export default 'bad'; // edit\n");log('edit-hook',hook());await pause(2500);await sampleHooks('failed-edit');
   put(config,JSON.stringify(cfg));writeFileSync(join(root,'helper.mjs'),"export default 'good'; // repair\n");await pause(2000);await sampleHooks('repair');
  }
  log('final',snap());
 } catch(e){log('probe-error',{error:e.stack})}
 finally{log('stop',cli(['stop']));}
}
rmSync(base,{recursive:true});
