// node steady.mjs <plain|route|busy|mix> <stop|update|live> <gap ms> <edits> [tag]: edits keep coming right after a daemon start, over 200 test files.
import {Project,seed,wait,write,read,join,S,B} from './kit.mjs';
import {spawn} from 'node:child_process';
const [scene,how,gap,edits,tag='0']=process.argv.slice(2);
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
const OWN='test/price.test.ts',NEAR=[0,1,2,3,4,5].map(i=>`test/near/n${i}.test.ts`);
const R={head:"import fs from 'node:fs';const mode=fs.readFileSync(process.env.HOME+'/route','utf8').trim();\n",top:`plugins:[{name:'book',configResolved(c){const p=c.plugins.find(x=>x.name==='alias');const old=p.resolveId.handler??p.resolveId;p.resolveId=async function(id,...a){if(!id.endsWith('/core')||!String(a[0]).endsWith('/list.ts'))return old.call(this,id,...a);if(mode!=='base')await new Promise(r=>setTimeout(r,2500));return mode==='bad'?import.meta.dirname+'/src/two.ts':import.meta.dirname+'/src/core.ts'}}}],`};
for(const arm of arms){
 const p=new Project('steady'),wrong=[],T={own:[],src:[],near:[],list:[]};let verdict='?',none=0,asked=0,w=null,rest='',used=0;const busy=scene==='busy'||scene==='mix';
 try{
  seed(p,{fillers:300,config:scene==='route'?R:{}});write(join(p.home,'route'),'base');p.put('src/two.ts','export const one=2;\n');
  const test=(f,ms,up)=>p.put(f,`import {test,expect} from 'vitest';\nimport {n} from '${up}src/price';\ntest('price',async()=>{await new Promise(r=>setTimeout(r,${ms}));expect(n).toBe(1)});\n`);
  test(OWN,300,'../');NEAR.forEach((f,i)=>test(f,i===5?2500:150*i,'../../'));
  if(busy){p.put('.gitignore','node_modules/\nsrc/**/*.js\ndist/\nbusy/\n');p.put('busy/keep','1');p.put('test/dir.test.ts',"import {test,expect} from 'vitest';\nimport fs from 'node:fs';\ntest('dir',()=>expect(fs.readdirSync('busy').includes('keep')).toBe(true));\n")}
  p.put(S,"export {n} from './good';\n");p.git('add','-A');p.git('commit','-qm','start');p.install();
  p.arm=how==='update'?(process.env.OLD||'older'):arm;
  const first=p.cli('run','--all','--wait','100000');if(first.code)throw Error('first '+first.code);await p.marked();
  const hooks=[];const hook=async(e,x)=>{const h=await p.hook(e,'s',x);hooks.push(h);return h};
  await hook('session-start',{source:'startup'});
  if(how!=='live')p.cli('stop');if(scene==='route')write(join(p.home,'route'),'bad');
  p.arm=arm;let bad=false,end=false;if(scene==='mix')p.git('branch','b1');
  if(busy){w=spawn('sh',['-c',`i=0; while :; do i=$((i+1)); : > busy/t$i; rm -f busy/t$((i-1)); ${scene==='mix'?'[ $((i%3)) = 0 ] && git symbolic-ref HEAD refs/heads/b1; [ $((i%3)) = 1 ] && git symbolic-ref HEAD refs/heads/main;':''} sleep 0.12; done`],{cwd:p.cwd,env:p.env,stdio:'ignore'})}
  const cpu=()=>{if(process.platform!=='linux')return 0;let t=0;for(const[pid,c]of p.pids()){if(/ hook | status /.test(c))continue;try{const x=read(`/proc/${pid}/stat`,'utf8').split(') ')[1].split(' ');t+=(+x[11]+ +x[12]+ +x[13]+ +x[14])/100}catch{}}return t};
  const loop=(async()=>{while(!end){await hook('post-tool-batch',{tool_calls:[{tool_name:'Read',tool_use_id:'t'+Math.random(),tool_input:{file_path:p.at('README')}}]});await wait(400)}})();
  for(let k=0;k<+edits;k++){
   const t0=Date.now();
   if(k%2===0){bad=!bad;p.put(S,`export {n} from './${bad?'bad':'good'}';\n// ${k}\n`)}else{p.put(OWN,`import {test,expect} from 'vitest';\nimport {n} from '../src/price';\ntest('price',async()=>{await new Promise(r=>setTimeout(r,300));expect(n).toBe(1)});// ${k}\n`)}
   if(k===0&&how!=='live')p.cli('start');
   const left=+gap-400,asks={own:[OWN],src:[S],near:[NEAR[k%6]],...(scene==='route'||k%3===0?{list:[B]}:{})};
   const got=await Promise.all(Object.entries(asks).map(async([n,f])=>[n,await p.ask(f,left)]));
   for(const[n,a]of got){asked++;const want=n==='list'?(scene==='route'?1:0):bad?1:0;
    if(a.code===3){none++;continue}
    if(a.code!==want)wrong.push(`edit ${k} ${n}: ${a.code===0?'WRONG PASS':'WRONG '+a.code} want ${want} complete ${a.complete}`);else T[n].push(a.ms);
    if(a.code===0&&!Object.keys(a.files).length)wrong.push(`edit ${k} ${n}: a pass without a file`)}
   await wait(Math.max(0,+gap-(Date.now()-t0)));
  }
  const last=await Promise.all([OWN,S,...NEAR,B,...(busy?['test/dir.test.ts']:[])].map(f=>p.ask([f])));
  for(const a of last){const want=a.names[0]==='test/dir.test.ts'?0:a.names[0]===B?(scene==='route'?1:0):bad?1:0;if(a.code!==want)wrong.push(`end ${a.names} exit ${a.code} want ${want}`)}
  used=cpu();if(busy){const d=await p.ask(['test/dir.test.ts'],20000),o=await p.ask([OWN],20000);await wait(4000);const c=cpu();await wait(15000);
   rest+=`, beside the writer: dir ${d.code}/${d.ms} own ${o.code}/${o.ms}, rest ${(cpu()-c).toFixed(2)} s in 15`;if(d.code===1)wrong.push('dir fails');if(d.ms>23000||o.ms>23000)wrong.push('a wait past its end');if(o.code!==(bad?1:0))wrong.push('own beside the writer '+o.code)}
  if(w){w.kill('SIGKILL');await wait(300);if(scene==='mix')p.git('symbolic-ref','HEAD','refs/heads/main')}
  await wait(1500);end=true;await loop;
  const all=p.cli('run','--all','--wait','100000'),hand=p.byHand(),state=await p.ask([]);
  if(all.code!==(hand.code?1:0))wrong.push(`run --all ${all.code}, by hand ${hand.code}`);
  const said=[...new Set((state.v.knownFailures??[]).filter(f=>f.validity==='current').map(f=>f.check?.testPath))].sort();
  if(String(said)!==String(hand.red))wrong.push(`status says ${said}, by hand ${hand.red}`);
  const slow=hooks.filter(h=>h.ms>1800);if(slow.length)wrong.push('SLOW '+slow.map(h=>h.event+h.ms));
  const text=hooks.map(h=>h.text.replaceAll('\\n','\n')).join('\n');
  p.say(`  hooks ${hooks.length}, max ${Math.max(...hooks.map(h=>h.ms))} ms, FAIL lines ${[...text.matchAll(/^.*FAIL {2}.*$/gm)].length}, PASS lines ${[...text.matchAll(/^.*PASS {2}.*$/gm)].length}`);
  for(const h of hooks)if(h.text&&/FAIL|PASS|pass/.test(h.text))p.say('  TOLD '+h.event+': '+h.text.replaceAll('\\n',' | ').replaceAll('\n',' | ').slice(0,1500));
  const word={};for(const m of text.matchAll(/^\W*(?:.*")?(FAIL|PASS) {2}(test\/\S+)/gm))word[m[2]]=m[1];
  p.say('  LAST '+JSON.stringify(word));const open=Object.entries(word).filter(([t,v])=>v==='FAIL'&&!hand.red.includes(t)).map(([t])=>t);if(open.length)p.say('  STILL FAIL FOR THE SESSION '+open);rest+=`, last word FAIL though passing ${open.length}`;
  if(hand.red.length&&!/FAIL {2}/.test(text))wrong.push('LOST: no failure told');
  await wait(3000);const c0=cpu();await wait(20000);rest+=`, cpu edits ${used.toFixed(1)} s, rest ${(cpu()-c0).toFixed(2)} s in 20`;
  if(+edits===4){const w=[];for(let i=0;i<6;i++){const c=cpu();await wait(30000);w.push((cpu()-c).toFixed(2))}rest+=', rest windows of 30 s '+w.join(' ')}
  const mid=a=>a.length?a.sort((x,y)=>x-y)[a.length>>1]:'-';
  verdict=(wrong.length?'WRONG: '+wrong.slice(0,12).join('; '):'right')+` | answers ${asked-none} of ${asked}; `+Object.entries(T).map(([n,a])=>`${n} ${a.length}x${mid(a)}`).join(' ')+rest;
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,400)}
 finally{w?.kill('SIGKILL');p.end();console.log(`== ${arm} v${process.env.V??5} steady ${scene} ${how} ${gap} ${edits} #${tag}: ${verdict}`);console.log(p.out.join('\n'));console.log(p.logs().slice(-8).map(x=>'    log: '+x).join('\n'))}
}
