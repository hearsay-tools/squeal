import { createJestAdapter } from '../../src/runners/jest/adapter.js';
import { installJest } from '../../test/helpers/jest-env.js';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {execFileSync,spawnSync} from 'node:child_process';
const out=path.resolve('evidence');fs.mkdirSync(out,{recursive:true});
const tools=installJest(30);const root=fs.mkdtempSync(path.join(os.tmpdir(),'jest-compiled-pilot-'));
fs.symlinkSync(path.join(tools,'node_modules'),path.join(root,'node_modules'));
fs.writeFileSync(path.join(root,'package.json'),'{"private":true}');
fs.mkdirSync(path.join(root,'test'));fs.mkdirSync(path.join(root,'src'));
fs.writeFileSync(path.join(root,'src/a.js'),'exports.f=n=>n>1?n*2:0;');
fs.writeFileSync(path.join(root,'jest.config.cjs'),"module.exports={testEnvironment:'node',testMatch:['<rootDir>/test/*.test.cjs']};");
const rows=[];
for(const mode of ['ordinary','own-enable','get-after-enable','native-import']){
 const code=mode==='ordinary'?"expect(require('../src/a').f(2)).toBe(4);":mode==='native-import'?"const m=await import('node:module');expect(m.getCompileCacheDir()).toBe(require('node:module').getCompileCacheDir());":`const m=require('node:module');const target=require('node:path').join(__dirname,'..','own-cache');const r=m.enableCompileCache(target);require('node:fs').writeFileSync(require('node:path').join(__dirname,'..','said.json'),JSON.stringify({result:r,dir:m.getCompileCacheDir()}));${mode==='own-enable'?"expect(r.status).toBe(m.constants.compileCacheStatus.ENABLED);expect(r.directory).toBe(target);":"expect(m.getCompileCacheDir()?.startsWith(target)).toBe(true);"}`;
 fs.writeFileSync(path.join(root,'test/a.test.cjs'),`test('${mode}',async()=>{${code}});`);
 const plain=spawnSync(process.execPath,[path.join(tools,'node_modules/jest/bin/jest.js'),'--runInBand','--no-cache'],{cwd:root,encoding:'utf8'});
 const adapter=await createJestAdapter({name:'app',config:'jest.config.cjs',include:[],exclude:[],args:[],env:{}},{root:root as any,cacheDir:path.join(root,'squeal-cache') as any});
 const report=await adapter.run([{project:'app',path:'test/a.test.cjs'}],{runId:mode,logDir:path.join(out,mode) as any,timeoutMs:120000});await adapter.close();
 const said=fs.existsSync(path.join(root,'said.json'))?JSON.parse(fs.readFileSync(path.join(root,'said.json'),'utf8')):null;
 const row={mode,plainExit:plain.status,plainOutput:plain.stdout+plain.stderr,results:report.results,said};rows.push(row);console.log(JSON.stringify(row));
}
fs.writeFileSync(path.join(out,'pilot.json'),JSON.stringify({node:process.version,rows},null,2));
