import {createVitestAdapter} from '../src/runners/vitest/index.ts';
import {mkdirSync,writeFileSync,symlinkSync,existsSync,mkdtempSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
const dir=mkdtempSync(join(process.env.TMPDIR!, 'hold-')), root=join(dir,'root');
mkdirSync(root);symlinkSync(resolve('node_modules'),join(root,'node_modules'));
const put=(name:string,text:string)=>writeFileSync(join(root,name),text);
const before="export {default} from './before.mjs';";
put('package.json','{"type":"module"}');
put('vitest.config.mjs',`import fs from 'node:fs';
export default {test:{include:['*.test.mjs']},plugins:[{name:'hold',async transform(_,id){if(!id.endsWith('/held.mjs')||fs.existsSync('${dir}/release'))return;fs.writeFileSync('${dir}/entered','');while(!fs.existsSync('${dir}/release'))await new Promise(r=>setTimeout(r,10));}}]};`);
put('held.mjs',"export {default} from './hub.mjs';");put('hub.mjs',before);put('before.mjs','export default 1;');put('after.mjs','export default 0;');
put('a.test.mjs',"import './hub.mjs';");put('b.test.mjs',"import './held.mjs';");
const a=await createVitestAdapter({root});
const ref=(p:string)=>({project:'',path:p+'.test.mjs'});
try{
 const walks=Promise.all([a.closure(ref('a')),a.closure(ref('b'))]);
 for(let i=0;i<500&&!existsSync(join(dir,'entered'));i++) await delay(20);
 assert.ok(existsSync(join(dir,'entered')));await delay(400);
 put('hub.mjs',"export {default} from './after.mjs';");let completed=false;
 const invalidated=a.invalidate([{kind:'change',path:'hub.mjs'}]).then(()=>{completed=true});
 const later=a.closure(ref('b'));
 await delay(150);const waited=!completed;writeFileSync(join(dir,'release'),'');
 const old=await walks;await invalidated;const next=await later;
 console.log('NOTIFY',process.argv[2],{waited,old:old.map(x=>x.paths),next:next.paths});
 assert.ok(waited && next.paths.includes('after.mjs')&&!next.paths.includes('before.mjs'));
}finally{writeFileSync(join(dir,'release'),'');await a.close()}
