// Review of 032-1413. A change that makes one test fail, in three moments, then a new daemon: what does it say?
// node moments.mjs <arm> <vitest> <mode: off|live|kill> <kind> [tag]
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,existsSync as exists,cpSync as copy,readdirSync as ls,symlinkSync as link,rmSync as rm,renameSync as mv} from 'node:fs';
import {dirname} from 'node:path';
import {spawnSync} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
const [arm,v,mode,kind,tag='0']=process.argv.slice(2);
const B=process.env.TMPDIR,dir=`${B}/m/${arm}-${v}-${mode}-${kind}-${tag}`,home=dir+'/h',main=dir+'/main';let cwd=main;
mkdir(home,{recursive:true,mode:0o700});mkdir(main);
const env={HOME:home,PATH:process.env.PATH,XDG_RUNTIME_DIR:home,TMPDIR:home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1'};
const run=(bin,...a)=>{const r=spawnSync(bin,a,{cwd,env,encoding:'utf8',timeout:120000});if(r.error)throw r.error;return{code:r.status,text:r.stdout+r.stderr}};
const git=(...a)=>{const r=run('git','-c','user.name=T','-c','user.email=t@example.org',...a);if(r.code)throw Error(r.text);return r.text};
const out=[],say=(...x)=>out.push(x.join(' '));
const put=(p,s)=>{mkdir(dirname(cwd+'/'+p),{recursive:true});write(cwd+'/'+p,s)};
const cli=(...a)=>{const r=run(`${B}/${arm}/squeal`,...a);say(`  [${a.join(' ')}] exit ${r.code}: ${r.text.trim().replaceAll('\n',' | ').slice(0,240)}`);return r};
const plain=()=>{const r=run('node','node_modules/vitest/vitest.mjs','run');say('  vitest by hand: exit '+r.code);return r.code};
const pkgs=()=>{copy(`${B}/v${v}/node_modules`,cwd+'/node_modules',{recursive:true,verbatimSymlinks:true});local()};
const T='test/a.test.ts';
const test=(imp)=>`import {test,expect} from 'vitest';\nimport {one} from '../src/core';\nimport {v} from '${imp}';\ntest('a',()=>expect(one&&v).toBe(1));\n`;
const V=(n)=>`import {one} from '${n===1?'':''}./core';\nexport const v=one&&${n};\n`;
let local=()=>{},change,cfg='',from='../src/built',second=null;
const js=()=>put('src/built.js','export const v=2;\n');
const tree=(n)=>{git('worktree','add','-q','--detach',dir+'/'+n);cwd=dir+'/'+n;pkgs()};
put('package.json','{"name":"p","private":true,"type":"module","devDependencies":{"vitest":"*"}}');
put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},runner:{hostIdleMinutes:1}}));
put('.gitignore','node_modules\nsrc/**/*.js\ndist/\n.env.local\n');
put('src/core.ts','export const one=1;\n');put('src/built.ts',V(1));put('src/bad.ts',V(2));
for(let i=0;i<4;i++)put(`test/m${i}.test.ts`,`import {test,expect} from 'vitest';\nimport {one} from '../src/core';\ntest('m',()=>expect(one).toBe(one));\n`);
const own=(n,x)=>{put(`packages/${n}/package.json`,'{"name":"own","type":"module","main":"index.ts"}');put(`packages/${n}/index.ts`,`export const v=${x};\n`)};
const relink=(at,to)=>{rm(cwd+'/'+at,{force:true});mkdir(dirname(cwd+'/'+at),{recursive:true});link(to,cwd+'/'+at)};
const K={
 shadow(){change=()=>put('src/built.js','export const v=2;\n')},
 index(){rm(cwd+'/src/built.ts');put('src/built/index.ts',`export const v=1;\n`);change=()=>put('src/built/index.js','export const v=2;\n')},
 folderfile(){rm(cwd+'/src/built.ts');put('src/built/index.ts',`export const v=1;\n`);change=()=>put('src/built.ts','export const v=2;\n')},
 nearer(){own('one',1);own('two',2);from='own';local=()=>relink('node_modules/own','../packages/one');change=()=>relink('test/node_modules/own','../../packages/two')},
 relink(){own('one',1);own('two',2);from='own';local=()=>relink('node_modules/own','../packages/one');change=()=>relink('node_modules/own','../packages/two')},
 exports(){own('one',1);put('packages/one/other.ts','export const v=2;\n');from='own';local=()=>relink('node_modules/own','../packages/one');change=()=>put('packages/one/package.json','{"name":"own","type":"module","exports":"./other.ts"}')},
 swap(){rm(cwd+'/src/built.ts');from='../dist/a/b/built';local=()=>{put('dist/a/b/built.ts','export const v=1;\n');put('dist2/a/b/built.js','export const v=2;\n')};put('.gitignore','node_modules\ndist/\ndist2/\n');change=()=>{mv(cwd+'/dist',cwd+'/dist3');mv(cwd+'/dist2',cwd+'/dist');rm(cwd+'/dist3',{recursive:true})}},
 config(){cfg=`resolve:{alias:{'#pick':import.meta.dirname+'/src/built.ts'}},`;from='#pick';change=()=>put('vitest.config.mjs',read(cwd+'/vitest.config.mjs','utf8').replace('built.ts','bad.ts'))},
 configfile(){cfg=`resolve:{alias:{'#pick':import.meta.dirname+(existsSync(import.meta.dirname+'/dist/flag')?'/src/bad.ts':'/src/built.ts')}},`;from='#pick';change=()=>put('dist/flag','')},
 rename(){change=()=>{mv(cwd+'/src/built.ts',cwd+'/src/old.ts');put('src/built.mts','export const v=2;\n')}},
 branch(){change=()=>{git('checkout','-qb','other');rm(cwd+'/src/built.ts');put('src/built/index.ts','export const v=2;\n');git('add','-A');git('commit','-qm','other');git('checkout','-q','main');git('checkout','-q','other')}},
 public(){from='/served.ts';put('served.ts','export const v=1;\n');put('.gitignore','node_modules\npublic/\n');local=()=>put('public/x.txt','');change=()=>put('public/served.ts','export const v=2;\n')},
 remake(){second=()=>tree('two');change=()=>{const at=cwd;cwd=main;git('worktree','remove','--force',at);tree('two');js()}},
 move(){second=()=>tree('two');change=()=>{const at=cwd;cwd=main;git('worktree','move',at,dir+'/three');cwd=dir+'/three';js()}},
 places(){second=()=>{tree('two');js();cli('run','--all','--wait','60000');cli('stop');tree('three')};change=()=>{cwd=main;mv(dir+'/three',dir+'/x');mv(dir+'/two',dir+'/three');mv(dir+'/x',dir+'/two');git('worktree','repair',dir+'/two',dir+'/three');cwd=dir+'/three'}},
};
if(!K[kind])throw Error(kind);K[kind]();
put(T,test(from));
put('vitest.config.mjs',`import {existsSync} from 'node:fs';\nexport default {${cfg}test:{include:['test/**/*.test.ts'],maxWorkers:2}};\n`);
git('init','-qb','main');git('add','-A');git('commit','-qm','i');if(second)second();else pkgs();
const logs=()=>{const d=main+'/.git/squeal';return exists(d)?ls(d,{recursive:true}).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')).filter(x=>x.includes('walks of test')).map(x=>x.slice(x.indexOf('walks of test')+21)):[]};
const edit=()=>put('src/core.ts','export const one=1; // edited\n');
let verdict='?';
try{
 const first=cli('run','--all','--wait','60000');const p0=plain();if(first.code||p0)throw Error('not green at first');
 for(let i=0;i<20&&!logs().some(x=>/stored for other|always made/.test(x));i++)await wait(300);await wait(1200);
 const n=logs().filter(x=>x.includes('stored for')).length;
 if(mode==='off'){cli('stop');change();}
 if(mode==='live'){change();await wait(1200);edit();await wait(500);cli('status','--wait','20000',T);
  for(let i=0;i<46;i++){if(logs().filter(x=>x.includes('stored for')).length>n)break;await wait(2000)}await wait(1000);cli('stop');}
 if(mode==='kill'){change();await wait(1200);edit();await wait(500);cli('status','--wait','20000',T);await wait(Math.random()*1500);
  const pids=ls('/proc').filter(x=>/^\d+$/.test(x)).filter(x=>{try{return read(`/proc/${x}/cmdline`,'utf8').includes('squeal')&&read(`/proc/${x}/environ`,'utf8').includes('HOME='+home+'\0')}catch{return false}});
  say('  killed '+pids.length);for(const p of pids)try{process.kill(+p,'SIGKILL')}catch{}await wait(500);}
 cli('start');await wait(1500);cli('status','--wait','30000');
 const s=cli('status','--wait','30000',T),r=cli('run','--all','--wait','60000'),p=plain();
 if(!p)verdict='SCENE SHOWS NOTHING: vitest passes';else verdict=s.code===0||r.code===0?`WRONG PASS (named exit ${s.code}, all exit ${r.code})`:`right (named ${s.code}, all ${r.code})`;
}catch(e){verdict='BROKEN '+String(e.message).slice(0,200)}finally{try{cli('stop')}catch{}console.log(`== ${arm} v${v} ${mode} ${kind}: ${verdict}\n${out.join('\n')}\n${logs().map(x=>'    log: '+x).join('\n')}`)}
