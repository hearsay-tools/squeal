import {execFileSync} from 'node:child_process';
import {appendFileSync,existsSync,mkdirSync,mkdtempSync,realpathSync,renameSync,rmSync,symlinkSync,writeFileSync} from 'node:fs';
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
  const out=execFileSync(join(TMP,side),['audit_pair','--ignored','--nocapture'],{input:JSON.stringify(pair)+'\n',encoding:'utf8',maxBuffer:1<<28,env:{...process.env,PLANT:plant?'yes':'no'}});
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
  for(const [p,t] of Object.entries(change))if(t===null)rmSync(join(b,p));else put(b,p,t);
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

async function pairs(){
  const WS={'packages/viaworkspace/package.json':'{"name":"viaworkspace"}','packages/viaworkspace/here.ts':ONE};
  const cases:[string,string,Record<string,string>,Files,Files][]=[
    ['viaworkspace',`{opt:r+'/node_modules/viaworkspace'}`,{case:'opt/gone',direct:'viaworkspace/gone',here:'opt/here'},WS,{'packages/viaworkspace/gone.ts':TWO}],
    ['workspace-by-name',`{opt:'viaworkspace'}`,{case:'opt/gone'},WS,{'packages/viaworkspace/gone.ts':TWO}],
    ['workspace-by-regexp',`[{find:/^opt-(.*)$/,replacement:r+'/node_modules/viaworkspace/$1'}]`,{case:'opt-gone'},WS,{'packages/viaworkspace/gone.ts':TWO}],
    ['source',`{'@':r+'/src'}`,{case:'@/gone',query:'@/gone?raw',here:'@/here'},{},{'src/gone.ts':TWO}],
    ['dollar',`{'$lib':r+'/src'}`,{case:'$lib/gone'},{},{'src/gone.ts':TWO}],
    ['hash',`{'#':r+'/src'}`,{case:'#/gone',here:'#/here'},{},{'src/gone.ts':TWO}],
    ['builtin-folder',`{util:r+'/src/util'}`,{case:'util/gone'},{'src/util/x.ts':ONE},{'src/util/gone.ts':TWO}],
    ['builtin-regexp',`[{find:/^(util|path)$/,replacement:r+'/src/$1-shim'}]`,{case:'util'},{},{'src/util-shim.ts':TWO}],
    ['colon',`[{find:/^app:(.*)$/,replacement:r+'/src/$1'}]`,{case:'app:gone'},{},{'src/gone.ts':TWO}],
    ['relative-regexp',`[{find:/^\\.\\/virt-(.*)$/,replacement:r+'/src/$1'}]`,{case:'./virt-gone'},{},{'src/gone.ts':TWO}],
    ['slash-regexp',`[{find:/^\\/app\\/(.*)$/,replacement:r+'/src/$1'}]`,{case:'/app/gone'},{},{'src/gone.ts':TWO}],
  ];
  const seen:string[]=[];
  for(const [tag,alias,specs,files,add] of cases){
    const tests=Object.fromEntries(Object.entries(specs).map(([n,s])=>[n+'.test.ts',lazy(s)]));
    const data=await trees(tag,{'src/here.ts':ONE,...files,...tests},add,cfg(alias),files===WS?['viaworkspace']:[]);
    const said={base:judge(data,'base'),first:judge(data,'first'),head:judge(data,'head'),planted:judge(data,'head',true)};
    data[0]!.closures.forEach((c,i)=>{
      const d=data[1]!.closures[i]!;
      say('PAIR',tag,c.testFile.path,`base=${said.base[i]} first=${said.first[i]} head=${said.head[i]} planted=${said.planted[i]} differ=${flat(c)!==flat(d)}`,brief(c),'->',brief(d));
      if('TW'.includes(said.head[i]!)&&(said.head[i]==='W')!==(flat(c)!==flat(d)))throw Error('comparisons disagree');
      if(said.head[i]==='W')seen.push(`${tag}/${c.testFile.path} base=${said.base[i]}`);
    });
  }
  say('HEAD TAKES WRONG',seen);
}

async function fuzz(){
  let s=Number(SEED)>>>0;
  const rnd=()=>{s=(s+0x6d2b79f5)>>>0;let t=s;t=Math.imul(t^t>>>15,t|1);t^=t+Math.imul(t^t>>>7,t|61);return((t^t>>>14)>>>0)/4294967296};
  const pick=<T,>(a:T[]):T=>a[Math.floor(rnd()*a.length)]!;
  type Via=[string,'src'|'ws'|'inst',(n:string,deep:boolean)=>string];
  const rel:Via=['relative','src',(n,deep)=>(deep?'../src/':'./src/')+n];
  const direct:Via[]=[rel,['linked','ws',n=>'ws/'+n],['installed','inst',n=>'inst/'+n]];
  const sets:[string,Via[]][]=[
    [`{'@':r+'/src','~':r+'/src/','@s/kit':r+'/packages/ws',own:r+'/node_modules/ws',lib:r+'/node_modules/inst',name:'ws',other:'inst'}`,[
      ['obj @','src',n=>'@/'+n],['obj ~','src',n=>'~/'+n],['obj @s/kit','ws',n=>'@s/kit/'+n],['obj own>link','ws',n=>'own/'+n],['obj lib>inst','inst',n=>'lib/'+n],['obj name>ws','ws',n=>'name/'+n],['obj other>inst','inst',n=>'other/'+n]]],
    [`[{find:'@lib/part',replacement:r+'/src'},{find:/^part-(.+)$/,replacement:r+'/src/$1'},{find:/^@r\\/(.*)$/,replacement:r+'/src/$1'},{find:/^~\\//,replacement:r+'/src/'},{find:/^own-(.*)$/,replacement:r+'/node_modules/ws/$1'},{find:/^in-(.*)$/,replacement:r+'/node_modules/inst/$1'}]`,[
      ['arr @lib/part','src',n=>'@lib/part/'+n],['re part-','src',n=>'part-'+n],['re @r/','src',n=>'@r/'+n],['re ~/','src',n=>'~/'+n],['re own->link','ws',n=>'own-'+n],['re in->inst','inst',n=>'in-'+n]]],
    [`[{find:'@',replacement:r+'/src'},{find:/^@r\\/(.*)$/,replacement:r+'/src/$1'},{find:/^own\\//,replacement:r+'/node_modules/ws/'}]`,[
      ['str @','src',n=>'@/'+n],['re @r/','src',n=>'@r/'+n],['re own/','ws',n=>'own/'+n]]],
    [`[{find:/^(?:kit|set)\\+(.*)$/,replacement:r+'/packages/ws/$1'},{find:/zz\\/(.*)$/,replacement:r+'/src/$1'}]`,[
      ['re group','ws',n=>'kit+'+n],['re loose','src',n=>'zz/'+n]]],
  ];
  const DIR={src:'src/',ws:'packages/ws/',inst:''};
  const table:Record<string,Record<string,number>>={};const total:any={head:{},base:{},planted:{}};let differ=0,shown:any={head:0,base:0,planted:0},disagree=0;
  const until=Date.now()+Number(process.env.SECONDS_)*1000;let round=0;
  for(;round<sets.length*4&&Date.now()<until;round++){
    const [alias,vias]=sets[round%sets.length]!;
    const files:Files={'packages/ws/package.json':'{"name":"ws"}','packages/ws/here.ts':ONE,'src/here.ts':ONE},change:Files={},inst:Files={'inst/package.json':'{"name":"inst","type":"module"}'};
    const what:Record<string,[string,string,string]>={};
    for(let i=0;i<90;i++){
      const via=pick([...vias,...vias,...direct]),n=`f${round}x${i}`,where=via[1],deep=rnd()<.4;
      const base=DIR[where]+n,extra=pick(['','','','.js','.js','.mjs','.jsx','.js.jsx','.cjs','.ts','.mod.js']);
      const tails=['.ts','.js','.tsx','.jsx','.mjs'],tail=pick(tails);
      // One that answers the import in the first tree.
      const twin=/\.js$/.test(extra)&&rnd()<.4?extra.replace(/\.js$/,'.ts'):null;
      const has=twin??(extra&&rnd()<.4?extra:extra+tail);
      const other=pick([extra.replace(/\.[cm]?jsx?$/,'')+pick(['.ts','.tsx','.mts','.cts','.js']),extra+pick(tails),extra||'.js',extra+'/index.ts']);
      let how=where==='inst'?pick(['same','nowhere']):pick(['same','nowhere','new','new','new','shadow','shadow','deleted','edited','folder','case']);
      if(where==='inst'){if(how==='same')inst['inst/'+n+(extra||'.js')]=ONE}
      else if(how==='same')files[base+has]=ONE;
      else if(how==='new')change[base+other]=TWO;
      else if(how==='shadow'){files[base+has]=ONE;if(other!==has&&!(has.startsWith(other+'/')||other.startsWith(has+'/')))change[base+other]=TWO;else how='same'}
      else if(how==='deleted'){files[base+has]=ONE;change[base+has]=null}
      else if(how==='edited'){files[base+has]=ONE;change[base+has]=TWO}
      else if(how==='folder'){files[base+'/index.ts']=ONE;change[base+pick(['.ts','.js','/index.js','/index.mjs'])]=TWO}
      else if(how==='case')change[DIR[where]+n.toUpperCase()+other]=TWO;
      const spec=via[2](n+(how==='folder'?'':extra),deep);
      const code=how==='same'&&rnd()<.5?`import ${JSON.stringify(spec)};`:`import(${JSON.stringify(spec)}).catch(()=>0);`;
      const t=`c${String(i).padStart(3,'0')}.test.ts`;what[t]=[via[0],how,spec];
      if(deep){files[`mid/m${i}.ts`]=code;files[t]=`import {it} from 'vitest';import './mid/m${i}.ts';it('ok',()=>{});`}
      else files[t]=`import {it} from 'vitest';${code}it('ok',()=>{});`;
    }
    const data=await trees('r'+round,files,change,cfg(alias),['ws'],inst);
    const said:any={head:judge(data,'head'),base:judge(data,'base'),planted:judge(data,'head',true)};
    data[0]!.closures.forEach((c,i)=>{
      const d=data[1]!.closures[i]!,[via,how,spec]=what[c.testFile.path]!,other=flat(c)!==flat(d);
      if(other)differ++;
      const row=table[`${via} | ${how}`]??={};row[said.head[i]]=(row[said.head[i]]??0)+1;
      for(const k of ['head','base','planted']){
        const code=said[k][i];total[k][code]=(total[k][code]??0)+1;
        if('TW'.includes(code)&&(code==='W')!==(other||!!d.ownWalk))disagree++;
        if(code==='W'&&shown[k]++<(k==='head'?8:3))say('WRONG',k,via,how,spec,`base=${said.base[i]} head=${said.head[i]}`,brief(c),'->',brief(d));
      }
    });
    say('round',round,'of seed',SEED,total,'differ',differ,'disagree',disagree);
  }
  for(const k of Object.keys(table).sort())say('ROW',k,table[k]);
  say('SEED DONE',SEED,'rounds',round,total,'pairs that differ',differ,'disagree',disagree);
  if(total.head.W||disagree||!total.base.W||!total.planted.W||!total.head.T)throw Error('see the rows');
}

async function counts(){
  // A usual project: 300 tests, `@` to src, all found, one installed package; then with an alias to that package.
  for(const [tag,alias] of [['plain-at',`{'@':r+'/src'}`],['at-and-installed',`{'@':r+'/src',inst:r+'/node_modules/inst'}`]] as const){
    const files:Files={};
    for(let i=0;i<300;i++){
      files[`src/m${i}.ts`]=(i>3?`import '@/m${i>>1}';`:'')+(i%3?'':`import 'inst';`)+`export const v=${i};`;
      files[`test/t${i}.test.ts`]=`import {it} from 'vitest';import '@/m${i}';it('ok',()=>{});`;
    }
    for(let i=0;i<5;i++)files[`test/z${i}.test.ts`]=lazy('@/later'+i);
    const data=await trees(tag,files,{},cfg(alias),[],{'inst/package.json':'{"name":"inst","type":"module","main":"index.js"}','inst/index.js':ONE});
    const n=(s:string)=>[...s].reduce((o:any,c)=>(o[c]=(o[c]??0)+1,o),{});
    say('COUNT',tag,'lists',data[0]!.closures.length,'base',n(judge(data,'base')),'head',n(judge(data,'head')));
  }
  const [a,b]=[join(tmp,'one'),join(tmp,'two')];
  for(const root of [a,b]){git(process.cwd(),'worktree','add','-q','--detach',root,PIN);execFileSync('cp',['-al','node_modules',root+'/']);say('repo',git(root,'rev-parse','HEAD'))}
  const ad=await open(a),bd=await open(b);
  try{
    const sort=async(d:any)=>[...await d.testFiles()].sort((f:any,g:any)=>JSON.stringify(f)<JSON.stringify(g)?-1:1);
    const files=await sort(ad),others=await sort(bd);
    if(!files.length||JSON.stringify(files)!==JSON.stringify(others))throw Error('test sets');
    const left=await ad.environment(),right=await bd.environment();
    say('listed',files.length);
    const n:any={base:{},head:{}};const lost:string[]=[];
    for(let i=0;i<files.length;i+=100){
      const closures=await Promise.all(files.slice(i,i+100).map((f:any)=>ad.closure(f)));
      const data=[{root:a,environments:left,closures},{root:b,environments:right,closures:[]}];
      const said:any={base:judge(data,'base'),head:judge(data,'head')};
      for(const k of ['base','head'])for(const c of said[k])n[k][c]=(n[k][c]??0)+1;
      closures.forEach((c:any,j:number)=>{if(said.head[j]!=='C'&&lost.length<12)lost.push(`${c.testFile.path} base=${said.base[j]} head=${said.head[j]} own=${!!c.ownWalk}`)});
    }
    say('COUNT own repository',files.length,n,'not shared',lost);
  }finally{await ad.close();await bd.close()}
}
it('audit',{timeout:900000},async()=>{
  say('mode',AUDIT_MODE,SEED??'-','N not stored; R refused; T taken, right; W taken, wrong; C taken, not compared; U no tree');
  await ({pairs,fuzz,counts} as any)[AUDIT_MODE]();
  say('complete',AUDIT_MODE);
});
