// node scene.mjs <kind> <from: pass|fail> <to: pass|fail> <how: stop|kill|update|live> <extra: none|second|other|setup|edit> [tag]
// Prints one line `== ...` for each arm, and details. Both arms on one machine, in turn.
import {Project,seed,wait,exists,rm,mv,link,mkdir,write,join,A,B,S,ROUTE} from './kit.mjs';
const [kind,from,to,how,extra='none',tag='0']=process.argv.slice(2);
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
const bad=to==='fail';
const K={
 // what the list of price.ts names; `target` is a source that the new list has and the old has not
 edit:p=>{const go=x=>p.put(S,`export {n} from './${x}';\n`);if(from==='fail')go('bad');return{change:()=>go(bad?'bad':'good'),target:bad?'src/bad.ts':'src/good.ts'}},
 test:p=>{const go=x=>p.put(A,`import {test,expect} from 'vitest';\nimport {n} from '../src/${x}';\ntest('price',()=>expect(n).toBe(globalThis.unit));\n`);if(from==='fail')go('bad');return{change:()=>go(bad?'bad':'good'),target:bad?'src/bad.ts':'src/good.ts',source:bad?'src/bad.ts':'src/good.ts'}},
 branch:p=>{if(from==='fail')p.put(S,"export {n} from './bad';\n");return{change(){p.git('checkout','-qb','other'+(p.nb=(p.nb??0)+1));p.put(S,`export {n} from './deep/${bad?'bad':'good'}';\n`);p.put(`src/deep/${bad?'bad':'good'}.ts`,`export const n=${bad?2:1};\n`);p.git('add','-A');p.git('commit','-qm','other');p.git('checkout','-q','-');p.git('checkout','-q','-')},target:`src/deep/${bad?'bad':'good'}.ts`}},
 shadow:p=>{if(from==='fail')p.put('src/list.js','export const n=2;\n');return{change(){if(from==='fail')rm(p.at('src/list.js'));else p.put('src/list.js',`export const n=${bad?2:1};\n`)},hidden:true}},
 package:p=>{const use=v=>{const r=p.run('pnpm',['add','--prefer-offline','-D',`./vendor/rates-${v}.0.0.tgz`]);if(r.code)throw Error('pnpm add '+r.out+r.err)};p.put(S,"import {rate} from 'rates';\nexport const n=rate;\n");p.later=()=>{if(from==='fail')use(2)};return{change:()=>use(bad?2:from==='fail'?1:3)}},
 linked:p=>{p.put(S,"export {n} from 'own';\n");p.put('pack/one/package.json','{"name":"own","type":"module","main":"./index.ts"}');p.put('pack/one/index.ts',`export const n=${from==='fail'?2:1};\n`);p.put('pack/one/next.ts',`export const n=${bad?2:1};\n`);p.later=()=>{mkdir(p.at('node_modules'),{recursive:true});link('../pack/one',p.at('node_modules/own'))};return{change:()=>p.put('pack/one/package.json','{"name":"own","type":"module","main":"./next.ts"}'),target:'pack/one/next.ts'}},
 route:p=>{p.put('vitest.config.mjs',`${ROUTE.head}export default {${ROUTE.top}test:{include:['test/**/*.test.ts'],setupFiles:['./test/setup.ts'],maxWorkers:2}};\n`);p.put('src/two.ts','export const one=2;\n');write(join(p.home,'route'),from==='fail'?'bad':'base');return{change:()=>write(join(p.home,'route'),bad?'bad':'other'),hidden:true}},
 setupfile:p=>{const go=x=>p.put('test/setup.ts',`globalThis.unit=${x};\n`);if(from==='fail')go(2);return{change:()=>go(bad?2:'1;//'),source:'test/setup.ts',every:true}},
};
async function one(arm){
 const p=new Project(`${kind}-${from}-${to}-${how}-${extra}-${tag}`);p.arm=arm;let verdict='?',times='';
 try{
  const old=how==='update'?(process.env.OLD||'older'):arm;
  const k=(seed(p,{slow:extra==='setup'?700:0}),K[kind](p));p.git('add','-A');p.git('commit','-qm','start','--allow-empty');
  p.install();p.later?.();
  // The older program of the base stands for the last release before, for both arms.
  p.arm=old;
  const first=p.cli('run','--all','--wait','60000');if(first.code!==(from==='fail'?1:0))throw Error('first run '+first.code);
  await p.marked();
  let other=null;
  if(extra==='second'||extra==='other'){p.git('worktree','add','-q','--detach',p.dir+'/two');other=p.dir+'/two';p.cwd=other;p.install();p.later?.();const r=p.cli('run','--all','--wait','60000');await wait(1500);p.cwd=p.main}
  if(how==='stop'){p.cli('stop');k.change()}
  else if(how==='kill'){p.say('  killed '+p.kill());k.change()}
  else if(how==='update'){p.cli('stop');if(other){p.cwd=other;p.cli('stop');p.cwd=p.main}k.change()}
  else if(how==='early'){p.cli('stop');p.cli('start');await wait((+tag*137)%1700);p.say('  killed '+p.kill());k.change()}
  else if(how==='remake'||how==='move'){const t=p.dir+'/wt';p.git('worktree','add','-q','--detach',t);p.cwd=t;p.install();p.later?.();p.cli('run','--all','--wait','60000');await wait(1500);p.cli('stop');p.cwd=p.main;if(how==='move'){p.git('worktree','move',t,p.dir+'/wt2');p.cwd=p.dir+'/wt2'}else{p.git('worktree','remove','--force',t);p.git('worktree','add','-q','--detach',t);p.cwd=t;p.install();p.later?.()}k.change()}
  p.arm=arm;
  if(how==='live'){k.change();await wait(900);p.cli('stop')}
  if(extra==='second'){p.cwd=other;k.change();p.cwd=p.main}
  p.cli('start');
  const src=k.source??S;
  const forms=extra==='solo'?[[src]]:extra==='solodir'?[['test']]:[[A],[src],['test'],[A,src],...(k.target&&k.target!==src?[[k.target]]:[]),[]];
  const asks=forms.map(f=>p.ask(f));
  let more=[];
  const crowd=extra==='crowd'?[...Array(10).keys()].map(i=>p.ask([`test/more/m${i}.test.ts`])):[];
  if(extra==='second'){p.cwd=other;more.push(p.go(['run','tests',A,'--wait','40000']).then(r=>p.say(`  second worktree runs it: exit ${r.code} ${r.ms} ms`)));p.cwd=p.main}
  if(extra==='other'){p.cwd=other;more.push(p.go(['run','--all','--wait','40000']).then(r=>{p.say(`  second worktree, unchanged: exit ${r.code} ${r.ms} ms`);if(r.code!==(from==='fail'?1:0))verdict='SECOND '+r.code}));p.cwd=p.main}
  let late=null;
  if(extra==='setup'){await wait(900+200*(+tag%5));p.put('test/setup.ts','globalThis.unit=3;\n');late=[p.ask([A]),p.ask([B]),p.ask(['test']),p.ask(['test/setup.ts'])]}
  if(extra==='edit'){await wait(150*(1+ +tag%6));p.put('src/good.ts',"import {one} from './core';\nexport const n=one;// good, edited\n")}
  const got=await Promise.all(asks);await Promise.all(more);const lates=late?await Promise.all(late):[];
  const quick=await Promise.all(crowd);
  const end=await p.ask([A]),whole=p.cli('run','--all','--wait','60000'),state=await p.ask([]);
  const hand=p.byHand(),red=hand.red.includes(A),wrong=[];
  const expect=extra==='setup'?null:bad?1:0;
  if(extra==='setup'){if(!hand.red.length)wrong.push('SCENE: setup edit breaks nothing');for(const a of lates)if(a.code!==1&&a.names[0]!=='test/setup.ts')wrong.push(`after setup edit ${a.names} exit ${a.code}`)}
  else if(red!==bad)wrong.push('SCENE: by hand '+JSON.stringify(hand));
  for(const a of got){const name=a.names.join('+')||'all';if(!a.names.length){if(a.code!==0)wrong.push(`pathless exit ${a.code}`);if(a.open>0&&a.complete!==false)wrong.push('pathless calls itself complete with open lists');continue}
   if(extra==='setup')continue;
   const named=a.names.includes('test')||a.names.includes(A)||a.names.length;
   if(a.code!==expect&&!(a.names[0]==='test/setup.ts'&&a.code===3&&a.names.length===1))wrong.push(`${a.code===0?'WRONG PASS':a.code===1?'WRONG FAIL':'no answer'} ${name} exit ${a.code}${a.complete===false?' (says partial)':''}`);
   if(a.code===0&&!Object.keys(a.files).length)wrong.push(name+' passes without a file');
   if(a.code!==3&&(a.names.includes(A)||a.names.includes('test')||a.names.includes(src))&&a.files[A]===undefined&&Object.keys(a.files).length<20)wrong.push(name+' does not name '+A)}
  for(const a of quick)if(a.code!==(hand.red.includes(a.names[0])?1:0))wrong.push(`crowd ${a.names} exit ${a.code}`);
  if(end.code!==(hand.red.includes(A)?1:0))wrong.push('last ask exit '+end.code);if(whole.code!==(hand.code?1:0))wrong.push(`run --all exit ${whole.code}, by hand ${hand.code}`);
  const said=[...new Set((state.v.knownFailures??[]).filter(f=>f.validity==='current').map(f=>f.check?.testPath))].sort();
  if(String(said)!==String(hand.red))wrong.push(`status says ${said}, by hand ${hand.red}`);
  if(state.open)wrong.push('lists still open at the end '+state.open);
  times=got.map(a=>`${a.names.join('+')||'all'}=${a.ms}/${a.code}${a.open?'/open'+a.open:''}`).join(' ')+(lates.length?' late '+lates.map(a=>`${a.names}=${a.ms}/${a.code}`).join(' '):'');
  if(quick.length)times+=' crowd max '+Math.max(...quick.map(a=>a.ms));
  verdict=(verdict==='?'?'':verdict+' ')+(wrong.length?'WRONG: '+wrong.join('; '):'right');
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,400)}
 finally{const left=p.end();console.log(`== ${arm} v${process.env.V??5} ${kind} ${from}>${to} ${how} ${extra} #${tag}: ${verdict} | ${times}`);console.log(p.out.join('\n'));console.log(p.logs().map(x=>'    log: '+x).join('\n'));if(left>0)console.log('    left '+left)}
}
for(const arm of arms)await one(arm);
