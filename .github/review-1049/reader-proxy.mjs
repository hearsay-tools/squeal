import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import fs from 'node:fs';
import path from 'node:path';
const child=spawn(process.execPath,[process.env.REAL_RUNNER_HOST,...process.argv.slice(2)],{stdio:['pipe','pipe','inherit'],env:process.env});
child.stdout.pipe(process.stdout);
child.on('exit',c=>process.exit(c??1));
process.stdin.on('end',()=>{child.kill();process.exit(0)});
const control=process.env.PROBE_CONTROL;
let chain=Promise.resolve();
for await (const line of createInterface({input:process.stdin})) {
 chain=chain.then(async()=>{
  let msg;const marker='\u0001squeal-runner-host ';const start=line.indexOf(marker);try{msg=JSON.parse(start<0?line:line.slice(start+marker.length))}catch{}
  if(msg)fs.appendFileSync(path.join(control,'requests.jsonl'),JSON.stringify({m:msg.m,armed:fs.existsSync(path.join(control,'arm-list'))})+'\n');
  if(msg && msg.m==='start' && fs.existsSync(path.join(control,'arm-start'))) {
   fs.writeFileSync(path.join(control,'restart-blocked'),JSON.stringify(msg));
   while(fs.existsSync(path.join(control,'arm-start')))await new Promise(r=>setTimeout(r,2));
  }
  if(msg && ['enumerate','closure','environment','testFiles'].includes(msg.m) && fs.existsSync(path.join(control,'arm-list'))) {
   fs.writeFileSync(path.join(control,'list-blocked'),JSON.stringify(msg));
   while(fs.existsSync(path.join(control,'arm-list')))await new Promise(r=>setTimeout(r,2));
  }
  child.stdin.write(line+'\n');
 });
}
