// The project of a_daemon_that_starts_again_...: a plugin leads an import by a file that nothing holds. node pick.mjs <arm> <v> <slow ms> <ask: named|plain|all> <tag>
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,existsSync as exists,cpSync as copy,readdirSync as ls} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
const [arm,v,slow,ask,tag='0']=process.argv.slice(2);const B=process.env.TMPDIR,dir=`${B}/m/pick-${arm}-${v}-${slow}-${ask}-${tag}`,home=dir+'/h',cwd=dir+'/main';
mkdir(home,{recursive:true,mode:0o700});mkdir(cwd);
const env={HOME:home,PATH:process.env.PATH,XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1'};
const run=(bin,...a)=>{const r=spawnSync(bin,a,{cwd,env,encoding:'utf8',timeout:120000});if(r.error)throw r.error;return{code:r.status,text:r.stdout+r.stderr}};
const out=[],cli=(...a)=>{const r=run(`${B}/${arm}/squeal`,...a);out.push(`  [${a.join(' ')}] exit ${r.code}: ${r.text.trim().replaceAll('\n',' | ').slice(0,330)}`);return r};
const put=(p,s)=>write(cwd+'/'+p,s);
put('package.json','{"name":"p","private":true,"type":"module","devDependencies":{"vitest":"*"}}');put('.gitignore','node_modules\n');
put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},lint:{enabled:false}}));
put('vitest.config.mjs',`import {readFileSync} from 'node:fs';const at=import.meta.dirname;
export default {plugins:[{name:'late',configResolved(c){const alias=c.plugins.find(p=>p.name==='alias'),old=alias.resolveId,next=old?.handler??old;
alias.resolveId=async function(id,...rest){if(id==='./pick.mjs'){const to=readFileSync(at+'/node_modules/.pick','utf8');if(to==='two')await new Promise(d=>setTimeout(d,${slow}));return at+'/'+to+'.mjs'}return next?.call(this,id,...rest)}}}],
test:{include:['*.test.mjs'],maxWorkers:2}};`);
put('one.mjs','export default 1;');put('two.mjs','export default 0;');
for(let n=0;n<4;n++)put(`t${n}.test.mjs`,`import {test} from 'vitest';import v from '${n?'./one.mjs':'./pick.mjs'}';test('t',()=>{if(!v)throw Error('red')});`);
for(const a of [['init','-qb','main'],['add','-A'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','i']])run('git',...a);
copy(`${B}/v${v}/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});put('node_modules/.pick','one');
const logs=()=>{const d=cwd+'/.git/squeal';return exists(d)?ls(d,{recursive:true}).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')).filter(x=>x.includes('walks of test')).map(x=>x.slice(11,24)+x.slice(x.indexOf('walks of test')+20)):[]};
let verdict='?';try{
 if(cli('run','--all','--wait','60000').code)throw Error('not green');await wait(1500);cli('stop');
 put('node_modules/.pick','two');cli('start');
 const r=ask==='named'?cli('status','--wait','60000','t0.test.mjs'):ask==='plain'?cli('status','--wait','60000'):cli('run','--all','--wait','60000');
 const ok=ask==='plain'?/Known failures: [1-9]/.test(r.text):r.code===1;
 verdict=ok?'right':`WRONG (exit ${r.code})`;await wait(3500);const late=cli('status','--wait','20000','t0.test.mjs');verdict+=late.code===1?', right later':`, LATER TOO exit ${late.code}`;
 out.push('  by hand: exit '+run('node','node_modules/vitest/vitest.mjs','run').code);
}catch(e){verdict='BROKEN '+e.message}finally{try{cli('stop')}catch{}console.log(`== ${arm} v${v} slow ${slow} ${ask}: ${verdict}\n${out.join('\n')}\n${logs().join('\n')}`)}
