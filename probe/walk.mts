import {createVitestAdapter} from './src/runners/vitest/index.ts';
import fs from 'node:fs';
import path from 'node:path';
import {syncBuiltinESMExports} from 'node:module';
import {setTimeout as delay} from 'node:timers/promises';
const [root, cold, change, offset] = process.argv.slice(2);
const log = [];
async function walk(dir, edit){
 process.chdir(dir);
 const a = await createVitestAdapter({root:dir});
 const native=fs.existsSync;
 try {
  const [test] = await a.testFiles();
  const start=Date.now();
  if(edit) {
   fs.writeFileSync('../armed','');
   fs.existsSync=function(f){
    const ans=native(f);
    if(typeof f==='string' && f.startsWith(dir+'/') && new Error().stack?.includes('runners/vitest/graph.ts'))log.push([Date.now()-start,path.relative(dir,f),ans]);
    return ans;
   };
   syncBuiltinESMExports();
  }
  const result=a.closure(test);
  if(edit){
   while(!native('../entered')){if(Date.now()-start>6000)throw Error('no hold'); await delay(5)}
   await delay(+offset);fs.unlinkSync('../armed');
   for(const [p,v] of Object.entries(JSON.parse(change))){if(v===null)fs.unlinkSync(p);else fs.writeFileSync(p,v)}
   log.push([Date.now()-start,'EDIT']);
  }
  const r=await result;
  return {paths:r.paths,edges:r.imports?.filter(f=>['hub.mjs','held.mjs'].includes(f.path))};
 }finally{fs.existsSync=native;syncBuiltinESMExports();await a.close()}
}
const hot=await walk(root,true);const fresh=await walk(cold,false);
console.log('RESULT '+JSON.stringify({hot,fresh,log}));
