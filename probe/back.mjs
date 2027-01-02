// node back.mjs <fillers> <leave: stop|live> <begin: pass|fail> [tag]: from the beta back to stable 0.1.812, and to the beta again.
import {Project,seed,wait,A,S} from './kit.mjs';
const [fillers,leave,begin,tag='0']=process.argv.slice(2);
const arms=(+tag%2?['head','base']:['base','head']).filter(a=>!process.env.ONLY||process.env.ONLY===a);
for(const arm of arms){
 const p=new Project('back'),wrong=[],ms=[];let verdict='?',bad=begin==='fail';p.arm=arm;
 const set=b=>{bad=b;p.put(S,`export {n} from './${b?'bad':'good'}';\n// ${Math.random()}\n`)};
 const look=async(step,named=true)=>{
  const a=named?await p.ask([A]):null;if(a&&a.code!==(bad?1:0))wrong.push(`${step}: named exit ${a.code}, want ${bad?1:0}`);
  const r=p.cli('run','--all','--wait','90000');if(r.code!==(bad?1:0))wrong.push(`${step}: run --all exit ${r.code}, want ${bad?1:0}`);
  const s=p.cli('status');const n=(s.out.match(/known failures (\d+)/)??[])[1];ms.push(`${step}=${a?.ms??'-'}/${r.ms}`);
  const hand=p.byHand();if((hand.code!==0)!==bad)wrong.push(`${step}: SCENE by hand ${hand.code}`);void n};
 const hooks=async(step,s)=>{const got=[];for(const[e,x]of[['session-start',{source:'startup'}],['user-prompt-submit',{prompt:'go'}]])got.push(await p.hook(e,s,x));
  for(let i=0;i<3;i++){got.push(await p.hook('post-tool-batch',s,{tool_calls:[{tool_name:'Read',tool_use_id:'t'+i,tool_input:{file_path:p.at('README')}}]}));await wait(200)}
  got.push(await p.hook('stop',s,{stop_hook_active:false}));
  const text=got.map(h=>h.text).join(' ');const told=/FAIL|fail/.test(text)&&/price/.test(text);
  if(got.some(h=>h.code!==0))wrong.push(`${step}: hook codes ${got.map(h=>h.code)}`);if(got.some(h=>h.ms>1800))wrong.push(`${step}: hook slow ${got.map(h=>h.ms)}`);
  if(told!==bad)wrong.push(`${step}: hooks told a failure ${told}, want ${bad}`);p.say(`  hooks ${step}: ${got.map(h=>h.event+' '+h.ms).join(', ')} | ${text.replaceAll('\\n',' | ').slice(0,500)}`)};
 try{
  seed(p,{fillers:+fillers});set(bad);p.git('add','-A');p.git('commit','-qm','start');p.install();
  await look('beta',false);await p.marked();await hooks('beta','one');
  // Back to stable, with an edit made while nothing or the beta still runs.
  if(leave==='stop')p.cli('stop');
  set(!bad);p.arm='stable';p.cli('stop');p.cli('start');await look('stable');await hooks('stable','two');
  set(!bad);await wait(300);await look('stable edit');
  // And the beta again.
  p.cli('stop');set(!bad);p.arm=arm;p.cli('start');await look('beta again');await hooks('beta again','three');
  set(!bad);await wait(300);await look('beta edit');
  verdict=wrong.length?'WRONG: '+wrong.join('; '):'right';
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,400)}
 finally{const left=p.end();console.log(`== ${arm} v${process.env.V??5} back ${fillers} ${leave} from ${begin} #${tag}: ${verdict} | ${ms.join(' ')}`);console.log(p.out.join('\n'));if(left>0)console.log('    left '+left)}
}
