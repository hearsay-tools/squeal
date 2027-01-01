import {writeFileSync,mkdtempSync,existsSync,symlinkSync,mkdirSync,unlinkSync,realpathSync} from 'node:fs';
import {setTimeout as wait} from 'node:timers/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import assert from 'node:assert/strict';
import {TurnHops} from '../src/runners/vitest/turn-hops.ts';
import {createVitestAdapter} from '../src/runners/vitest/index.ts';
const dir=()=>mkdtempSync(join(tmpdir(),'turn-'));
const root=dir(),hub=join(root,'hub.mjs');writeFileSync(hub,'');
const before={code:'',deps:['/before.mjs']}, after={code:'',deps:['/after.mjs']};
let served:any={url:'/hub.mjs',transformResult:null};
let ask:any;
const ssr={moduleGraph:{getModuleById:()=>served},transformRequest:async()=>ask()};
const project={config:{root},vite:{environments:{ssr},config:{resolve:{alias:[]},publicDir:''}}};
const h=new TurnHops();let release;
ask=()=>new Promise(res=>{release=res});
const a=h.of(project,hub),b=h.of(project,hub);served.transformResult=after;release(before);
assert.deepEqual((await a).targets,[join(root,'before.mjs')]);assert.deepEqual((await b).targets,[join(root,'after.mjs')]);
served.transformResult=null;
let n=0;ask=async()=>{if(!n++)throw new Error('test');return after};
const errHops=new TurnHops();const [x,y]=await Promise.all([errHops.of(project,hub),errHops.of(project,hub)]);
assert.equal(x.transform,null);assert.equal(y.transform,after);assert.equal(n,2);
console.log('PENDING old original, new follower; transform error retried OK');
const files=Array.from({length:4000},(_,i)=>join(root,`m${i}.mjs`));
for(const f of files)writeFileSync(f,'');
const ts=files.map((f,i)=>({transformResult:{code:'',deps:[`/m${(i+1)%files.length}.mjs`]}}));const table=new Map(files.map((f,i)=>[f,ts[i]]));
ssr.moduleGraph.getModuleById=(id)=>table.get(id);
function mem(){global.gc();return process.memoryUsage().heapUsed}
async function load(){const t=new TurnHops();for(const f of files) if(t.exists(f)) await t.of(project,f);return [new WeakRef(t),mem()]}
await load();await wait(5);const first=mem();const [ref,during]=await load();await wait(30);const last=mem();console.log('HEAP',first,during,last,'delta',during-first,'left',last-first,'live',!!ref.deref());assert(!ref.deref());
// Does a real held walk whose predecessor saw a missing file see it at its own visit?
const w=dir();const put=(p,t)=>writeFileSync(join(w,p),t);
mkdirSync(join(w,'node_modules'));symlinkSync(realpathSync('node_modules/vitest'),join(w,'node_modules/vitest'));
put('package.json','{"type":"module"}');put('vitest.config.mjs',`import fs from 'node:fs'; export default {plugins:[{name:'hold',async transform(_,id){if(id.endsWith('/held.mjs')){fs.writeFileSync(${JSON.stringify(join(w,'entered'))},'');await new Promise(r=>setTimeout(r,1200))}}}]}`);
put('a.test.mjs',`import './hub.mjs'`);put('b.test.mjs',`import './held.mjs'`);put('held.mjs',`import './hub.mjs'`);put('hub.mjs',`export const f=()=>require('./made.cjs')`);put('deep.cjs','module.exports=1;');
const adapter=await createVitestAdapter({root:w});
try{
 const calls=(await adapter.testFiles()).map(f=>adapter.closure(f));
 const first=await calls[0];assert(first.paths.includes('made.cjs'));
 for(let i=0;i<200 && !existsSync(join(w,'entered'));i++)await wait(10);
 assert(existsSync(join(w,'entered')));put('made.cjs',`module.exports=require('./deep.cjs')`);
 const second=await calls[1];const fresh=await adapter.closure(second.testFile);
 console.log('RAW ADAPTER',JSON.stringify({second:second.paths,fresh:fresh.paths}));
 assert(fresh.paths.includes('deep.cjs'));
}finally{await adapter.close()}
