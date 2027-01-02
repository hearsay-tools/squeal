// node unheard.mjs <other|hung|fail|differs> [tag]: what a session hears once, when the first output had no reader (032-1232).
import {spawn} from 'node:child_process';
import {Project,seed,wait,A,S} from './kit.mjs';
const [kind,tag='0']=process.argv.slice(2);
for(const arm of (+tag%2?['head','base']:['base','head'])){
 const p=new Project('unheard'),wrong=[];p.arm=arm;let verdict='?';
 // The reader of the pipe is gone before the hook writes.
 const deaf=(e,s,x={})=>new Promise(done=>{const name={'session-start':'SessionStart','post-tool-batch':'PostToolBatch'}[e];
  const c=spawn('sh',['-c',`f=$(cat); { sleep 0.3; printf %s "$f" | "${p.bin()}" hook claude-code ${e}; } | :`],{cwd:p.cwd,env:p.env});c.stdin.end(JSON.stringify({session_id:s,cwd:p.cwd,hook_event_name:name,...x}));c.on('close',code=>{p.say(`  deaf ${s} ${e} exit ${code}`);done()})});
 const tool=()=>({tool_calls:[{tool_name:'Read',tool_use_id:'t'+Math.random(),tool_input:{file_path:p.at('README')}}]});
 const hear=async(e,s,x)=>{const h=await p.hook(e,s,x??(e==='session-start'?{source:'startup'}:tool()));p.say(`  ${s} ${e} ${h.ms} ms: ${h.text.replaceAll('\\n',' | ').slice(0,260)}`);return h};
 try{
  seed(p,{});p.git('add','-A');p.git('commit','-qm','start','--allow-empty');p.install();
  p.arm=kind==='other'?'older':arm;if(p.cli('run','--all','--wait','60000').code)throw Error('first');
  if(kind==='other')await hear('session-start','keeps');
  p.arm=arm;
  const says=kind==='other'?/daemon of this clone|another|0\.2\.0-beta\.267/:kind==='hung'?/Not validated/:/FAIL {2}test\/a/;
  let n=[];
  if(kind==='hung'){await hear('session-start','s');const d=p.pids().filter(([,c])=>!/vitest|node /.test(c));p.say('  daemons '+JSON.stringify(d)+' of '+JSON.stringify(p.pids()));for(const[q]of d)process.kill(q,'SIGSTOP');
   await deaf('post-tool-batch','s',tool());for(let i=0;i<4;i++)n.push(says.test((await hear('post-tool-batch','s')).text));for(const[q]of d)process.kill(q,'SIGCONT');await wait(500);n.push(says.test((await hear('post-tool-batch','s')).text))}
  else if(kind==='fail'){await hear('session-start','s');p.put(S,"export {n} from './bad';\n");await p.ask([A]);await deaf('post-tool-batch','s',tool());await deaf('post-tool-batch','s',tool());for(let i=0;i<4;i++)n.push(says.test((await hear('post-tool-batch','s')).text))}
  else{await deaf('session-start','s',{source:'startup'});n.push(says.test((await hear('session-start','s')).text));for(let i=0;i<4;i++)n.push(says.test((await hear('post-tool-batch','s')).text))}
  const told=n.filter(Boolean).length;if(told!==1)wrong.push(`told ${told} times`);
  verdict=(wrong.length?'WRONG: '+wrong.join('; '):'right')+' | '+n.map(Number).join('');
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,300)}
 finally{p.end();console.log(`== ${arm} v5 unheard ${kind} #${tag}: ${verdict}`);console.log(p.out.join('\n'))}
}
