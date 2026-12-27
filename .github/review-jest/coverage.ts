import {createJestAdapter} from '../../src/runners/jest/adapter.js';
import fs from 'node:fs';import path from 'node:path';import os from 'node:os';import {spawnSync} from 'node:child_process';
const out=path.resolve('evidence');fs.mkdirSync(out,{recursive:true});const tools=path.resolve('review-tools/node_modules');
const rows=[];const sizes=[];
const files=(dir:string):string[]=>{try{return fs.readdirSync(dir,{recursive:true,withFileTypes:true}).filter(x=>x.isFile()).map(x=>path.join(x.parentPath,x.name));}catch{return [];}};
function record(root:string){const p=path.join(root,'coverage/coverage-final.json');if(!fs.existsSync(p))return null;const v=JSON.parse(fs.readFileSync(p,'utf8'));return Object.fromEntries(Object.entries(v).map(([k,x]:[string,any])=>[path.relative(root,k),{statementMap:x.statementMap,fnMap:x.fnMap,branchMap:x.branchMap,s:x.s,b:x.b,f:x.f}]));}
function canonical(x:any):string {return JSON.stringify(x&&typeof x==='object'?Array.isArray(x)?x.map(y=>JSON.parse(canonical(y))):Object.fromEntries(Object.keys(x).sort().map(k=>[k,JSON.parse(canonical(x[k]))])):x);}
for(const provider of ['babel','v8']){
 const root=fs.mkdtempSync(path.join(os.tmpdir(),`compiled-coverage-${provider}-`));const cache=root+'-cache';const compiled=path.join(cache,'compiled');
 fs.mkdirSync(path.join(root,'src'));fs.mkdirSync(path.join(root,'test'));fs.symlinkSync(tools,path.join(root,'node_modules'));fs.writeFileSync(path.join(root,'package.json'),'{"private":true}');
 fs.writeFileSync(path.join(root,'src/a.js'),`exports.pick=(x)=>{if(x>2)return x*2;return x===0?'none':[x].map(n=>n+1)[0]};exports.unused=()=>[1].map(n=>n);`);
 fs.writeFileSync(path.join(root,'babel.config.cjs'),`module.exports={presets:[['@babel/preset-env',{targets:{node:'22.19'}}]],plugins:['@babel/plugin-transform-class-properties','@babel/plugin-transform-object-rest-spread','@babel/plugin-transform-optional-chaining']};`);
 fs.writeFileSync(path.join(root,'jest.config.cjs'),`require('./src/a.js').pick(1);module.exports={testEnvironment:'node',testMatch:['<rootDir>/test/*.test.js'],transform:{'\\\\.js$':'babel-jest'},collectCoverage:true,coverageProvider:'${provider}',coverageReporters:['json'],coverageDirectory:'<rootDir>/coverage',collectCoverageFrom:['src/*.js'],maxWorkers:1};`);
 fs.writeFileSync(path.join(root,'test/a.test.js'),`const {pick}=require('../src/a.js');test('branches',()=>{expect([pick(1),pick(3)]).toEqual([2,6]);jest.isolateModules(()=>expect(require('../src/a.js').pick(0)).toBe('none'));});`);
 const plain=spawnSync(process.execPath,[path.join(tools,'jest/bin/jest.js'),'--runInBand','--no-cache'],{cwd:root,env:{...process.env,NODE_DISABLE_COMPILE_CACHE:'1'},encoding:'utf8'});const reference=record(root);fs.writeFileSync(path.join(out,`plain-${provider}.log`),plain.stdout+plain.stderr);fs.writeFileSync(path.join(out,`plain-${provider}.json`),JSON.stringify(reference,null,2));
 for(const state of ['disabled','new','filled','damaged','unwritable','file','full','user-cache']){
  const env:Record<string,string>={};
  if(state==='disabled')env.NODE_DISABLE_COMPILE_CACHE='1';
  if(state==='damaged')for(const p of files(compiled))fs.writeFileSync(p,Buffer.alloc(64,7));
  if(['new','unwritable','file','full','user-cache'].includes(state)){fs.rmSync(compiled,{recursive:true,force:true});}
  if(state==='unwritable')fs.mkdirSync(compiled,{mode:0o500,recursive:true});
  if(state==='file')fs.writeFileSync(compiled,'file');
  if(state==='full')fs.symlinkSync(process.env.FULL_CACHE_PATH!,compiled);
  if(state==='user-cache')env.NODE_COMPILE_CACHE=path.join(root,'project-owned-cache');
  fs.rmSync(path.join(root,'coverage'),{recursive:true,force:true});
  const adapter=await createJestAdapter({name:'app',config:'jest.config.cjs',include:[],exclude:[],args:[],env},{root:root as any,cacheDir:cache as any});
  const report=await adapter.run([{project:'app',path:'test/a.test.js'}],{runId:state,logDir:path.join(out,provider,state) as any,timeoutMs:120000});await adapter.close();
  const current=record(root);const kept=files(compiled);const size=kept.reduce((n,p)=>n+fs.statSync(p).size,0);
  const row={provider,state,plainExit:plain.status,outcomes:report.results.map(x=>x.outcome),equal:reference!==null&&canonical(reference)===canonical(current),record:current,files:kept.length,bytes:size};rows.push(row);console.log(JSON.stringify({...row,record:undefined}));
  if(state==='filled')sizes.push({provider,files:kept.length,bytes:size});
  if(state==='unwritable')fs.chmodSync(compiled,0o700);
 }
}
fs.writeFileSync(path.join(out,'coverage.json'),JSON.stringify({node:process.version,rows,sizes},null,2));
if(rows.some(r=>r.plainExit!==0||r.outcomes.some(x=>x!=='pass')||!r.equal))process.exitCode=1;
