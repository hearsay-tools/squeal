import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,existsSync,rmSync,renameSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
const engine=process.env.ENGINE,mode=process.env.MODE??'manual',random=mode==='random';
const binary=resolve(`review-bin/${engine}/squeal`),bundle=resolve('stable-tag/plugins/claude-code/dist');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const rootBase=mkdtempSync(join(tmpdir(),'r1123-'));
let assertions=0,violations=0,observations=0;
function emit(row){console.log(JSON.stringify({engine,mode,...row}));observations++;}
function check(ok,what,context){assertions++;if(!ok)violations++;emit({kind:'assert',ok,what,...context});}
const cp=(args,cwd,env,input='')=>{let r=spawnSync(args[0],args.slice(1),{cwd,env,input,encoding:'utf8',timeout:30000,maxBuffer:4e6});return {code:r.status,out:r.stdout,err:r.stderr,error:r.error?.message};};
let seed=11231125;const rand=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
async function scenario(at,hot,error){
 const label=`${at}-${hot?'hot':'cold'}-${error}`,root=join(rootBase,label),home=join(rootBase,label+'-home');mkdirSync(root);mkdirSync(home);mkdirSync(join(home,'.config/squeal'),{recursive:true});
 const env={PATH:process.env.PATH,HOME:home,XDG_CONFIG_HOME:join(home,'.config'),XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',GIT_CONFIG_NOSYSTEM:'1',SQUEAL_WAITER_TIMEOUT_MS:'1000',SQUEAL_RUNNER_HOST:resolve('runtime/'+(engine==='gate-mutant'?'new':engine)+'/plugins/claude-code/dist/cli/squeal.mjs')};
 const cli=args=>cp(engine==='stable'?[process.execPath,join(bundle,'cli/squeal.mjs'),...args]:[binary,...args],root,env);
 const hook=event=>{const events={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','post-tool-batch':'PostToolBatch'};return cp(engine==='stable'?[process.execPath,join(bundle,event+'.mjs')]:[binary,'hook','claude-code',event],root,env,JSON.stringify({session_id:label,cwd:root,hook_event_name:events[event],source:'startup',prompt:'continue',tool_calls:[{tool_name:'Edit'}]}));};
 const put=(name,text)=>{writeFileSync(join(home,'put'),text);renameSync(join(home,'put'),join(root,name));};
 const config=(trigger=at,bad)=>{let g={name:'held',runner:'nodeTest',project:'p',tests:['a.test.mjs','b.test.mjs'],at:trigger};if(bad==='tests')g.tests=['a.test.mjs',7];if(bad==='at')g.at='bad';if(bad==='run'||bad==='when'){delete g.at;g[bad]=trigger;}return {nodeTest:[{name:'p',include:['*.test.mjs']}],baseline:{onStart:'lookup-then-run-missing'},observe:{runtimeInputs:false},coverage:{enabled:false},complexity:{enabled:false},checks:[g,{name:'explicit',runner:'nodeTest',project:'p',at:'edit',tests:['free.test.mjs']}]};};
 const marks=()=>{try{return readFileSync(join(root,'.runs'),'utf8').trim().split('\n').filter(Boolean)}catch{return[]}};
 const status=()=>{let r=cli(['status','--json']);let s;try{s=JSON.parse(r.out)}catch{}return {...r,status:s,runs:marks()};};
 async function waitFor(mark,ms=6000){let end=Date.now()+ms;while(Date.now()<end){if(marks().includes(mark))return true;await pause(100);}return false;}
 const edit=(token,bad=false)=>put('helper.mjs',`export const token=${JSON.stringify(token)}; export const bad=${bad};\n`);
 async function observe(phase,token,{repair=false,failed=false}={}){const progressed=await waitFor('free@'+token);await pause(200);if(progressed)cli(['status','--wait','5000','free.test.mjs']);const h=hook('post-tool-batch'),s=status();emit({kind:'boundary',label,phase,token,progressed,hook:h,...s});check(!s.runs.some(x=>/^[ab]@/.test(x)),'held files stay silent',{label,phase});check(progressed,'explicit edit group progresses',{label,phase});if(hot||repair||error!=='tests')check(await waitFor('outside@'+token),'outside default group progresses',{label,phase});if(repair&&s.status)check(!s.status.configFallback,'repair clears hold without restart',{label,phase});if(failed&&s.status)check(s.status.knownFailures?.length>0||s.status.failures?.length>0,'unrelated failure remains visible',{label,phase,knownFailures:s.status.knownFailures});}
 try{
  cp(['git','init','-q'],root,env);cp(['git','config','user.email','probe@example.invalid'],root,env);cp(['git','config','user.name','Probe'],root,env);
  mkdirSync(join(root,'node_modules'));put('.gitignore','.runs\nnode_modules/\n');put('package.json','{"type":"module"}');put('.node-version',process.versions.node);edit('start');
  // Establish an active agent turn before creating pause-owned files.
  put('squeal.config.json',JSON.stringify(config(at,hot?undefined:error)));
  if(at==='pause'){emit({kind:'active-before-files',label,result:hook('session-start')});emit({kind:'active',label,result:hook('user-prompt-submit')});}
  for(const name of ['a','b','free','outside'])put(name+'.test.mjs',`import {appendFileSync} from 'node:fs';import test from 'node:test';import {token,bad} from './helper.mjs';test('${name}',()=>{appendFileSync('.runs',${JSON.stringify(name+'@')}+token+'\\n');if(bad)throw Error('review failure');});\n`);
  cp(['git','add','.'],root,env);cp(['git','commit','-qm','fixture'],root,env);
  if(at!=='pause'){emit({kind:'start',label,result:hook('session-start')});emit({kind:'active',label,result:hook('user-prompt-submit')});}
  if(hot)await observe('good','start');
  else await observe('cold-invalid','start');
  if(random){
   // Each write is observed before the next, rather than relying on watcher coalescing.
   for(let i=0;i<120;i++){
    const trigger=['manual','commit','pause'][Math.floor(rand()*3)];const key=i%2?['tests','at','run','when'][Math.floor(rand()*4)]:undefined;
    emit({kind:'random-edit',i,trigger,error:key??null});
    hook('user-prompt-submit');put('squeal.config.json',JSON.stringify(config(trigger,key)));edit('r'+i);
    await observe('random-'+i,'r'+i,{repair:!key});
   }
  }else{
   if(hot){put('squeal.config.json',JSON.stringify(config(at,error)));edit('bad');await observe('invalid','bad');}
   edit('failure',true);await observe('failed-edit','failure',{failed:true});
   edit('fixed');await observe('fixed-source','fixed');
  }
  hook('user-prompt-submit');put('squeal.config.json',JSON.stringify(config()));edit('repaired');await observe('policy-repaired','repaired',{repair:true});
  emit({kind:'final',label,...status()});const released=config();released.checks[0].tests=['a.test.mjs'];put('squeal.config.json',JSON.stringify(released));edit('released');check(await waitFor('b@released'),'valid repaired selector releases b without restart',{label});check(!marks().some(x=>x.startsWith('a@')),'a remains held after valid selector repair',{label});emit({kind:'released',label,...status()});
 }catch(e){emit({kind:'probe-error',label,error:e.stack});violations++;}
 finally{emit({kind:'stop',label,result:cli(['stop'])});}
}
if(random)await scenario('manual',true,'tests');else for(const hot of [true,false])for(const error of ['tests','at','run','when'])await scenario(mode,hot,error);
emit({kind:'summary',assertions,violations,observations});
rmSync(rootBase,{recursive:true});
if(engine==='new'&&violations)process.exitCode=1;
