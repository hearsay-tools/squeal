// node import.mjs <route|edit|fresh> <pass|fail> [tag]: results of another clone arrive while the lists are still open after a start.
import {Project,seed,wait,write,join,mkdir,A,B,S,ROUTE} from './kit.mjs';
const [kind,to,tag='0']=process.argv.slice(2);const bad=to==='fail';
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
async function one(arm){
 const p=new Project('import');p.arm=arm;let verdict='?',times='';
 try{
  seed(p,{fillers:12,config:kind==='route'?ROUTE:{}});write(join(p.home,'route'),'base');p.put('src/two.ts','export const one=2;\n');p.git('add','-A');p.git('commit','-qm','start','--allow-empty');p.install();
  const r0=p.cli('run','--all','--wait','60000');if(r0.code)throw Error('first '+r0.code);await p.marked();p.cli('stop');
  const edit=()=>p.put(S,`export {n} from './${bad?'bad':'good'}';\n`);
  if(kind!=='route')edit();
  // The other clone has the same files and its own store.
  const q=p.dir+'/other',main=p.cwd;p.run('cp',['-R',main,q]);p.cwd=q;p.run('mv',[q+'/.git/squeal',p.dir+'/away']);if(kind!=='route')edit();
  const r1=p.cli('run','--all','--wait','60000');const ex=p.cli('export','--out',p.dir+'/results');p.cli('stop');p.cwd=main;
  if(ex.code)throw Error('export '+ex.err);
  if(kind==='route')write(join(p.home,'route'),bad?'bad':'other');
  await p.hook('session-start','s1',{source:'startup'});
  p.cli('start');
  const forms=[[A],[S],['test'],[A,S],[]],early=forms.map(f=>p.ask(f));
  const im=p.go(['import',p.dir+'/results']).then(r=>{p.say(`  import exit ${r.code} ${r.ms} ms: ${(r.out+r.err).trim().replaceAll('\n',' | ').slice(0,400)}`);return r});
  await wait(200);const mid=forms.slice(0,3).map(f=>p.ask(f));const i=await im;const plain=await p.go(['status','--json']);const late=forms.slice(0,4).map(f=>p.ask(f));
  const got=[...await Promise.all(early),...await Promise.all(mid),...await Promise.all(late)];
  let told=0;for(let k=0;k<4;k++){const h=await p.hook('post-tool-batch','s1',{tool_calls:[{tool_name:'Read',tool_use_id:'t'+k,tool_input:{file_path:p.at('x')}}]});told+=(h.text.match(/FAIL {2}[^|]*?price/g)??[]).length;if(h.ms>1800)p.say('  SLOW '+h.ms);await wait(200)}
  const all=p.cli('run','--all','--wait','60000'),end=await p.ask([A]),hand=p.byHand(),wrong=[];
  if(i.code)wrong.push('import exit '+i.code);
  for(const g of got)if(g.names.length&&g.code!==(bad?1:0))wrong.push(`${g.code===0?'WRONG PASS':g.code===1?'WRONG FAIL':'no answer'} ${g.names.join('+')} exit ${g.code} ${g.outcome}`);
  if(end.code!==(bad?1:0)||all.code!==(bad?1:0))wrong.push(`end ${end.code} all ${all.code}`);if((hand.code?1:0)!==(bad?1:0))wrong.push('SCENE '+hand.red);
  if(bad&&told!==1)wrong.push('told '+told+' times');
  times=got.map(g=>`${g.names.join('+')||'all'}=${g.ms}/${g.code}${g.open?'/open'+g.open:''}`).join(' ')+` import ${i.ms}`;
  verdict=wrong.length?'WRONG: '+wrong.join('; '):'right';
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,500)}
 finally{p.end();console.log(`== ${arm} v${process.env.V??5} import ${kind} >${to} #${tag}: ${verdict} | ${times}`);console.log(p.out.join('\n'));console.log(p.logs().map(x=>'    log: '+x).join('\n'))}
}
for(const arm of arms)await one(arm);
