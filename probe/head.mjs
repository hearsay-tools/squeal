// node head.mjs <rounds> [tag]: Git replaces HEAD without a pause while commands and hooks look at it.
import {spawn} from 'node:child_process';
import {Project,seed,wait,A,S} from './kit.mjs';
const [rounds,tag='0']=process.argv.slice(2);
for(const arm of (+tag%2?['head','base']:['base','head'])){
 const p=new Project('head');p.arm=arm;let verdict='?';const bad={};
 try{seed(p,{});p.git('add','-A');p.git('commit','-qm','start','--allow-empty');p.install();p.git('branch','b1');
  if(p.cli('run','--all','--wait','60000').code)throw Error('first');await p.hook('session-start','s',{source:'startup'});
  const w=spawn('sh',['-c','while :; do git symbolic-ref HEAD refs/heads/b1; git symbolic-ref HEAD refs/heads/main; done'],{cwd:p.cwd,env:p.env,stdio:'ignore'});
  let n=0;const count=(what,r)=>{n++;const t=(r.out??'')+(r.err??'')+(r.text??'');if(r.code!==0||/unsafe clone/.test(t)){bad[what]=(bad[what]??0)+1;if(bad[what]<3)p.say(`  ${what} exit ${r.code}: ${t.trim().slice(0,300)}`)}};
  for(let i=0;i<+rounds;i++){
   count('status',await p.go(['status','--json']));count('named',await p.go(['status','--wait','20000',A]));
   count('hook',await p.hook('post-tool-batch','s',{tool_calls:[{tool_name:'Read',tool_use_id:'t'+i,tool_input:{file_path:p.at('README')}}]}));
   if(i%5===0){count('stop',await p.go(['stop']));count('start',await p.go(['start']))}}
  w.kill('SIGKILL');await wait(300);p.git('symbolic-ref','HEAD','refs/heads/main');p.put(S,"export {n} from './bad';\n");
  const a=await p.ask([A]);if(a.code!==1)bad.after=`exit ${a.code}`;
  const sum=Object.entries(bad);verdict=(sum.length?'WRONG: '+sum.map(x=>x.join(' ')).join(', '):'right')+` | ${n} calls`;
 }catch(e){verdict='BROKEN '+String(e.stack).slice(0,300)}
 finally{p.end();console.log(`== ${arm} v5 head ${rounds} #${tag}: ${verdict}`);console.log(p.out.join('\n'))}
}
