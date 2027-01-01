import {writeFileSync,mkdirSync,mkdtempSync,symlinkSync} from 'node:fs';
import {randomUUID} from 'node:crypto';
const base=process.cwd();const {createVitestAdapter}=await import(base+'/dist/runners/vitest/index.js');
const root=mkdtempSync(process.env.TMPDIR+'/cost');const put=(p,text)=>writeFileSync(root+'/'+p,text);
mkdirSync(root+'/node_modules');symlinkSync(base+'/node_modules/vitest',root+'/node_modules/vitest');
put('package.json','{"type":"module"}');put('vitest.config.mjs',`export default { test: { cache:false, include:['*.test.mjs'],pool:'forks',isolate:false,maxWorkers:3 } }`);
const files=[];
for(let f=0;f<200;f++){
 const path=`f${f}.test.mjs`;files.push({path,project:''});
 for(let m=0;m<20;m++)put(`m${f}_${m}.mjs`,`export default ${m}`);
 put(path,`import {it,expect} from 'vitest';it('computed',async()=>{let sum=0;for(let i=0;i<20;i++){const p=import.meta.dirname+'/m${f}_'+i+'.mjs';sum+=(await import(/* @vite-ignore */ p)).default}expect(sum).toBe(190);});`);
}
const a=await createVitestAdapter({root,observe:()=>true});
try {
 for (let i=0;i<3;i++) {
  const t=performance.now(),u=process.cpuUsage();
  const rep=await a.run(files,{runId:randomUUID(),logDir:root+'/.logs',timeoutMs:null});
  const dt=performance.now()-t,v=process.cpuUsage(u);const n=rep.results.filter(r=>r.outcome==='pass').length;
  console.log('COST',process.argv[2],i,n,Math.round(dt),Math.round((v.user+v.system)/1000));
  if(n!==200)throw Error(JSON.stringify(rep).slice(0,500));
 }
}finally{await a.close()}
