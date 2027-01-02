// node remote.mjs <runner: node|vitest> <planning: local|remote> <note: asis|late|none> <to: pass|fail> <change: edit|branch|new> [tag]
// A machine that sleeps when the daemon starts. Waits by test, source, folder and two names must wake it.
import {Project,seed,wait,exists,link,join,A,B,S} from './kit.mjs';
const [runner,planning,note,to,change,tag='0']=process.argv.slice(2);
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
const bad=to==='fail';
async function one(arm){
 const p=new Project('remote');p.arm=arm;let verdict='?',times='';
 const node=runner==='node',a=node?'test/a.test.mjs':A,s=node?'src/price.mjs':S;
 try{
  if(node){
   p.put('package.json','{"name":"p","private":true,"type":"module"}');p.put('.gitignore','node_modules/\n');
   p.put('squeal.config.json',JSON.stringify({nodeTest:[{name:'app',include:['test/**/*.test.mjs']}],baseline:{onStart:'lookup-only'},coverage:{enabled:false},complexity:{enabled:false},lint:{enabled:false},stop:{waitMs:0}}));
   p.put('src/good.mjs','export const n=1;\n');p.put('src/bad.mjs','export const n=2;\n');p.put(s,"export {n} from './good.mjs';\n");
   p.put(a,"import test from 'node:test';import {n} from '../src/price.mjs';test('price',()=>{if(n!==1)throw Error('price '+n)});\n");
   for(let i=0;i<5;i++)p.put(`test/m${i}.test.mjs`,"import test from 'node:test';import {n} from '../src/good.mjs';test('m',()=>{if(n!==1)throw Error('m')});\n");
   p.git('init','-qb','main');
  }else{seed(p,{fillers:5});p.install();link('../main/node_modules',join(p.home,'node_modules'))}
  p.git('add','-A');p.git('commit','-qm','start','--allow-empty');
  p.remote(planning,node?'node-test':'vitest');
  p.cli('start');const first=await p.ask([a]);if(first.code!==0)throw Error('first '+first.code+' '+first.err);const all=p.cli('run','--all','--wait','60000');if(all.code!==0)throw Error('first run '+all.code);
  await wait(node?1000:3500);p.cli('stop');const asked=p.asked();
  const ext=node?'.mjs':'';const go=()=>p.put(s,`export {n} from './${bad?'bad':'good'}${ext}';// moved\n`);
  if(change==='edit')go();
  if(change==='branch'){p.git('checkout','-qb','other');go();p.git('add','-A');p.git('commit','-qm','other')}
  if(change==='new'){p.put(a,node?`import test from 'node:test';import {n} from '../src/${bad?'bad':'good'}.mjs';test('price',()=>{if(n!==1)throw Error('price '+n)});//n\n`:`import {test,expect} from 'vitest';\nimport {n} from '../src/${bad?'bad':'good'}';\ntest('price',()=>expect(n).toBe(1));//n\n`);p.git('add','-A');p.git('commit','-qm','other')}
  p.cli('start');let row=null;
  if(note==='late'){const db=p.db(),end=Date.now()+6000;while(Date.now()<end&&!row){row=db.prepare("SELECT key,value FROM meta WHERE substr(key,1,15)='remote-summary:'").get()??null;if(!row)await wait(20)}if(row){p.say('  note: '+row.value.slice(0,80));if(/dormant/.test(row.value))db.prepare('DELETE FROM meta WHERE key=?').run(row.key);else p.say('  note was not dormant')}db.close()}
  const src=change==='new'?`src/${bad?'bad':'good'}${node?'.mjs':'.ts'}`:s;
  const forms=[[a],[src],['test'],[a,src],[]],asks=forms.map(f=>p.ask(f,25000));
  if(row){await wait(1100);const db=p.db();db.prepare('INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)').run(row.key,row.value);db.close()}
  const got=await Promise.all(asks),end=await p.ask([a],25000),woke=p.asked()-asked;
  const wrong=[];for(const g of got)if(g.names.length&&g.code!==(bad?1:0))wrong.push(`${g.code===0?'WRONG PASS':g.code===1?'WRONG FAIL':'no answer'} ${g.names.join('+')} exit ${g.code} ${g.outcome} ${g.err}`);
  if(end.code!==(bad?1:0))wrong.push('last exit '+end.code);if(!woke)wrong.push('never asked the machine');
  times=got.map(g=>`${g.names.join('+')||'all'}=${g.ms}/${g.code}${g.open?'/open'+g.open:''}`).join(' ')+' ssh '+woke;
  verdict=wrong.length?'WRONG: '+wrong.join('; '):'right';
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,400)}
 finally{p.end();console.log(`== ${arm} v${process.env.V??5} remote ${runner} plans ${planning} note ${note} ${change} >${to} #${tag}: ${verdict} | ${times}`);console.log(p.out.join('\n'));console.log(p.logs().map(x=>'    log: '+x).join('\n'))}
}
for(const arm of arms)await one(arm);
