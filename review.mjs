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
function peak(a){return Math.max(0,...a.map(([t])=>new Set(a.filter(([l,r])=>l<=t&&t<r).map(row=>row[2])).size))}
async function probe(name,runner,kind,tag,limits,v){
 const n=4;
 const a=make(name,n,runner,kind,limits,v);
 const {side,cwd,test,read,start,sq,settle,stop,change}=a;
 const report=(phase,value)=>{
  const rows=read('../counts').trim().split('\n').map(l=>l.split(' ').map(Number)).filter(r=>r[3]===value);
  console.log('PEAK',name,runner,phase,peak(rows),rows.length, new Set(rows.map(r=>r[2])).size);
  if(rows.length!==n)console.log('ROWS',JSON.stringify(rows));
 };
 try {
  for(let i=0;i<n;i++)test(i,"const t=Date.now();await new Promise(r=>setTimeout(r,350));fs.appendFileSync('../counts',[t,Date.now(),process.pid,x,"+i+"].join(' ')+'\\n');");
  await start();
  if(kind==='edit'){
   await settle();if(tag==='plain')report('background',0);
   await side.preTool('Edit','src.js',cwd);
   change(1);await side.toolCall('Edit','src.js',cwd);
   let until=now()+16000;
   while(now()<until&&!(read('../counts').includes(' 1 0\n')))await sleep(100);
   await settle();report(tag,1);
  }else{
   const r=await sq('run',kind==='group'?'suite':'--slow','--wait','20000');
   if(r.code)throw Error('run: '+r.text.slice(0,540));
   await settle();report(tag,0);
  }
 }catch(e){console.log('PROBLEM',name,runner,tag,String(e));process.exitCode=1;}
 finally{await stop()}
}
for(const runner of ['vitest','nodeTest','jest']){
 for(const name of ['stable','base','head'])await probe(name,runner,'edit','plain');
 if(runner!=='jest')for(const [tag,limits] of Object.entries({bare:undefined,workers:{maxWorkers:2},parallel:{maxParallel:2},both:{maxParallel:3,maxWorkers:1}}))for(const name of ['stable','base','head'])await probe(name,runner,'group',tag,limits);
 for(const name of ['stable','base','head'])await probe(name,runner,'slow','slow');
}
for(const [tag,v] of Object.entries({own:{maxWorkers:2},serial:{fileParallelism:false},legacy:{poolOptions:{forks:{maxForks:1}}}}))for(const name of ['stable','base','head'])await probe(name,'vitest','edit',tag,undefined,v);
for(const name of ['stable','base','head']){
 const a=make(name,5,'vitest','beside');
 const {side,cwd,test,read,start,sq,settle,stop,change,write}=a;
 try {
  for(let i=0;i<4;i++)test(i,"const t=Date.now();await new Promise(r=>setTimeout(r,350));fs.appendFileSync('../counts',[t,Date.now(),process.pid,x,"+i+"].join(' ')+'\\n');");
  write('t04.test.js',`import {test} from 'vitest';import fs from 'node:fs';test('hold',async()=>{const t=Date.now();fs.writeFileSync('../began','');while(!fs.existsSync('../release')&&Date.now()-t<11000)await new Promise(r=>setTimeout(r,10));fs.appendFileSync('../counts',[t,Date.now(),process.pid,-1,4].join(' ')+'\\n')},15000)`);
  await start();
  const pending=sq('status','--wait','20000','t04.test.js');
  for(let k=0;k<200&&!fs.existsSync(j(cwd,'../began'));k++)await sleep(50);
  if(!fs.existsSync(j(cwd,'../began')))throw Error('held file not running: '+(await pending).text.slice(0,320));
  change(1);await side.toolCall('Edit','src.js',cwd);
  for(let k=0;k<130;k++){
   if(fs.existsSync(j(cwd,'../counts'))&&read('../counts').trim().split('\n').length>=4)break;
   await sleep(50);
  }
  write('../release','');const r=await pending;
  await settle();
  const rows=read('../counts').trim().split('\n').map(l=>l.split(' ').map(Number));
  console.log('BESIDE',name,r.code,peak(rows),peak(rows.filter(r=>r[3]===1)),rows.length,JSON.stringify(rows));
 }catch(e){console.log('PROBLEM beside',name,String(e));process.exitCode=1;}
 finally{await stop()}
}
