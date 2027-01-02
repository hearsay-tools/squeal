// node hooks.mjs <scene: route|edit|same|heal|setup> <how: stop|kill|update|new> <fillers> [tag]
// Hooks of two sessions in the first 10 s after a daemon start. One knew the project before.
import {Project,seed,wait,write,join,A,S} from './kit.mjs';
const [scene,how,fillers,tag='0']=process.argv.slice(2);
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
// Something outside the tree decides where an import leads, and the plugin is slow with it after a change.
const ROUTE={head:"import fs from 'node:fs';const mode=fs.readFileSync(process.env.HOME+'/route','utf8').trim();\n",top:`plugins:[{name:'book',configResolved(c){const p=c.plugins.find(x=>x.name==='alias');const old=p.resolveId.handler??p.resolveId;p.resolveId=async function(id,...a){if(!id.endsWith('/core'))return old.call(this,id,...a);if(mode!=='base')await new Promise(r=>setTimeout(r,2500));return mode==='bad'&&String(a[0]).endsWith('/list.ts')?import.meta.dirname+'/src/two.ts':import.meta.dirname+'/src/core.ts'}}}],`};
async function one(arm){
 const p=new Project('hooks');p.arm=arm;let verdict='?';const seen=[];
 const hook=async(...a)=>{const h=await p.hook(...a);seen.push(h);return h};
 const batch=s=>hook('post-tool-batch',s,{tool_calls:[{tool_name:'Read',tool_use_id:'t'+Math.random(),tool_input:{file_path:p.at('README')}}]});
 const fails=h=>[...h.text.replaceAll('\\n','\n').matchAll(/^.*FAIL {2}.*price.*$/gm)].length,passes=h=>[...h.text.replaceAll('\\n','\n').matchAll(/^.*PASS {2}.*price.*$/gm)].length;
 try{
  seed(p,{fillers:+fillers,config:scene==='route'?ROUTE:{}});
  write(join(p.home,'route'),'base');p.put('src/two.ts','export const one=2;\n');
  if(scene==='heal')p.put(S,"export {n} from './bad';\n");
  p.git('add','-A');p.git('commit','-qm','start','--allow-empty');p.install();
  p.arm=how==='update'?'older':arm;
  p.cli('start');await hook('session-start','old',{source:'startup'});await hook('user-prompt-submit','old',{prompt:'go'});
  const first=p.cli('run','--all','--wait','90000');if(first.code!==(scene==='heal'?1:0))throw Error('first '+first.code);
  await p.marked();for(let i=0;i<3;i++){await batch('old');await wait(300)}
  const before=seen.length;const told=seen.reduce((n,h)=>n+fails(h),0);if(told!==(scene==='heal'?1:0))p.say('  note: told before '+told);
  if(how==='kill')p.say('  killed '+p.kill());else if(how!=='new')p.cli('stop');
  if(scene==='route')write(join(p.home,'route'),'bad');
  if(scene==='edit')p.put(S,"export {n} from './bad';\n");
  if(scene==='heal')p.put(S,"export {n} from './good';\n");
  if(scene==='setup')p.put('test/setup.ts','globalThis.unit=2;\n');
  if(how==='new'){p.git('worktree','add','-q','--detach',p.dir+'/two');p.cwd=p.dir+'/two';p.install();if(scene==='edit')p.put(S,"export {n} from './bad';\n");if(scene==='setup')p.put('test/setup.ts','globalThis.unit=2;\n')}
  p.arm=arm;const sess=how==='new'?['fresh','fresh2']:['old','fresh'];
  const t0=Date.now();
  // The first hook itself starts the daemon.
  await Promise.all([hook('session-start',sess[1],{source:'startup'}),how==='new'?hook('session-start',sess[0],{source:'startup'}):hook('user-prompt-submit','old',{prompt:'again'})]);
  const loop=async s=>{let n=0;while(Date.now()-t0<11000){await batch(s);n++;if(n===3)await hook('user-prompt-submit',s,{prompt:'more'});if(n%9===0)await hook('stop',s,{stop_hook_active:false});await wait(200)}};
  const poll=async()=>{while(Date.now()-t0<11000){const r=await p.go(['status','--json']);try{const v=JSON.parse(r.out);p.say(`  ${Date.now()-t0} ms: status open ${v.unconfirmedImports??0} counts ${JSON.stringify(v.testFileCounts)} failures ${(v.knownFailures??[]).length} ${r.ms} ms`)}catch{}await wait(700)}};
  await Promise.all([...sess.map(loop),poll()]);
  const end=await p.ask([A]),all=p.cli('run','--all','--wait','90000');for(const s of sess){await batch(s);await hook('stop',s,{stop_hook_active:false})}
  const hand=p.byHand(),wrong=[],after=seen.slice(before),red=hand.red.includes(A);
  if((end.code===1)!==red||end.code===3)wrong.push(`named exit ${end.code}, by hand ${hand.red}`);if(all.code!==(hand.code?1:0))wrong.push('all exit '+all.code);
  if(red!==['route','edit','setup'].includes(scene))wrong.push(scene==='setup'?'':'SCENE by hand '+hand.red);
  for(const s of sess){const own=after.filter(h=>h.session===s);const f=own.map(fails),nf=f.reduce((a,b)=>a+b,0),np=own.map(passes).reduce((a,b)=>a+b,0);
   const firstFail=f.findIndex(x=>x>0);
   p.say(`  session ${s}: FAIL told ${nf}, PASS told ${np}, first FAIL after ${firstFail<0?'-':own[firstFail].t-t0} ms by ${own[firstFail]?.event}`);
   // A start of a session may list what is known, and a stop too. Each event message once.
   const messages=own.filter(h=>h.event==='post-tool-batch'||h.event==='user-prompt-submit').map(fails).reduce((a,b)=>a+b,0);
   if(red&&nf===0)wrong.push(`LOST: ${s} never told`);if(red&&messages>1)wrong.push(`TWICE: ${s} told ${messages} times`);if(!red&&nf)wrong.push(`${s} told a failure that is none (${nf})`);
   if(scene==='heal'&&s==='old'&&np!==1)wrong.push(`PASS told ${np} times to old`);
   if(red)for(const h of own.slice(0,firstFail<0?undefined:firstFail))if(/all \d+ test files? (is|are)? ?current|all \d+ test files current/.test(h.text))wrong.push(`CALLED CURRENT by ${h.event} at ${h.t-t0} ms`)}
  const slow=after.filter(h=>h.ms>1800),codes=after.filter(h=>h.code!==0);
  if(slow.length)wrong.push('SLOW '+slow.map(h=>h.event+' '+h.ms).join());if(codes.length)wrong.push('codes '+codes.map(h=>h.event+h.code));
  const ms=after.map(h=>h.ms).sort((a,b)=>a-b);
  verdict=(wrong.length?'WRONG: '+wrong.filter(Boolean).join('; '):'right')+` | ${after.length} hooks, median ${ms[ms.length>>1]}, max ${ms.at(-1)} ms; `+['session-start','user-prompt-submit','post-tool-batch','stop'].map(e=>e+' max '+Math.max(...after.filter(h=>h.event===e).map(h=>h.ms))).join(', ');
  for(const h of after)if(h.text)p.say(`  ${String(h.t-t0).padStart(6)} ms ${h.session} ${h.event} (${h.ms} ms): ${h.text.replaceAll('\\n',' | ').replaceAll('\n',' | ').slice(0,600)}`);
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,400)}
 finally{p.end();console.log(`== ${arm} v${process.env.V??5} hooks ${scene} ${how} ${fillers} #${tag}: ${verdict}`);console.log(p.out.join('\n'));console.log(p.logs().map(x=>'    log: '+x).join('\n'))}
}
for(const arm of arms)await one(arm);
