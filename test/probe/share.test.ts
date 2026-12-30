import {execFileSync} from 'node:child_process';
import {existsSync, mkdirSync, mkdtempSync, realpathSync, renameSync, symlinkSync, writeFileSync, appendFileSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {it} from 'vitest';
import {WorktreePaths} from '../../src/core/fs/worktree-paths.js';
import {VitestAdapter} from '../../src/runners/vitest/adapter.js';
import {loadVitest} from '../../src/runners/vitest/load.js';
const {AUDIT_MODE, SEED, OUT}=process.env; const TMPDIR=dirname(OUT); process.env.TMPDIR=TMPDIR;
const say=(...data)=>appendFileSync(OUT, data.map(d=>typeof d==='string'?d:JSON.stringify(d)).join(' ')+'\n');
const tmp=realpathSync(mkdtempSync(join(TMPDIR,'walk-')));
const git=(cwd,...args)=>execFileSync('git',args,{cwd,encoding:'utf8'}).trim();
const put=(root,p,content)=>{const path=join(root,p);mkdirSync(dirname(path),{recursive:true});writeFileSync(path,content)};
function judge(pair,side,plant=false){
  const output=execFileSync(join(TMPDIR,side),['audit_pair','--ignored','--nocapture'],{input:JSON.stringify(pair)+'\n',encoding:'utf8',env:{...process.env,PLANT:plant?'yes':'no'}});
  const codes=output.match(/JUDGED ([NRTWCU]+)/)?.[1];
  if(!codes||codes.length!==pair[0].closures.length) throw Error(output);
  return codes;
}
async function open(root){return new VitestAdapter(new WorktreePaths(root),await loadVitest(root),()=>{});}
async function read(root,env){
  process.env.WALK_DIR=env;
  const ad=await open(root);
  try {
    const files=[...await ad.testFiles()].sort((x,y)=>x.path.localeCompare(y.path));
    const closures=await Promise.all(files.map(f=>ad.closure(f)));
    return {root,closures,environments:await ad.environment()};
  }finally{await ad.close()}
}
let prev=[];
const config=(resolve='{}')=>`export default {resolve:${resolve},test:{include:['*.test.ts'],cache:false}}`;
const source='export default 1;'; const changed='export default 2;';
const test=(spec)=>`import {it} from 'vitest';import(${JSON.stringify(spec)}).catch(()=>0);it('ok',()=>{});`;
async function pair(tag,files,add,resolve,link=false){
  const a=join(tmp,tag+'-a'),b=join(tmp,tag+'-b');
  mkdirSync(a);git(a,'init','-q');
  const contents={'src/here.ts':source,'package.json':'{"type":"module"}', '.gitignore':'node_modules/\n','vitest.config.mjs':config(resolve),'control.test.ts':test('./constant'),'constant.ts':source,...files};
  for(const [p,t] of Object.entries(contents))put(a,p,t);
  git(a,'add','.');git(a,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','walk');git(a,'worktree','add','-q','--detach',b,'HEAD');
  if(git(a,'rev-parse','HEAD')!==git(b,'rev-parse','HEAD'))throw Error('wrong pair');
  for(const [p,t] of Object.entries(add))put(b,p,t);
  for(const [i,r] of [a,b].entries()){
    const d=join(r,'node_modules');
    if(prev[i])renameSync(join(prev[i],'node_modules'),d);
    else {mkdirSync(d);for(const n of ['.pnpm','vitest','vite','@vitest'])if(existsSync('node_modules/'+n))execFileSync('cp',['-al','node_modules/'+n,d+'/']);}
    if(link)symlinkSync('../packages/'+tag,join(d,tag));
  }
  prev=[a,b];
  if(tag==='ignored')say('ignored by git:',git(b,'check-ignore','src/gone.ts'));
  const left=await read(a,'src'), right=await read(b,'alt');
  if(!left.closures.length || JSON.stringify(left.closures.map(c=>c.testFile))!==JSON.stringify(right.closures.map(c=>c.testFile)))throw Error('not paired');
  return [left,right];
}
function show(tag,readings,base,head,i){
  const [a,b]=readings.map(r=>r.closures[i]);
  const detail=c=>({paths:c.paths.filter(p=>!p.includes('__snapshots__')).slice(0,20),bare:c.packages?.imports.map(p=>p.name),own:c.ownWalk});
  say(tag,a.testFile.path,`base=${base[i]} head=${head[i]}`,detail(a),'->',detail(b));
}
async function check(tag,files,add,resolve,link=false){
  const data=await pair(tag,files,add,resolve,link);
  const base=judge(data,'base'), head=judge(data,'head');
  say('PAIR',tag,'settings',data.map(r=>r.environments.map(e=>!!e.walks)));
  for(let i=0;i<head.length;i++){
    show(tag,data,base,head,i);
    if(head[i]==='W')throw Error('wrong list '+tag);
    if(AUDIT_MODE==='known'){
      const control=data[0].closures[i].testFile.path==='control.test.ts';
      if(control?(head[i]!=='T'||base[i]!=='T'):(base[i]!=='W'||!['N','R'].includes(head[i])))throw Error('not discriminating: '+tag);
    }
  }
}
async function known(){
  await check('reported',{'alias.test.ts':test('@/later'),'d.test.ts':test('./d.js'),'d.js.jsx':source,'double.test.ts':test('./b.js.jsx'),'b.js.jsx.js':source},{'src/later.ts':changed,'d.ts':changed,'b.js.tsx':changed},`{alias:{'@':import.meta.dirname+'/src'}}`);
}
async function shapes(){
  const paths=JSON.stringify({compilerOptions:{paths:{'opt/*':['./src/*']}}});
  const missing={'src/gone.ts':changed};
  const run=(tag,spec,resolve,files={},add=missing,link=false)=>check(tag,{'case.test.ts':test(spec),...files},add,resolve,link);
  await run('paths','opt/gone','{tsconfigPaths:true}',{'tsconfig.json':paths});
  await run('extends','opt/gone','{tsconfigPaths:true}',{'tsconfig.json':'{"extends":"./parent.json"}','parent.json':paths});
  await run('object','opt/gone',`{alias:{opt:import.meta.dirname+'/src'}}`);
  await run('array','@lib/part/gone',`{alias:[{find:'@lib/part',replacement:import.meta.dirname+'/src'}]}`);
  await run('regexp','opt-gone',`{alias:[{find:/^opt-(.*)$/,replacement:import.meta.dirname+'/src/$1'}]}`);
  await run('custom','opt/gone',`{alias:[{find:'opt',replacement:import.meta.dirname+'/src',customResolver:async function(id){return this.resolve(id)}}]}`);
  await run('imports','#gone','{}',{'package.json':'{"type":"module","imports":{"#gone":"./src/gone.ts"}}'});
  await run('conditions','conditions','{}',{'packages/conditions/package.json':'{"name":"conditions","exports":{".":{"import":"./entry.ts","default":"./alt.ts"}}}','packages/conditions/alt.ts':source},{'packages/conditions/entry.ts':changed},true);
  await run('linked','linked/gone','{}',{'packages/linked/package.json':'{"name":"linked"}'},{'packages/linked/gone.ts':changed},true);
  await run('index','./dir','{}',{'dir/index.ts':source},{'dir/index.js':changed});
  await run('manifest','./dir','{}',{'dir/index.ts':source,'dir/package.json':'{"main":"./main.js"}'},{'dir/main.js':changed});
  await run('env','opt/gone',`{alias:{opt:import.meta.dirname+'/'+process.env.WALK_DIR}}`,{'src/gone.ts':source,'alt/gone.ts':changed},{});
  await check('glob',{'case.test.ts':`import {it} from 'vitest';const all=import.meta.glob('./src/*.ts');it('ok',()=>{});`,'src/here.ts':source},missing);
  await run('ignored','./src/gone','{}',{'.gitignore':'node_modules/\nsrc/gone.ts\n'});
  await run('case','./src/Gone.js','{}',{'src/Gone.js.jsx':source},{'src/gone.ts':changed});
  await run('exact','./src/Gone.js','{}',{'src/Gone.js.jsx':source},{'src/Gone.ts':changed});
  await run('viaworkspace','opt/gone',`{alias:{opt:import.meta.dirname+'/node_modules/viaworkspace'}}`,{'packages/viaworkspace/package.json':'{"name":"viaworkspace"}'},{'packages/viaworkspace/gone.ts':changed},true);
}
async function fuzz(){
  let state=Number(SEED);
  function pick(a){state=(Math.imul(state,1664525)+1013904223)>>>0;return a[Math.floor(a.length*state/4294967296)]}
  const counts={N:0,R:0,T:0,W:0,U:0};let plants=0,different=0;
  for(let n=0;n<6;n++){
    const files={},add={};
    const resolve=`{alias:[{find:/^part-(.+)$/,replacement:import.meta.dirname+'/src/$1'},{find:'@',replacement:import.meta.dirname+'/src'}]}`;
    for(let i=0;i<120;i++){
      const p='src/file'+i, extra=pick(['.js','.mjs','.jsx','.cjs','','.js.jsx','.ts','.json','.mod.js','.js.js.jsx']);
      const tail=pick(['.ts','.js','.tsx','.jsx','.mjs']);
      const how=pick(['./src/','./src/','./src/','@/','part-']);
      let spec=how+'file'+i+extra;
      switch(pick([0,1,2,3,4,5,6,7,8])){
        case 0:case 1:files[p+extra+tail]=source;add[p+extra.replace(/\.[cm]?jsx?$/,'')+pick(['.ts','.tsx','.mts','.cts'])]=changed;break;
        case 2:files[p+extra+'/index.ts']=source;add[p+extra+tail]=changed;break;
        case 3:case 4:spec=pick(['@/','part-','./src/'])+'file'+i;add[p+tail]=changed;break;
        case 5:files[p+extra+tail]=source;add[p.toUpperCase()+tail]=changed;break;
        case 6:files[p+extra+tail]=source;add[p+extra+tail]=changed;break;
        case 7:files[p+extra+tail]=source;break;
        default:files[p+'/index.js']=source;spec=how+'file'+i;add[p+'/package.json']='{"main":"new.ts"}';add[p+'/new.ts']=changed;
      }
      files[`c${i}.test.ts`]=test(spec);
    }
    const data=await pair('random'+n,files,add,resolve);
    const base=judge(data,'base'),head=judge(data,'head'),planted=judge(data,'head',true);
    for(let i=0;i<head.length;i++){
      counts[head[i]]++;
      if(JSON.stringify(data[0].closures[i])!==JSON.stringify(data[1].closures[i]))different++;
      if(head[i]==='W'){show('WRONG',data,base,head,i);throw Error('wrong list')}
      if(planted[i]==='W'&&plants++<2)show('PLANTED',data,base,planted,i);
    }
    say('seed',SEED,'round',n,'cumulative',counts,'different',different,'plant caught',plants);
  }
  if(!plants||!different||!counts.T||counts.U)throw Error('weak comparison');
}
async function repo(){
  const a=join(tmp,'one'),b=join(tmp,'two');
  for(const root of [a,b]){
    git(process.cwd(),'worktree','add','-q','--detach',root,'f1720ce84258c574a6d055f3e557a10629d2ac62');
    execFileSync('cp',['-al','node_modules',root+'/']);
    say('repo',git(root,'rev-parse','HEAD'));
  }
  const ad=await open(a),bd=await open(b);
  try{
    const sort=async d=>[...await d.testFiles()].sort((f,g)=>JSON.stringify(f).localeCompare(JSON.stringify(g)));
    const files=await sort(ad),others=await sort(bd);
    if(!files.length || JSON.stringify(files)!==JSON.stringify(others))throw Error('test sets');
    const left=await ad.environment(), right=await bd.environment();
    say('listed',files.length,'settings',left.map(e=>!!e.walks),right.map(e=>!!e.walks));
    const totals={base:0,head:0};
    for(let i=0;i<files.length;i+=100){
      const closures=await Promise.all(files.slice(i,i+100).map(f=>ad.closure(f)));
      const data=[{root:a,environments:left,closures},{root:b,environments:right,closures:[]}];
      for(const side of ['base','head']){
        const codes=judge(data,side);
        if(codes.includes('U'))throw Error('no tree');
        totals[side]+=codes.split('C').length-1;
      }
      say('count',i+closures.length,totals);
    }
    if(!totals.base)throw Error('no baseline sharing');
  }finally{await ad.close();await bd.close()}
}
it('shared list audit',{timeout:450000},async()=>{
  say('audit',AUDIT_MODE,SEED??'-','N not stored; R rejected; T taken same; W taken wrong; U no tree; C taken count only');
  await ({known,shapes,fuzz,repo})[AUDIT_MODE]();
  say('complete',AUDIT_MODE);
});
