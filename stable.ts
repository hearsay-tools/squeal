import {readFileSync,copyFileSync,mkdirSync} from 'node:fs';
import {openStore} from './src/core/store/open.ts';
import {observeWrites} from './src/core/store/connection.ts';
import {connectionOf} from './src/core/store/store.ts';
import {dropPrunable,noneRemoved} from './src/core/store/prune.ts';
mkdirSync('/tmp/stable/squeal',{recursive:true});
copyFileSync('/tmp/seed.db','/tmp/stable/squeal/store.sqlite');
const store=openStore('/tmp/stable');const c=connectionOf(store);
const reads=()=>Number(/syscr: (\d+)/.exec(readFileSync('/proc/self/io','utf8'))![1]);
for(const mode of ['results','rest']){
 let max=0;
 observeWrites(()=>{let t=performance.now();return ()=>{max=Math.max(max,performance.now()-t)}});
 const t=performance.now(), before=reads(), cpu=process.cpuUsage();let counts=noneRemoved();
 if(mode==='results')for(const s of dropPrunable(c,6600,counts))s();
 else counts=store.prune({now:86406600,retentionDays:1,maxSizeMb:null});
 const d=process.cpuUsage(cpu);console.log('stable',mode,JSON.stringify(counts),reads()-before,'reads',(d.user+d.system)/1e6,'cpu',(performance.now()-t)/1000,'wall',max,'max ms');
}
