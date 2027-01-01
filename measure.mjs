import {writeFileSync,mkdirSync,mkdtempSync,symlinkSync} from 'node:fs';
import {randomUUID} from 'node:crypto';
const base=process.cwd();const {createVitestAdapter}=await import(base+'/dist/runners/vitest/index.js');
const root=mkdtempSync(process.env.TMPDIR+'/cost');const put=(p,text)=>writeFileSync(root+'/'+p,text);
mkdirSync(root+'/node_modules');symlinkSync(base+'/node_modules/vitest',root+'/node_modules/vitest');
put('package.json','{"type":"module"}');put('vitest.config.mjs',`export default { test: { cache:false, include:['*.test.mjs'],pool:'forks',isolate:false,maxWorkers:3 } }`);
const files=[];
put('shared.mjs','export default 0');
for(let f=0;f<30;f++){
 const path=`f${f}.test.mjs`;files.push({path,project:''});let imports='';
 for(let m=0;m<5;m++){put(`m${f}_${m}.mjs`,`export default ${m}`);imports+=`import m${m} from './m${f}_${m}.mjs';`}
 put(path,`import {it,expect} from 'vitest';import x from './shared.mjs';${imports}it('plain',()=>{expect(m0+m1+m2+m3+m4+x).toBeGreaterThan(9)})`);
}
const a=await createVitestAdapter({root,observe:()=>true});
try {
 for (let i=0;i<6;i++) {
  const t=performance.now(),u=process.cpuUsage();
  if(i){put('shared.mjs','export default '+i);await a.invalidate([{kind:'change',path:'shared.mjs'}]);}
  const rep=await a.run(files,{runId:randomUUID(),logDir:root+'/.logs',timeoutMs:null});
  const dt=performance.now()-t,v=process.cpuUsage(u);const n=rep.results.filter(r=>r.outcome==='pass').length;
  console.log('COST',process.argv[2],i,n,Math.round(dt),Math.round((v.user+v.system)/1000));
  if(n!==30)throw Error(JSON.stringify(rep).slice(0,500));
 }
}finally{await a.close()}
