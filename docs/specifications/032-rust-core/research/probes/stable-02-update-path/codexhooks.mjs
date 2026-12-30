// Read-only: asks Codex's own app-server for the trust state of Squeal's hooks. Prints no values of the environment.
import {spawn} from 'node:child_process'; import {createInterface} from 'node:readline';
const cwd=process.argv[2]; const p=spawn('codex',['app-server'],{cwd,stdio:['pipe','pipe','ignore']});
const w={};let n=0; createInterface({input:p.stdout}).on('line',l=>{let m;try{m=JSON.parse(l)}catch{return}; if(m.id in w){w[m.id](m);}});
const rpc=(method,params)=>new Promise((ok,no)=>{const id=++n;w[id]=ok;setTimeout(()=>no(Error('timeout '+method)),15000).unref();p.stdin.write(JSON.stringify({id,method,params})+'\n')});
try{ await rpc('initialize',{clientInfo:{name:'squeal-check',title:null,version:'1'},capabilities:{experimentalApi:true}}); p.stdin.write(JSON.stringify({method:'initialized'})+'\n');
 const r=await rpc('hooks/list',{cwds:[cwd]}); if(r.error) console.log('error',r.error.message);
 for(const d of r.result?.data??[]) for(const h of d.hooks) if((h.pluginId??'').startsWith('squeal@')) console.log(h.eventName,h.trustStatus,h.enabled,h.currentHash.slice(0,18)+'…',h.currentHash.length);
}catch(e){console.log(String(e.message))} p.kill(); process.exit(0)
