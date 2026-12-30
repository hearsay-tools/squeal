// Throwaway, paired public-command checks. Run only on an isolated Actions runner.
import fs from 'node:fs';
import path from 'node:path';
import {side,dir,report,fixture,test,write,cell,finish,sql,pause} from './round2-kit.mjs';
const gate=(f,...a)=>f.cli('code','--base','HEAD',...a,'--json');
const source='export function value(){return 1+1;}\n';
const edited='export function value(){return 2;}\n';
const imports="import {value} from '../src/value.mjs';\n";
try{
 await cell('smoke',[],async()=>{const f=fixture('smoke',{'test/a.test.mjs':test('smoke')});const start=f.cli('start'),run=f.cli('run','--all','--wait','60000');const ran=f.ran();f.cli('stop');if(start.code||run.code||!ran.length)throw Error('real daemon smoke failed');return {start,run,ran,version:f.cli('--version')};});
 for(const list of [false,true]) await cell(list?'inputs-list':'inputs-map',list?[2655]:[2654,2659],async()=>{
  const f=fixture(list?'inputs-list':'inputs-map',{'scripts/release.mjs':"export function publish(){return 'good'};console.log(publish());\n",'test/e2e/release.test.mjs':"import {execFileSync} from 'node:child_process';\n"+test('e2e',"assert.equal(execFileSync(process.execPath,['scripts/release.mjs'],{encoding:'utf8'}).trim(),'good');"),'test/unit/a.test.mjs':test('unit')},{coverage:{enabled:true,children:true},inputs:list?['scripts/*.mjs']:{'test/e2e/*.test.mjs':['scripts/*.mjs']},nodeTest:[{name:'unit',include:['test/unit/*.test.mjs']},{name:'e2e',include:['test/e2e/*.test.mjs']}]});
  write(f.root,'scripts/release.mjs',"export function publish(){return 'bad'};console.log(publish());\n");return {gate:gate(f),ran:f.ran()};
 });
 await cell('runtime-input-grown',[2838,2836],async()=>{const f=fixture('grown',{'src/value.mjs':source,'data/input.txt':'good\n','test/a.test.mjs':imports+test('reads',"assert.equal(value(),2);assert.equal(fs.readFileSync('data/input.txt','utf8'),'good\\n');")});write(f.root,'src/value.mjs',edited);const first=gate(f),afterFirst=f.ran(),second=gate(f),afterSecond=f.ran();write(f.root,'data/input.txt','bad\n');return {first,afterFirst,second,afterSecond,changed:gate(f),afterChanged:f.ran()};});
 await cell('runtime-input-moved',[2840],async()=>{const f=fixture('moved',{'src/value.mjs':source,'data/input.txt':'good\n','test/a.test.mjs':imports+test('moves',"assert.equal(value(),2);assert.equal(fs.readFileSync('data/input.txt','utf8'),'good\\n');fs.writeFileSync('data/input.txt','bad\\n');")});write(f.root,'src/value.mjs',edited);const first=gate(f);return {first,afterFirst:f.ran(),second:gate(f),afterSecond:f.ran()};});
 await cell('runtime-input-rewritten',[2849],async()=>{const f=fixture('rewrite',{'src/value.mjs':source,'data/input.txt':'good\n','test/a.test.mjs':imports+test('rewrites',"assert.equal(value(),2);assert.equal(fs.readFileSync('data/input.txt','utf8'),'good\\n');fs.rmSync('data/input.txt');fs.mkdirSync('data/input.txt');")});write(f.root,'src/value.mjs',edited);const first=gate(f,'src/value.mjs'),afterFirst=f.ran();fs.rmdirSync(path.join(f.root,'data/input.txt'));write(f.root,'data/input.txt','good\n');return {first,afterFirst,second:gate(f,'src/value.mjs'),afterSecond:f.ran()};});
 await cell('computed-closure',[3015,3018,3021],async()=>{const files={'src/value.mjs':source};for(const n of ['a','b'])files[`test/${n}.test.mjs`]=test(n,"const n='value';const m=await import('../src/'+n+'.mjs');assert.equal(m.value(),2);");const f=fixture('closure',files);write(f.root,'src/value.mjs',edited);return {gate:gate(f,'--test','test/a.test.mjs'),ran:f.ran()};});
 for(const mode of ['environment','config','snapshot'])await cell(`parts-${mode}`,mode==='environment'?[2911]:mode==='config'?[2912]:[2916],async()=>{
  const f=fixture(`parts-${mode}`,{'src/risky.mjs':'export function risky(n){return String(n)}\n','vitest.config.mjs':"import{defineConfig}from'vitest/config';export default defineConfig({define:{__GATE_MODE__:'\"yes\"'},test:{include:['test/*.test.mjs']}});\n"},{nodeTest:[],coverage:{enabled:true,exclude:['test/**']},env:{allowlist:['PROBE_COVER']}});
  fs.symlinkSync(process.env.PROBE_DEPS,path.join(f.root,'node_modules'),'dir');
  const body=mode==='environment'?"expect(process.env.PROBE_COVER).toBe('yes');risky(1);":mode==='config'?"expect(__GATE_MODE__).toBe('yes');risky(1);":"if(expect.getState().snapshotState.snapshotUpdateState==='all')for(let n=0;n<7;n++)risky(n);";
  write(f.root,'test/a.test.mjs',`import{it,expect}from'vitest';import{appendFileSync}from'node:fs';import{risky}from'../src/risky.mjs';it('risky',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'risky'})+'\\n');${body}});\n`);f.save();
  write(f.root,'src/risky.mjs','export function risky(n){\n'+[1,2,3,4,5].map(n=>`if(n===${n})return '${n}';`).join('\n')+"\nreturn 'other';}\n");
  f.env.CI='true';f.env.PROBE_COVER='yes';const parts=path.join(f.env.TMPDIR,'parts');
  // Real recorder refuses freshly written endpoints for two seconds.
  await pause(2300);
  const record=f.cli('ci','record','--out',parts,'--',process.execPath,process.env.PROBE_VITEST,'run',...(mode==='snapshot'?['--update']:[]));
  const partFiles=fs.existsSync(parts)?fs.readdirSync(parts):[];const partRows=partFiles.filter(n=>n.endsWith('.json')).map(n=>JSON.parse(fs.readFileSync(path.join(parts,n),'utf8')));
  const positive=mode==='snapshot'?null:gate(f,'--parts',parts),afterPositive=f.ran();
  if(mode==='environment')f.env.PROBE_COVER='no';
  if(mode==='config')write(f.root,'vitest.config.mjs',"import{defineConfig}from'vitest/config';export default defineConfig({define:{__GATE_MODE__:'\"no\"'},test:{include:['test/*.test.mjs']}});\n");
  const before=f.ran().length,negative=gate(f,'--parts',parts),afterNegative=f.ran();
  f.cli('stop');fs.rmSync(path.join(f.root,'.git/squeal'),{recursive:true,force:true});
  return {record,partFiles,parts:partRows,positive,afterPositive,beforeNegative:before,negative,afterNegative,fresh:gate(f),afterFresh:f.ran()};
 });
 for(const mode of ['grown','moved','rewritten'])await cell(`vitest-runtime-${mode}`,mode==='grown'?[2838,2836]:mode==='moved'?[2840]:[2849],async()=>{
  const f=fixture(`vitest-runtime-${mode}`,{'src/value.mjs':source,'data/input.txt':'good\n','vitest.config.mjs':"import{defineConfig}from'vitest/config';export default defineConfig({test:{include:['test/*.test.mjs']}});\n"},{nodeTest:[]});fs.symlinkSync(process.env.PROBE_DEPS,path.join(f.root,'node_modules'),'dir');
  const action=mode==='moved'?"writeFileSync(new URL('../data/input.txt',import.meta.url),'bad\\n');":mode==='rewritten'?"rmSync(new URL('../data/input.txt',import.meta.url));mkdirSync(new URL('../data/input.txt',import.meta.url));":'';
  write(f.root,'test/a.test.mjs',`import{it,expect}from'vitest';import{readFileSync,appendFileSync,writeFileSync,rmSync,mkdirSync}from'node:fs';import{value}from'../src/value.mjs';it('reads',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'reads'})+'\\n');expect(value()).toBe(2);expect(readFileSync(new URL('../data/input.txt',import.meta.url),'utf8')).toBe('good\\n');${action}});\n`);f.save();write(f.root,'src/value.mjs',edited);
  const first=gate(f,'src/value.mjs'),afterFirst=f.ran();if(mode==='rewritten'){fs.rmdirSync(path.join(f.root,'data/input.txt'));write(f.root,'data/input.txt','good\n');}
  const second=gate(f,'src/value.mjs'),afterSecond=f.ran();if(mode==='grown'){write(f.root,'data/input.txt','bad\n');return{first,afterFirst,second,afterSecond,changed:gate(f,'src/value.mjs'),afterChanged:f.ran()};}return{first,afterFirst,second,afterSecond};
 });
 await cell('setup-selection',[3045,3053],async()=>{const f=fixture('setup',{'vitest.config.mjs':"import{defineConfig}from'vitest/config';export default defineConfig({test:{include:['test/*.test.mjs'],setupFiles:['./vitest.setup.mjs']}});\n",'vitest.setup.mjs':"function setting(){return 'good'};globalThis.SETTING=setting();\n"},{nodeTest:[]});fs.symlinkSync(process.env.PROBE_DEPS,path.join(f.root,'node_modules'),'dir');for(const n of ['a','b'])write(f.root,`test/${n}.test.mjs`,`import{it,expect}from'vitest';import{appendFileSync}from'node:fs';it('${n}',()=>{appendFileSync(process.env.ORDER_LOG,JSON.stringify({file:'${n}'})+'\\n');expect(globalThis.SETTING).toBe('good')});\n`);f.save();write(f.root,'vitest.setup.mjs',"function setting(){return 'bad'};globalThis.SETTING=setting();\n");return {gate:gate(f),ran:f.ran()};});
 await cell('newer-store',[3055,3061],async()=>{const f=fixture('store',{'src/value.mjs':source,'test/a.test.mjs':imports+test('store',"assert.equal(value(),2);")});write(f.root,'src/value.mjs',edited);const first=gate(f);f.cli('stop');const p=path.join(f.root,'.git/squeal/code.sqlite');if(!fs.existsSync(p))return {first,unexercised:'no code store created'};const before=sql(p,'PRAGMA user_version');const {run}=await import('./round2-kit.mjs');const inject=run(process.execPath,['-e',"const{DatabaseSync}=require('node:sqlite');const d=new DatabaseSync(process.argv[1]);d.exec('PRAGMA user_version=99');d.close();",p]);write(f.root,'src/value.mjs','export function value(){return 3;}\n');return {first,before,inject,gate:gate(f),ran:f.ran(),after:sql(p,'PRAGMA user_version')};});
}finally{await finish();}
