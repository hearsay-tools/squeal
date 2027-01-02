// What does the first answer say after a change that a daemon has not looked at, and when does the truth come?
// node early.mjs <arm> <scene> <ask> <rep>     arms are $TMPDIR/<arm>/squeal; for stable $TMPDIR/stable/dist. Vitest is in $TMPDIR/v5.
// scenes: plugin plugin-fast          a plugin of the project leads an import by a file that nothing compares; changed while stopped
//         source added ignored test   no plugin; changed while stopped: a source, a file that an import now takes (git sees it, or ignores it), the test
//         live live-restart           as plugin, changed while the daemon runs; asked at once, or after stop and start
//         plugin-hook source-hook     as plugin and source, but the daemon was ended by a signal, and a session starts the next one
// asks:   test all source hook        each is the first question to the new daemon, in a run of its own
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,readdirSync as ls,cpSync as copy,rmSync as rm} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
const [arm,scene,ask,rep='1']=process.argv.slice(2),B=process.env.TMPDIR,dir=`${B}/e/${arm}-${scene}-${ask}-${rep}`,home=dir+'/h',cwd=dir+'/main';
mkdir(home,{recursive:true,mode:0o700});mkdir(cwd);
const env={HOME:home,PATH:process.env.PATH,XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1',CLAUDE_PROJECT_DIR:cwd,CLAUDE_PLUGIN_ROOT:B+'/stable'};
const run=(bin,a,input)=>{const r=spawnSync(bin,a,{cwd,env,encoding:'utf8',timeout:90000,input});if(r.error)throw r.error;return{code:r.status,text:(r.stdout+r.stderr).trim()}};
const stable=arm==='stable',cli=(...a)=>stable?run('node',['--disable-warning=ExperimentalWarning',B+'/stable/dist/cli/squeal.mjs',...a]):run(`${B}/${arm}/squeal`,a);
const hook=(name,event,more={})=>{const p=JSON.stringify({session_id:'s1',transcript_path:home+'/t.jsonl',cwd,hook_event_name:event,permission_mode:'default',...more});
 return stable?run('node',['--disable-warning=ExperimentalWarning',`${B}/stable/dist/${name}.mjs`],p):run(`${B}/${arm}/squeal`,['hook','claude-code',name],p)};
const put=(p,s)=>write(cwd+'/'+p,s),plug=/^(plugin|live)/.test(scene),slow=scene==='plugin-fast'?0:2000;
const T='t0.test.mjs',body="import {test} from 'vitest';import v from './FROM';test('t',()=>{if(!v)throw Error('red')});";
put('package.json','{"name":"p","private":true,"type":"module","devDependencies":{"vitest":"*"}}');put('.gitignore','node_modules\nbuilt.mjs\n');
put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},lint:{enabled:false}}));
put('vitest.config.mjs',plug?`import {readFileSync} from 'node:fs';const at=import.meta.dirname;
export default {plugins:[{name:'late',configResolved(c){const alias=c.plugins.find(p=>p.name==='alias'),old=alias.resolveId,next=old?.handler??old;
alias.resolveId=async function(id,...rest){if(id==='./pick.mjs'){const to=readFileSync(at+'/node_modules/.pick','utf8');if(to==='two')await new Promise(d=>setTimeout(d,${slow}));return at+'/'+to+'.mjs'}return next?.call(this,id,...rest)}}}],
test:{include:['*.test.mjs'],maxWorkers:2}};`:`export default {test:{include:['*.test.mjs'],maxWorkers:2}};`);
put('one.mjs','export default 1;');put('two.mjs','export default 0;');put('mine.js','export default 1;');put('built.js','export default 1;');
put(T,body.replace('FROM',plug?'pick.mjs':scene==='added'?'mine':scene==='ignored'?'built':'mine.js'));
for(let n=1;n<4;n++)put(`t${n}.test.mjs`,body.replace('FROM','one.mjs'));
const change={added:()=>put('mine.mjs','export default 0;'),ignored:()=>put('built.mjs','export default 0;'),source:()=>put('mine.js','export default 0;'),
 test:()=>put(T,body.replace('FROM','two.mjs'))}[scene.replace('-hook','')]??(()=>put('node_modules/.pick','two'));
const source={added:'mine.mjs',ignored:'built.mjs',test:T}[scene]??(plug?'one.mjs':'mine.js');
const red=(s)=>/FAIL +t0\.test|[1-9]\d* known failure|[Kk]nown failures:? [1-9]/.test(s);
const unsure=(s)=>/not current|stale|unknown|no verdict|not known yet|has no results|still starting|unproven|not proven|not confirmed|being confirmed|until /i.test(s.replace('dirty not known',''));
// A pass that is claimed: exit 0, no failure, and no word that something is not current.
const says=(r)=>red(r.text)?'fail':unsure(r.text)?'not sure':r.text?'PASS':'nothing';
// As after a restart of the machine: `squeal stop` would keep a session from starting one.
const mine=()=>ls('/proc').filter(x=>/^\d+$/.test(x)).filter(x=>{try{return /squeal/.test(read(`/proc/${x}/cmdline`,'utf8'))&&read(`/proc/${x}/environ`,'utf8').includes('HOME='+home+'\0')}catch{return false}});
const die=async()=>{const all=mine();for(const p of all)try{process.kill(+p,'SIGTERM')}catch{}for(let i=0;i<30&&mine().length;i++)await wait(100);for(const p of mine())try{process.kill(+p,'SIGKILL')}catch{}await wait(200);if(!all.length)throw Error('no daemon to end')};
const o={arm,scene,ask,rep};
try{
 for(const a of [['init','-qb','main'],['add','-A'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','i']])run('git',a);
 copy(`${B}/v5/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});put('node_modules/.pick','one');
 if(stable){cli('start');await wait(800)}
 const first=cli('run','--all','--wait','60000');if(first.code)throw Error('not green at first: '+first.text.slice(0,300));await wait(1500);
 const live=scene.startsWith('live'),starts=scene!=='live';
 if(live){change();await wait(1000)}if(scene.endsWith('-hook'))await die();else if(starts)cli('stop');if(!live)change();
 const t0=Date.now(),ms=()=>Date.now()-t0;let r,all=[];
 const begin=()=>hook('session-start','SessionStart',{source:'startup'});
 if(starts){if(scene.endsWith('-hook'))all.push(begin());else cli('start')}
 o.started=ms();
 if(ask==='test')r=cli('status','--wait','30000',T);
 if(ask==='all')r=cli('status','--wait','30000');
 if(ask==='source')r=cli('status','--wait','30000',source);
 if(ask==='hook'){if(!all.length)all.push(begin());all.push(hook('user-prompt-submit','UserPromptSubmit',{prompt:'go on'}));
  r=all.find(x=>says(x)!=='nothing')??all[0];o.hooks=all.map(x=>says(x)).join(', ')}
 o.answer=says(r);o.exit=r.code;o.at=ms();o.text=r.text.replaceAll(dir,'~').replaceAll('\n',' | ').slice(0,700);
 // The command without a wait starts nothing.
 const limit=scene==='live'?10000:20000;
 while(ms()-o.at<limit){const s=cli('status',T);const now=says(s);if(now!=='PASS'&&o.doubt===undefined)o.doubt=ms();if(now==='fail'){o.truth=ms();break}await wait(150)}
 if(rep==='1')o.hand=run('node',['node_modules/vitest/vitest.mjs','run']).code;
 if(o.truth===undefined){const s=cli('status','--wait','30000',T);o.later=says(s)+' exit '+s.code}
}catch(e){o.broken=String(e.message).slice(0,300)}
try{cli('stop')}catch{}
console.log(JSON.stringify(o));
if(!process.env.KEEP)rm(dir,{recursive:true,force:true});
