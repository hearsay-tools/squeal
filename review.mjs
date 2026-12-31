import {Side,now,sleep} from './side.mjs';
import {join as j} from 'node:path';
import {availableParallelism as cpus} from 'node:os';
import fs from 'node:fs';
import {execFileSync as exec} from 'node:child_process';
const d=process.env.TMPDIR;
let idx=0;
function make(name,n,runner='vitest',kind='edit',limits,vitest={}) {
 const id=++idx, work=j(d,`w${cpus()}_${id}`), cwd=j(work,'p'), install=j(d,name), old=name==='stable';
 const side=new Side(old?'stable':'beta',install,work,old?{}:{SQUEAL_RUNNER_HOST:j(install,'dist/cli/squeal.mjs')});
 fs.mkdirSync(cwd);
 const write=(p,s)=>fs.writeFileSync(j(cwd,p),s), read=p=>fs.readFileSync(j(cwd,p),'utf8');
 const git=(...args)=>exec('git',args,{cwd,env:side.env});
 git('init','-q');
 write('.gitignore','node_modules/\n');
 write('package.json',JSON.stringify({name:'p',private:true,type:runner==='jest'?'commonjs':'module'}));
 const conf={coverage:{enabled:false},baseline:{onStart:kind==='edit'?'lookup-then-run-missing':'lookup-only'}};
 if(kind==='group') conf.checks=[{name:'suite',runner,at:'manual',limits}];
 if(kind==='slow') conf.slow={include:['*.test.js'],trigger:'idle',maxLoadPerCpu:100};
 if(runner==='vitest') write('vitest.config.js',`export default {test:${JSON.stringify({cache:false,include:['*.test.js'],...vitest})}}`);
 else if(runner==='jest') {conf.jest=[{name:'jt',config:'jest.config.js',include:['*.test.js'],batchSize:1}];write('jest.config.js',`module.exports={testEnvironment:'node'};`)}
 else conf.nodeTest=[{name:'nt',include:['*.test.js']}];
 if(runner!=='nodeTest') {
   fs.mkdirSync(j(cwd,'node_modules'));fs.symlinkSync(j(d,'deps/node_modules',runner),j(cwd,'node_modules',runner));
 }
 write('squeal.config.json',JSON.stringify(conf));
 const change=(x)=>write('src.js',(runner==='jest'?'module.exports=':'export default ')+x+';\n');
 change(0);
 const test=(i,body)=>write(`t${String(i).padStart(2,'0')}.test.js`,(runner==='jest'?`const x=require('./src.js');const fs=require('node:fs');`:`import {test} from '${runner==='nodeTest'?'node:test':'vitest'}';import x from './src.js';import fs from 'node:fs';`)+`test('probe${i}',async()=>{${body}});\n`);
 const sq=(...args)=>side.squeal(args,{cwd,ms:45000});
 async function start(){git('add','.');git('commit','-qm','initial');await side.start(cwd);const r=await sq('start');if(r.code)throw Error('start '+r.text.slice(-500));}
 async function stop(){const r=await sq('stop');if(r.code)console.log('STOP',r.text.slice(-200))}
 async function settle(fail=false){const began=now();for(;;){let r=await side.status(cwd);if(r.json?.testFileCounts?.current===n && !!r.json.knownFailures?.length===fail)return r.json;if(now()-began>16000)throw Error('settle: '+JSON.stringify([r.json?.testFileCounts,r.json?.knownFailures?.[0]])?.slice(0,320)+' '+(await sq('status','--full')).text.slice(0,550));await sleep(100)}}
 return {id,side,cwd,write,read,change,test,sq,start,stop,settle};
}
console.log('CPUS',cpus());
for(const n of [1,4,20]){
 const pair=['base','head'].map(name=>({name,...make(name,n)}));
 try {
  for(const a of pair){for(let i=0;i<n;i++)a.test(i,`if(x && ${i}===0)throw Error('review-broken-'+x)`);await a.start();await a.settle();await a.side.toolCall('Read','src.js',a.cwd);}
  for(let trial=1;trial<=6;trial++)for(const a of trial%2?pair:[...pair].reverse()){
    const {side,cwd,change,settle}=a;
    await side.preTool('Edit','src.js',cwd);
    const t=now();change(trial);
    let body=await side.toolCall('Edit','src.js',cwd), count=0;
    while(!(body.includes('FAIL') && body.includes('t00.test.js')) && now()-t<15000){await sleep(100);body=await side.toolCall('Read','src.js',cwd);count++}
    const told=now()-t;
    if(!body.includes('FAIL'))throw Error('no failure: '+body.slice(0,420)+' '+(await a.sq('status')).text.slice(0,500));
    const result=await settle(true);
    console.log('TRIAL',cpus(),n,trial,a.name,told,now()-t,result.knownFailures.length,count,body.includes('review-broken-'+trial));
    change(0);let r=await side.toolCall('Edit','src.js',cwd);
    await settle(false);for(let z=0;z<20&&!r.includes('PASS');z++){await sleep(100);r=await side.toolCall('Read','src.js',cwd)}
    if(!r.includes('PASS'))console.log('NO RECOVERY',n,a.name,trial,r.slice(0,200));
  }
 } catch(e){console.log('PROBLEM',cpus(),n,String(e));process.exitCode=1;}
 finally{for(const a of pair)await a.stop()}
}
