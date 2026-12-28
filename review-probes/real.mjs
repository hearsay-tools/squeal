import {execFile, execFileSync} from 'node:child_process';
import {promisify} from 'node:util';
import {mkdirSync, writeFileSync, symlinkSync, readFileSync, existsSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
const exec = promisify(execFile);
const out = resolve('review-output'); mkdirSync(out, {recursive:true});
const dir = resolve('/tmp/row1109');
for(const p of ['repo','home','cache','state','run','tmp']) mkdirSync(join(dir,p),{recursive:true});
const root = join(dir,'repo');
const cli = resolve('built/rust/target/release/squeal');
const env = {PATH:process.env.PATH,HOME:join(dir,'home'),XDG_CACHE_HOME:join(dir,'cache'),XDG_STATE_HOME:join(dir,'state'),XDG_RUNTIME_DIR:join(dir,'run'),TMPDIR:join(dir,'tmp'),GIT_NO_REPLACE_OBJECTS:'1',SQUEAL_RUNNER_HOST:resolve('built/plugins/claude-code/dist/cli/runner-host.mjs')};
const sleep = n=>new Promise(r=>setTimeout(r,n));
const run = async(args)=>{
 try { const r= await exec(cli,args,{cwd:root,env,timeout:30000,maxBuffer:20e6}); return {code:0,...r}; }
 catch(e) { if(typeof e.code==='number') return {code:e.code,stdout:e.stdout,stderr:e.stderr}; throw e; }
};
const files = [];
for(let i=0;i<60;i++) {
 const name = i===59 ? 'edit.test.mjs' : `${String(i).padStart(2,'0')}-${i<6?'slow':'quick'}.test.mjs`;
 files.push(name);
 const source = `import {it,expect} from 'vitest';\n${i===59?"import n from './edit.mjs';":(i>=7 && i<=11?"import n from './extra.mjs';":"const n=0;")}\nit('${name}',{timeout:30000},async()=>{await new Promise(r=>setTimeout(r,${i<6?20000:10}));expect(${i===0||i===6?'1':'n%2'}).toBe(0);});\n`;
 writeFileSync(join(root,name),source);
}
writeFileSync(join(root,'edit.mjs'),'export default 0;\n');
writeFileSync(join(root,'extra.mjs'),'export default 0;\n');
writeFileSync(join(root,'package.json'),JSON.stringify({name:'review-1109',private:true,type:'module',devDependencies:{vitest:'5.0.3'}}));
writeFileSync(join(root,'vitest.config.mjs'),`export default {test:{include:['*.test.mjs'],maxWorkers:2,fileParallelism:true}};\n`);
writeFileSync(join(root,'squeal.config.json'),JSON.stringify({baseline:{onStart:'lookup-then-run-missing'},coverage:{enabled:false},complexity:{enabled:false},runner:{tierSize:6,backlogTierSize:12}}));
symlinkSync(resolve('node_modules'),join(root,'node_modules'),'dir');
execFileSync('git',['init','-q'],{cwd:root,env});
execFileSync('git',['add','.'],{cwd:root,env});
execFileSync('git',['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'],{cwd:root,env});
const summary = {side:process.env.SIDE,round:Number(process.env.ROUND),vitest:JSON.parse(readFileSync(resolve('node_modules/vitest/package.json'))).version,edits:[],samples:[],start:null,final:null,finishedDuringEdits:null,quietMs:null,unfinished:[],errors:[]};
let db;
const status = async()=> {const r=await run(['status','--json']);if(![0,1,3].includes(r.code)) summary.errors.push(r); try{return JSON.parse(r.stdout)}catch {throw Error(JSON.stringify(r));}};
try {
 summary.start=await run(['start']);
 if(summary.start.code!==0) throw Error(JSON.stringify(summary.start));
 const begun=Date.now(); let nextEdit=begun+8000, lastSample=0;
 let lastLeaf=0, pending=[];
 while(Date.now()-begun<180000) {
  const now=Date.now();
  if(now>=nextEdit) {
   const edit={n:summary.edits.length+1,atMs:now-begun,wall:now,resultMs:null};
   edit.value=edit.n===22?23:edit.n;
   writeFileSync(join(root,'edit.mjs'),`export default ${edit.value};\n`);
   if(edit.n===11) {writeFileSync(join(root,'extra.mjs'),'export default 1;\n');edit.extra=true;}
   if(edit.n===5 || edit.n===15) {
    const slow=files[edit.n===5?1:2];
    writeFileSync(join(root,slow),readFileSync(join(root,slow),'utf8')+`// edit ${edit.n}\n`);
    edit.slow={path:slow,resultMs:null};
   }
   summary.edits.push(edit); pending.push(edit); nextEdit+=8000;
  }
  if(!db && existsSync(join(root,'.git/squeal/store.sqlite'))) db=new DatabaseSync(join(root,'.git/squeal/store.sqlite'),{readOnly:true});
  if(db) {
   for(const e of summary.edits.filter(e=>e.slow && e.slow.resultMs===null)) {
    const row=db.prepare('SELECT max(r.recorded_at) AS time FROM results r JOIN checks c ON c.id=r.check_id WHERE c.test_path=?').get(e.slow.path);
    if(row.time>=e.wall)e.slow.resultMs=now-e.wall;
   }
   const leaf=db.prepare("SELECT max(r.recorded_at) AS time FROM results r JOIN checks c ON c.id=r.check_id WHERE c.test_path='edit.test.mjs'").get();
   if(leaf.time && leaf.time>lastLeaf) {
    lastLeaf=leaf.time;
    for(const e of pending) if(leaf.time>=e.wall) e.resultMs=now-e.wall;
    pending=pending.filter(e=>e.resultMs===null);
   }
  }
  if(now-lastSample>2000) {
   const s=await status(); summary.samples.push({atMs:Date.now()-begun,revision:s.revision,counts:s.testFileCounts,pending:s.pendingTestFiles}); lastSample=Date.now();
   writeFileSync(join(out,'progress.json'),JSON.stringify(summary,null,2));
  }
  await sleep(100);
 }
 const ended=Date.now();
 summary.finishedDuringEdits=db?db.prepare("SELECT count(DISTINCT c.test_path) AS n FROM results r JOIN checks c ON c.id=r.check_id WHERE c.kind='test'").get().n:0;
 const limit=Date.now()+240000;
 while(Date.now()<limit) {
  const s=await status(); summary.final=s;
  if(s.testFileCounts?.current===60) { summary.quietMs=Date.now()-ended; break; }
  await sleep(1000);
 }
 const r=await run(['status','--json',...files]);
 writeFileSync(join(out,'final-selection.json'),r.stdout);
 const selected=JSON.parse(r.stdout).selection?.testFiles??[];
 summary.unfinished=selected.filter(f=>f.state!=='current').map(f=>({path:f.path,state:f.state,reason:f.reason}));
 summary.saved=db?.prepare("SELECT c.test_path AS path,r.outcome,count(*) AS records FROM results r JOIN checks c ON c.id=r.check_id WHERE c.kind='test' GROUP BY c.test_path,r.outcome ORDER BY c.test_path").all();
 if(selected.length!==60) summary.errors.push(`Selected ${selected.length}, expected 60`);
 summary.verdicts=selected.map(f=>({path:f.path,verdict:f.verdict,state:f.state}));
} catch(e) {summary.errors.push(String(e.stack??e));}
finally {db?.close();summary.stop=await run(['stop']);}
const plain=await exec(process.execPath,[resolve('node_modules/vitest/vitest.mjs'),'run','--reporter=json',`--outputFile=${join(out,'vitest.json')}`],{cwd:root,env,timeout:180000,maxBuffer:20e6}).catch(e=>({code:e.code,stdout:e.stdout,stderr:e.stderr}));
writeFileSync(join(out,'plain.log'),String(plain.stdout??'')+String(plain.stderr??''));
if(existsSync(join(out,'vitest.json'))) {
 const p=JSON.parse(readFileSync(join(out,'vitest.json'))); summary.plain={success:p.success,total:p.numTotalTests,passed:p.numPassedTests,failed:p.numFailedTests};
 summary.plainVerdicts=p.testResults.map(f=>({path:f.name.split('/').pop(),verdict:f.assertionResults.some(t=>t.status==='failed')?'fail':'pass'}));
 summary.comparison=summary.plainVerdicts.map(f=>({...f,squeal:summary.verdicts?.find(s=>s.path===f.path)?.verdict}));
 summary.equalPlain=summary.unfinished.length===0 && p.numTotalTests===60 && summary.comparison.length===60 && summary.comparison.every(f=>f.verdict===f.squeal);
 summary.finalEditedValue=summary.edits.at(-1)?.value;
} else summary.errors.push('No plain Vitest report');
writeFileSync(join(out,'summary.json'),JSON.stringify(summary,null,2));
console.log(JSON.stringify({...summary,samples:summary.samples.length,final:summary.final?.testFileCounts,saved:summary.saved?.length}));
if(summary.errors.length || !summary.equalPlain || summary.quietMs===null) process.exitCode=1;
