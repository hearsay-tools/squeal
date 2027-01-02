// A list that a running session gives after an unseen change, then a restart. usage: node stale.mjs <arm> <vitest> <kind> <tag>
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,existsSync as exists,cpSync as copy,readdirSync as ls,rmSync as rm,symlinkSync as link,realpathSync as real} from 'node:fs';
import {dirname} from 'node:path';
import {spawnSync} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
const [arm,v,kind,tag='0',many=0]=process.argv.slice(2);
const B=process.env.TMPDIR, stable=arm==='stable', dir=`${B}/s/${arm}-${v}-${kind}-${tag}`, home=dir+'/h', one=dir+'/one';let cwd=one;
mkdir(home,{recursive:true,mode:0o700}); mkdir(cwd);
const env={HOME:home,PATH:process.env.PATH,XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1'};
const run=(bin,...a)=>{const r=spawnSync(bin,a,{cwd,env,encoding:'utf8',timeout:60000});if(r.error)throw r.error;return{code:r.status,text:r.stdout+r.stderr}};
const git=(...a)=>{const r=run('git','-c','user.name=T','-c','user.email=t@example.org',...a);if(r.code)throw Error(r.text)};
const out=[];const say=(...x)=>{out.push(x.join(' '));};
const put=(p,s)=>{mkdir(dirname(cwd+'/'+p),{recursive:true});write(cwd+'/'+p,s)};
const cli=(...a)=>{const r=stable?run('node',`${B}/stable-src/plugins/claude-code/dist/cli/squeal.mjs`,...a):run(`${B}/${arm}/squeal`,...a);say(`  [${a.join(' ')}] exit ${r.code}: ${r.text.trim().replaceAll('\n',' | ').slice(0,260)}`);return r};
const plain=()=>{const r=run('node','node_modules/vitest/vitest.mjs','run');say(`  plain vitest: exit ${r.code}`);return r.code};
const T='test/a.test.ts';
const two=kind.endsWith('+two');const k=kind.replace('+two','');
const t=(imp)=>`import {test,expect} from 'vitest';\nimport {v} from '${imp}';\ntest('a',()=>expect(v).toBe(1));\n`;
put('package.json','{"name":"p","private":true,"type":"module","devDependencies":{"vitest":"*"}}');
put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},runner:{hostIdleMinutes:1}}));
put('.gitignore','node_modules\nsrc/*.js\ndist/\n');
put('vitest.config.mjs',`export default {test:{include:['test/**/*.test.ts'],maxWorkers:2}};\n`);
put('src/core.ts','export const one=1;\n');
put('src/built.ts',`import {one} from './core';\nexport const v=one;\n`);
put('test/b.test.ts',`import {test,expect} from 'vitest';\ntest('b',()=>expect(1).toBe(1));\n`);
let later=null,change, edit=()=>put('src/core.ts','export const one=1; // edited\n');
if(k==='beside'){put(T,t('../src/built'));change=()=>put('src/built.js','export const v=2;\n');}
if(k==='beside-own'){put(T,t('../src/built'));change=()=>put('src/built.js','export const v=2;\n');edit=()=>put('src/built.ts',`import {one} from './core';\nexport const v=one; // edited\n`);}
if(k==='beside-test'){put(T,t('../src/built'));change=()=>put('src/built.js','export const v=2;\n');edit=()=>put(T,t('../src/built')+'// edited\n');}
if(k==='clean'){put(T,t('../src/built'));put('src/built.js','export const v=1;\n');change=()=>rm(cwd+'/src/built.js');edit=()=>{put('src/core.ts','export const one=1; // edited\n');put(T,t('../src/built')+'// edited\n')};}
if(k==='control'){put(T,t('../src/built'));change=()=>{};edit=()=>put('src/core.ts','export const one=2;\n');}
// The workspace package has no build yet, so its index counts; then a build makes the entry of its manifest.
if(k.startsWith('dist')){put('packages/own/package.json','{"name":"own","type":"module","main":"dist/index.js"}');put('packages/own/index.js','export const v=1;\n');put(T,t('own').replace("test('a'","import {one} from '../src/core';\ntest('a'"));change=()=>put('packages/own/dist/index.js','export const v=2;\n');}
// A tool writes the tsconfig that ours extends. With verbatimModuleSyntax an import that only types use is loaded.
if(k.startsWith('tsconfig')){put('tsconfig.json','{"extends":"./dist/tsconfig.json"}');put('dist/tsconfig.json','{}');put('src/other.ts','export interface X{a:1}\nexport const x=1;\n');put('src/built.ts',"import {one} from './core';\nimport {x} from './other';\nexport const v=one;\n");put(T,t('../src/built'));
 change=()=>put('dist/tsconfig.json','{"compilerOptions":{"verbatimModuleSyntax":true}}');later=()=>put('src/other.ts',"throw new Error('other');\nexport const x=1;\n");}
// A package is linked to another folder.
if(k.startsWith('link')){for(const [n,x] of [['own',1],['own2',2]]){put(`packages/${n}/package.json`,'{"name":"own","type":"module","main":"index.js"}');put(`packages/${n}/index.js`,`export const v=${x};\n`);}put(T,t('own').replace("test('a'","import {one} from '../src/core';\ntest('a'"));
 change=()=>{rm(cwd+'/node_modules/own');link('../packages/own2',cwd+'/node_modules/own')};}
if(k.endsWith('-add')){const e=edit;edit=()=>{e();put('src/new-file.ts','export const n=1;\n')};}
for(let i=0;i<many;i++)put(`test/m${i}.test.ts`,`import {test,expect} from 'vitest';\nimport {one} from '../src/core';\ntest('m',()=>expect(one).toBe(one));\n`);
git('init','-qb','main');git('add','-A');git('commit','-qm','i');
copy(`${B}/v${v}/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});
if(/^(dist|link)/.test(k))link('../packages/own',cwd+'/node_modules/own');
const state=()=>{cli('status','--wait','20000');cli('status','--wait','20000',T)};
let verdict='?';
// Another worktree of the same commit, with the same ignored file, made later.
async function second(){say('a second worktree');git('add','-A');git('commit','-qm','edit');cwd=dir+'/two';const to=cwd;cwd=one;git('worktree','add','--detach','-q',to);cwd=to;
 copy(`${B}/v${v}/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});change();
 cli('start');await wait(3000);let s;for(let i=0;i<4;i++){s=cli('status','--wait','12000');await wait(4000)}
 const calm=/Known failures: 0; all \d+ test files current/.test(s.text);const p=run('node','node_modules/vitest/vitest.mjs','run',T).code;say('  plain vitest of the test: exit '+p);
 verdict=calm&&p!==0?'SECOND WORKTREE: status says all current, no failure, WRONG':'second worktree: right or not current';
 const n=cli('status','--wait','20000',T);verdict+=n.code===0&&p!==0?'; named WRONG':'; named exit '+n.code;
 const r=cli('run','--all','--wait','30000');verdict+='; run --all exit '+r.code;cli('stop');cwd=one;}
try{
 if(stable){cli('start');await wait(800)}
 say('initial');cli('run','--all','--wait','30000');plain();await wait(1500);
 say('unseen change, then an edit, daemon runs');change();await wait(1500);edit();await wait(500);
 cli('status','--wait','20000','src/core.ts');await wait(2500);plain();
 say('at rest');const logs=()=>{const f=d=>exists(d)?ls(d,{recursive:true}).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')):[];return [...f(one+'/.git/squeal')]};
 if(!stable)for(let i=0;i<50;i++){if(logs().filter(x=>x.includes('stored for other')).length>1)break;await wait(2000)}
 await wait(1000);if(two){await second();}else{say('restart');cli('stop');cli('start');await wait(2500);
 cli('status','--wait','20000');const s=cli('status','--wait','20000',T);const r=cli('run','--all','--wait','30000');const p=plain();
 verdict=(r.code===0&&p!==0)?'WRONG PASS after restart':(s.code===0&&p!==0?'named status wrong':'right');
 if(later){say('a later edit');later();await wait(600);cli('status','--wait','20000');const s2=cli('status','--wait','20000',T);const r2=cli('run','--all','--wait','30000');const p2=plain();verdict=r2.code===0&&p2!==0?'WRONG PASS after a later edit':'right after a later edit'}
 if(k==='clean'){say('built.ts is broken now');put('src/built.ts','export const v=3;\n');await wait(600);cli('status','--wait','20000');const s2=cli('status','--wait','20000',T);const r2=cli('run','--all','--wait','30000');const p2=plain();if(r2.code===0&&p2!==0)verdict='WRONG PASS after an edit';else verdict+=' / after the edit right'}}
 const find=d=>exists(d)?ls(d,{recursive:true}).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')):[];
 say([...find(one+'/.git/squeal'),...find(home)].filter(x=>x.includes('walks of test')).map(x=>'    log: '+x.slice(x.indexOf('walks of test')+20)).join('\n'));
}finally{cli('stop');console.log(`== ${arm} vitest ${v} ${kind}: ${verdict}\n${out.join('\n')}`)}
