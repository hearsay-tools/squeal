import {execFileSync} from 'node:child_process';
import {appendFileSync,existsSync,mkdirSync,mkdtempSync,realpathSync,renameSync,symlinkSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {it} from 'vitest';
import {WorktreePaths} from '../../src/core/fs/worktree-paths.js';
import {VitestAdapter} from '../../src/runners/vitest/adapter.js';
import {loadVitest} from '../../src/runners/vitest/load.js';
const {AUDIT_MODE,SEED,OUT,PIN}=process.env as Record<string,string>;
const TMP=dirname(OUT);process.env.TMPDIR=TMP;
const say=(...d:any[])=>appendFileSync(OUT,d.map(x=>typeof x==='string'?x:JSON.stringify(x)).join(' ')+'\n');
const tmp=realpathSync(mkdtempSync(join(TMP,'walk-')));
const git=(cwd:string,...a:string[])=>execFileSync('git',a,{cwd,encoding:'utf8'}).trim();
const put=(root:string,p:string,t:string)=>{const f=join(root,p);mkdirSync(dirname(f),{recursive:true});writeFileSync(f,t)};
function judge(pair:any[],side:string,plant=false):string{
  const out=execFileSync(join(TMP,'bins',side,'judge'),['audit_pair','--ignored','--nocapture'],{input:JSON.stringify(pair)+'\n',encoding:'utf8',maxBuffer:1<<28,env:{...process.env,PLANT:plant?'yes':'no'}});
  const codes=out.match(/JUDGED ([NRTWCU]+)/)?.[1];
  if(!codes||codes.length!==pair[0].closures.length)throw Error('judge '+out.slice(-800));
  return codes;
}
const open=async(root:string)=>new VitestAdapter(new WorktreePaths(root as any),await loadVitest(root as any),()=>{});
async function read(root:string){
  const ad=await open(root);
  try{
    const files=[...await ad.testFiles()].sort((x,y)=>x.path<y.path?-1:1);
    return {root,closures:await Promise.all(files.map(f=>ad.closure(f))),environments:await ad.environment()};
  }finally{await ad.close()}
}
// Apart from `same` in the engine: this file's own comparison of two walks.
const flat=(c:any)=>JSON.stringify([[...c.paths].sort(),(c.packages?.imports??[]).map((x:any)=>JSON.stringify(x)).sort(),[...(c.packages?.builtins??[])].sort(),(c.imports??[]).map((x:any)=>JSON.stringify(x)).sort(),!!c.ownWalk]);
const brief=(c:any)=>({paths:c.paths.filter((p:string)=>!p.includes('__snapshots__')&&!/\.(json|mts|cts|mjs|cjs)$/.test(p)).slice(0,14),names:c.packages?.imports.map((p:any)=>p.name),builtins:c.packages?.builtins,own:!!c.ownWalk});
let prev:string[]=[];
type Files=Record<string,string|null>;
async function trees(tag:string,files:Files,change:Files,config:string,links:string[]=[],inst:Files={}){
  const [a,b]=[join(tmp,tag+'-a'),join(tmp,tag+'-b')];
  mkdirSync(a);git(a,'init','-q');
  const all:Files={'package.json':'{"type":"module"}','.gitignore':'node_modules/\n','vitest.config.mjs':config,...files};
  for(const [p,t] of Object.entries(all))put(a,p,t!);
  git(a,'add','.');git(a,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','x');git(a,'worktree','add','-q','--detach',b,'HEAD');
  for(const [p,t] of Object.entries(change))if(t!==null) put(b,p,t);
  for(const [i,r] of [a,b].entries()){
    const d=join(r,'node_modules');
    if(prev[i])renameSync(join(prev[i]!,'node_modules'),d);
    else{mkdirSync(d);for(const n of ['.pnpm','vitest','vite','@vitest'])if(existsSync('node_modules/'+n))execFileSync('cp',['-al','node_modules/'+n,d+'/'])}
    for(const l of links)if(!existsSync(join(d,l)))symlinkSync('../packages/'+l,join(d,l));
    for(const [p,t] of Object.entries(inst))put(d,p,t!);
  }
  prev=[a,b];
  const pair=[await read(a),await read(b)];
  const names=pair.map(r=>JSON.stringify(r.closures.map(c=>c.testFile)));
  if(!pair[0]!.closures.length||names[0]!==names[1])throw Error('not paired');
  return pair;
}
const cfg=(alias:string)=>`const r=import.meta.dirname;export default {resolve:{alias:${alias}},test:{include:['**/*.test.ts'],cache:false}}`;
const lazy=(s:string)=>`import {it} from 'vitest';import(${JSON.stringify(s)}).catch(()=>0);it('ok',()=>{});`;
const ONE='export default 1;',TWO='export default 2;';

it('fresh and shared',{timeout:360000},async()=>{
 let s=Number(SEED)>>>0;
 const rnd=()=>{s=(s+0x6d2b79f5)>>>0;let t=s;t=Math.imul(t^t>>>15,t|1);t^=t+Math.imul(t^t>>>7,t|61);return((t^t>>>14)>>>0)/4294967296};
 const pick=<T,>(a:T[]):T=>a[Math.floor(rnd()*a.length)]!;
 const total:Record<string,number>={}, plant:Record<string,number>={};let mismatch=0,differ=0;
 for(let j=0;j<72;j++){
   const sym=pick(['x','foo','lib','x-y','@x/y','url','node:path','path','util','zlib','buffer','stream','module','@','~'])+((j%3===0)?j:'');
   const dir=pick(['src','node_modules/ws','packages/ws']);
   const colon=pick(['app:','app:sub:','plugin:','thing:', 'cfg:', 'https:', 'data:', 'file:', 'node:']);
   const lead=pick(['./virt-','../virt-','/app/','/@app/','./virt:', '/app:', './local-', '/assets/', '.hidden/','/a/']);
   const re=(x:string)=>'/^'+x.replace(/[./?]/g,'\\$&')+'(.*)$/';
   const reg=(x:string)=>`{find:${re(x)},replacement:r+'/${dir}/$1'}`;
   const alias=`[{find:'${sym}',replacement:r+'/${dir}'},${reg(colon)},${reg(lead)},${reg('thing?')},${reg('util/')},${reg('pick-')}]`;
   const files:Files={'packages/ws/package.json':'{"name":"ws"}','packages/ws/here.ts':ONE,'src/here.ts':ONE,'package.json':JSON.stringify({type:'module',imports:{'#dep/*':'./src/*.ts'}})},change:Files={};
   const routes=[sym+'/',lead,colon,'util/','thing?','pick-','ws/','#dep/','../src/','plain-pkg/','../src/'];
   const names:string[]=[];
   for(const [i,prefix] of routes.entries()){
    const n='p'+j+'x'+i, extra=i===5||i===7?'':pick(['','','.js','.mjs','.jsx','.ts','.ts?raw','?url','?raw','?v=1','?local','/index.js']);
    const spec=prefix+n+extra;names.push(spec);
    const base=([7,8,10].includes(i)?'src':i===6?'packages/ws':dir.replace('node_modules','packages'))+'/'+n;
    const tail=i===5||i===7?'.ts':pick(['.ts','.ts','.js','.tsx','.mts','/index.ts','/index.js','/index.mjs']);
    if(i===10||i!==5&&i!==7&&rnd()<.24)files[base+tail]=ONE;
    else if(i!==9) change[base+tail]=TWO;
    const test=`test/t${String(i).padStart(2,'0')}.test.ts`;
    if(rnd()<.33){files[test]=`import './m${i}';import {it} from 'vitest';it('ok',()=>{});`;files[`test/m${i}.ts`]=`import(${JSON.stringify(spec)}).catch(()=>0);`}
    else files[test]=lazy(spec);
   }
   const data=await trees('r'+j,files,change,cfg(alias),['ws'],{'plain-pkg/package.json':'{"name":"plain-pkg","type":"module"}'});
   const codes=judge(data,AUDIT_MODE),fault=judge(data,AUDIT_MODE,true);
   say('PAIR',j,dir,names,codes,fault);
   data[0]!.closures.forEach((c,i)=>{
     const d=data[1]!.closures[i]!, diff=flat(c)!==flat(d), code=codes[i]!, planted=fault[i]!;
     if(diff)differ++;
     total[code]=(total[code]??0)+1;plant[planted]=(plant[planted]??0)+1;
     for(const k of [code,planted])if('TW'.includes(k)&&(k==='W')!==(diff||!!d.ownWalk))mismatch++;
     if(code==='W'||(planted==='W'&&plant.W<=3))say('WRONG',j,i,code,planted,names[i],brief(c),brief(d));
   });
 }
 say('DONE',SEED,total,plant,differ,mismatch);
 if(mismatch||!plant.W||!total.T||total.U)throw Error('check raw cases');
});
