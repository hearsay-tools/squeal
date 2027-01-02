// Review of 032-1413: after a restart one list turns out to be another, so the marks of all others fall, while runs and waits are open.
// node fall.mjs <arm> <vitest> <calm|edit|kill> <tag>
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,existsSync as exists,cpSync as copy,readdirSync as ls} from 'node:fs';
import {spawnSync,spawn} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
const [arm,v,mode,tag='0']=process.argv.slice(2),B=process.env.TMPDIR,dir=`${B}/m/fall-${arm}-${v}-${mode}-${tag}`,home=dir+'/h',cwd=dir+'/main',N=24;
mkdir(home,{recursive:true,mode:0o700});for(const d of ['','/src','/test'])mkdir(cwd+d);
const env={HOME:home,PATH:process.env.PATH,XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1'};
const run=(bin,...a)=>{const r=spawnSync(bin,a,{cwd,env,encoding:'utf8',timeout:120000});if(r.error)throw r.error;return{code:r.status,text:r.stdout+r.stderr}};
const out=[],short=(t)=>t.trim().replaceAll('\n',' | ').slice(0,330),cli=(...a)=>{const r=run(`${B}/${arm}/squeal`,...a);out.push(`  [${a.join(' ')}] exit ${r.code}: ${short(r.text)}`);return r};
const go=(...a)=>new Promise(done=>{const t=Date.now(),p=spawn(`${B}/${arm}/squeal`,a,{cwd,env});let s='';p.stdout.on('data',d=>s+=d);p.stderr.on('data',d=>s+=d);const k=setTimeout(()=>{s+=' HANGS';p.kill('SIGKILL')},100000);
 p.on('close',code=>{clearTimeout(k);const r={code,text:s,ms:Date.now()-t};out.push(`  (at once) [${a.join(' ')}] exit ${code} after ${r.ms} ms: ${short(s)}`);done(r)})});
const put=(p,s)=>write(cwd+'/'+p,s);
put('package.json','{"name":"p","private":true,"type":"module","devDependencies":{"vitest":"*"}}');put('.gitignore','node_modules\nsrc/*.js\n');
put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},lint:{enabled:false},runner:{hostIdleMinutes:1}}));
put('vitest.config.mjs',"export default {test:{include:['test/**/*.test.ts'],maxWorkers:2}};");
put('src/core.ts','export const one=1;\n');put('src/built.ts','export const v=1;\n');
const T='test/t0.test.ts';put(T,"import {test,expect} from 'vitest';import {v} from '../src/built';test('t',()=>expect(v).toBe(1));");
for(let i=0;i<N;i++){put(`src/s${i}.ts`,`import {one} from './core';export const v=one;`);put(`test/m${i}.test.ts`,`import {test,expect} from 'vitest';import {v} from '../src/s${i}';test('m',()=>expect(v).toBe(1));`)}
for(const a of [['init','-qb','main'],['add','-A'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','i']])run('git',...a);
copy(`${B}/v${v}/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});
const logs=()=>{const d=cwd+'/.git/squeal';return exists(d)?ls(d,{recursive:true}).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')).filter(x=>x.includes('walks of test')).map(x=>x.slice(11,24)+x.slice(x.indexOf('walks of test')+20)):[]};
const die=()=>{let n=0;for(const x of ls('/proc').filter(x=>/^\d+$/.test(x)&&+x!==process.pid))try{const c=read(`/proc/${x}/cmdline`,'utf8');if(c.includes(cwd)||/squeal/.test(c)&&read(`/proc/${x}/environ`,'utf8').includes('HOME='+home+'\0')){process.kill(+x,'SIGKILL');n++}}catch{}return n};
let verdict='?';try{
 if(cli('run','--all','--wait','60000').code)throw Error('not green at first');await wait(1500);
 put('src/built.js','export const v=2;\n');await wait(1000);put('src/built.ts','export const v=1; // edited\n');await wait(500);cli('status','--wait','20000');
 const n0=logs().length;for(let i=0;i<48&&logs().length===n0;i++)await wait(2000);await wait(1000);cli('stop');
 cli('start');
 const asks=[go('run','--all','--wait','60000'),go('run','tests','test/m1.test.ts','--wait','60000'),go('status','--wait','60000','test/m0.test.ts'),go('status','--wait','60000',T)];
 if(mode==='edit'){await wait(150+Math.random()*900);put('src/s2.ts',`import {one} from './core';export const v=one+1;`)}
 if(mode==='kill'){await wait(200+Math.random()*1800);out.push('  killed '+die());await Promise.all(asks);await wait(500);cli('start');asks.splice(0,4,go('run','--all','--wait','60000'),go('run','tests','test/m1.test.ts','--wait','60000'))}
 const [all,m1,m0,t0]=await Promise.all(asks);const end=cli('run','--all','--wait','60000'),st=cli('status');const hand=run('node','node_modules/vitest/vitest.mjs','run');
 const red=[...new Set([...hand.text.matchAll(/FAIL\s+(test\/\w+\.test\.ts)/g)].map(x=>x[1]))].sort(),said=[...new Set([...st.text.matchAll(/FAIL\s+(test\/\w+\.test\.ts)/g)].map(x=>x[1]))].sort();
 const bad=[];if(all.code!==1)bad.push('open run --all exit '+all.code);if(m1.code!==0)bad.push('open run of m1 exit '+m1.code);if(m0&&m0.code!==0)bad.push('open status of m0 exit '+m0.code);if(end.code!==1)bad.push('last run exit '+end.code);
 if(String(red)!==String(said))bad.push(`by hand ${red}, status ${said}`);if(!/all \d+ test files current/.test(st.text))bad.push('not all current at the end');
 verdict=(bad.length?'WRONG '+bad.join('; '):'right, red '+said)+(t0?`; status of t0 exit ${t0.code} at ${t0.ms} ms`:'');
 const fell=logs().filter(x=>/so \d+ more/.test(x)).length;verdict+=`; marks fell ${fell} times`;
}catch(e){verdict='BROKEN '+String(e.message).slice(0,200)}finally{try{cli('stop')}catch{}console.log(`== ${arm} v${v} fall ${mode}: ${verdict}\n${out.join('\n')}\n${logs().map(x=>'    log: '+x).join('\n')}`)}
