import fs from 'node:fs';
import {syncBuiltinESMExports} from 'node:module';
import {dirname,join,resolve} from 'node:path';
import {setTimeout as rest} from 'node:timers/promises';
import {randomUUID} from 'node:crypto';
import assert from 'node:assert/strict';
const [side,mode,src]=process.argv.slice(2);
const log=(...x)=>console.log('PROBE',side,mode,...x);
const scratch=process.env.TMPDIR;
const exists=fs.existsSync;
let observe=()=>{};
fs.existsSync=function(path){ const value=exists(path); observe(path,value); return value; };
syncBuiltinESMExports();
const {createVitestAdapter}=await import(resolve(src,'src/runners/vitest/index.ts'));
const setup=`import {fileURLToPath} from 'node:url';
export default {
 resolve:{alias:{pkg:fileURLToPath(new URL('./src/items', import.meta.url))}},
 test:{include:['*.test.ts'], cache:false},
 plugins:[{name:'barrier', enforce:'pre',async transform(_,id){await process.__barrier?.(id)}}]
}`;
function fixture(files){
 const root=fs.mkdtempSync(join(scratch,'walk-'));
 const at=p=>join(root,p);
 const write=(p,s)=>{fs.mkdirSync(dirname(at(p)),{recursive:true});fs.writeFileSync(at(p),s)};
 const move=(p,q)=>fs.renameSync(at(p),at(q));
 const drop=p=>move(p,join('..',randomUUID()));
 write('package.json','{"type":"module"}');write('vitest.config.mjs',setup);
 for(const [p,s] of Object.entries(files))write(p,s);
 const open=()=>createVitestAdapter({root,cache:false});
 return {root,at,write,move,drop,open};
}
const delta=(a,b)=>{let missing=b.filter(x=>!a.includes(x)),extra=a.filter(x=>!b.includes(x));return {n:missing.length+extra.length,missing:missing.slice(0,4),extra:extra.slice(0,4)}};
const ref={project:'',path:'x.test.ts'};
const req=p=>`import {createRequire} from 'node:module';const require=createRequire(import.meta.url);export const lookup=()=>require.resolve('${p}');`;
const dep='src/items/a.ts';
const value=`import '../deep.ts';export const data=1;`;
const late={
 literal:`import './items/a.ts';`,dynamic:`export const go=()=>import('./items/a.ts');`,
 url:`export const url=new URL('./items/a.ts',import.meta.url);`,
 glob:`export const all=import.meta.glob('./items/*.ts');`,alias:`import 'pkg/a.ts';`,
 link:`import './items/a.ts';`,raw:`export {default} from '/a.txt?raw';`
};
const run=async (host,fx)=>{const report=await host.run([ref],{runId:randomUUID(),logDir:fx.at('.logs'),timeoutMs:null});return report.results.map(r=>r.outcome).join(',')};
async function scenario(kind,change){
 const raw=kind==='raw', p=raw?'a.txt':dep, content=raw?'old':value;
 const aba=change==='back';
 const fx=fixture({
  'x.test.ts':raw?`import './src/early.ts';import read from './src/held.ts';import {it,expect} from 'vitest';it('old',()=>expect(read).toBe('old'));`:`import './src/early.ts';import './src/held.ts';`,
  'src/early.ts':req(raw?'../a.txt':'./items/a.ts')+(raw?'':late[kind]),
  'src/held.ts':late[kind]+`\nimport './tail.ts';`, 'src/tail.ts':'export const done=true;',
  'src/deep.ts':'export const other=1;', 'src/items/keep.ts':'export const kept=true;',
  'src/other/a.ts':`import '../new.ts';`, 'src/new.ts':'export const other=2;',
  'public/a.txt':aba?'public':'old',...(change==='add'?{}:{[p]:content})
 });
 const host=await fx.open(); let first,edited=false,returned=false,questions=[];
 try {
  await host.testFiles();
  observe=(path,v)=>{if(path===fx.at(p)&&new Error().stack.includes('/vitest/graph.ts')){questions.push(v);first??=v;}};
  process.__barrier=async id=>{
   if(id.endsWith('/src/held.ts')&&!edited){
    for(let i=0;i<500&&first===undefined;i++)await rest(5);
    if(first===undefined)return;
    await rest(25);
    if(change==='link'){fx.move('src/items','src/saved');fs.symlinkSync('other',fx.at('src/items'),'dir')}
    else if(change==='add')fx.write(p,content);
    else fx.drop(p);
    edited=true;
   }
   if(aba&&id.endsWith('/src/tail.ts')&&edited&&!returned){await rest(10);fx.write(p,content);returned=true;}
  };
  const initial=await host.closure(ref);process.__barrier=undefined;observe=()=>{};
  assert.equal(edited,true,`${kind} ${change}: never reached barrier after first ask`);
  assert.equal(first,change!=='add');if(aba)assert(returned);
  const signal=raw?'public/a.txt':kind==='link'?'src/new.ts':'src/deep.ts';
  const initialHas=initial.paths.includes(signal);
  const edges=initial.imports?.find(m=>m.path==='src/held.ts');
  const warm=await host.closure(ref);
  const before=aba?await run(host,fx):null;
  await host.invalidate([{path:p,kind:aba?'touch':change==='link'?'change':change}]);
  const next=await host.closure(ref);
  const fresh=await fx.open();
  try {
   await fresh.testFiles(); const expected=await fresh.closure(ref);
   const diff=delta(next.paths,expected.paths);
   const result={kind,change,questions,edges:edges&&[edges.static,edges.dynamic],initialHas,warm:warm.paths.includes(signal),settled:next.paths.includes(signal),fresh:expected.paths.includes(signal),diff};
   if(aba){result.actual=before;result.afterTouch=await run(host,fx);result.freshRun=await run(fresh,fx);fx.write('public/a.txt','changed');await host.invalidate([{path:'public/a.txt',kind:'change'}]);result.publicEdited=await run(host,fx)}
   log(JSON.stringify(result));
   if(mode==='mutant'){assert.equal(initialHas,false);assert.equal(expected.paths.includes(signal),true);log('KILLED: missing public/a.txt before invalidation')}
   else if(raw&&change==='delete')assert(initialHas,'lost public/a.txt');
  }finally{await fresh.close()}
 }finally{process.__barrier=undefined;observe=()=>{};await host.close()}
}
async function seeds(){
 let state=1379001;
 function roll(n){state=(Math.imul(state,1664525)+1013904223)>>>0;return Math.floor(state*n/4294967296)}
 const mod=i=>`src/m${i}.ts`;
 const body=(i,step)=>`import './m${(i+8)%64}.ts';export const x=${step};\n`;
 const files={'src/held.ts':`import './m0.ts';`};
 for(let i=0;i<64;i++)files[mod(i)]=body(i,0);
 for(let i=0;i<8;i++)files[`t${i}.test.ts`]=`import './src/m${i}.ts';export const go=()=>import('./src/m${(i+9)%64}.ts');`+(i===0?`import './src/held.ts';`:'');
 const fx=fixture(files),host=await fx.open();const tally=[0,0,0,0,0];let checked=0,during=0,bad=0;
 let seq=0;const existsAt=i=>exists(fx.at(mod(i)));
 function pick(present){for(let i=0,n=roll(80);i<80;i++,n=(n+1)%80)if(existsAt(n)===present)return n;throw Error('no choice')}
 function change(k){
  const i=pick(k!==1),p=mod(i);tally[k]++;
  if(k===2){fx.drop(p);return [{path:p,kind:'delete'}]}
  if(k===3){const j=pick(false);fx.move(p,mod(j));return [{path:p,kind:'delete'},{path:mod(j),kind:'add'}]}
  if(k===4)fx.write(p,'import {');else fx.write(p,body(i,seq)+`import './m${roll(80)}.ts';`);
  return [{path:p,kind:k===1?'add':'change'}];
 }
 try {
  const tests=await host.testFiles();assert.equal(tests.length,8);
  const walk=h=>Promise.all(tests.map(t=>h.closure(t)));
  await walk(host);
  for(seq=1;seq<=208;seq++){
   for(let j=0;j<3;j++){
    const n=Array.from({length:80},(_,i)=>existsAt(i)).filter(Boolean).length;
    const k=roll(5);await host.invalidate(change(n<55?1:n>74?2:k));
   }
   if(seq%4===0){
    fx.write('src/held.ts',`import './m${roll(64)}.ts';export const n=${seq};`);await host.invalidate([{path:'src/held.ts',kind:'change'}]);
    let notice;
    process.__barrier=async id=>{if(id.endsWith('/src/held.ts')&&!notice){await rest(10);notice=change((seq/4)%5);during++;}};
    await walk(host);process.__barrier=undefined;assert(notice,'missed held transform');await host.invalidate(notice);
   }
   await rest(8);const actual=await walk(host);const cold=await fx.open();
   try {
    assert.deepEqual(await cold.testFiles(),tests);const expected=await walk(cold);
    for(let i=0;i<tests.length;i++){
     checked++;const d=delta(actual[i].paths,expected[i].paths);
     if(d.n||JSON.stringify(actual[i].paths)!==JSON.stringify(expected[i].paths)){
      if(++bad<=10)log('different',seq,i,JSON.stringify(d));
     }
    }
   }finally{await cold.close()}
   if(seq%50===0)log('after',seq,checked,bad);
  }
  log(JSON.stringify({seed:1379001,sequences:seq-1,checked,bad,during,tally}));
 }finally{await host.close()}
}
if(mode==='simple'){
 for(const k of Object.keys(late))for(const c of k==='link'?['link']:['add','delete'])await scenario(k,c);
}else if(mode==='mutant')await scenario('raw','delete');
else if(mode==='seeds')await seeds();
else if(mode==='back')await scenario('raw','back');
