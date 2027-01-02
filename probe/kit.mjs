// Review of beta.269 part a: one project, one private home, real commands.
import {mkdirSync as mkdir,writeFileSync as write,readFileSync as read,existsSync as exists,readdirSync as ls,symlinkSync as link,rmSync as rm,renameSync as mv,chmodSync as chmod} from 'node:fs';
import {dirname,join} from 'node:path';
import {spawn,spawnSync} from 'node:child_process';
import {setTimeout as wait} from 'node:timers/promises';
import {DatabaseSync} from 'node:sqlite';
export {wait,exists,read,write,mkdir,rm,mv,link,ls,join};
const ARMS=process.env.ARMS,BASE=process.env.WORK;
let n=0;
const SSH=`#!/bin/sh
set -eu
echo >> "$HOME/asked"
for cmd; do :; done
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
case "$cmd" in *" runner-host "*)
  tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \\([^ ]*\\) .*/\\1/p')
  mkdir -p "$tree"
  [ -d "$tree/.git" ] || git -C "$tree" init -q -b main ;;
esac
exec sh -c "$cmd"
`;
export class Project{
  constructor(tag,vitest){
    this.dir=join(BASE,`p${process.pid}-${n++}`);this.home=join(this.dir,'h');this.main=join(this.dir,'main');this.cwd=this.main;this.tag=tag;this.vitest=vitest;
    mkdir(this.home,{recursive:true,mode:0o700});mkdir(this.main);
    this.env={HOME:this.home,PATH:process.env.PATH,XDG_RUNTIME_DIR:this.home,TMPDIR:this.home,GIT_NO_REPLACE_OBJECTS:'1',NO_COLOR:'1',npm_config_store_dir:process.env.PNPM_STORE??''};
    this.out=[];this.arm=null;
  }
  say(...x){this.out.push(x.join(' '))}
  at(p){return join(this.cwd,p)}
  put(p,s){mkdir(dirname(this.at(p)),{recursive:true});const t=this.at(p)+'.new~';write(join(this.home,'in'),s);mv(join(this.home,'in'),this.at(p));void t}
  run(bin,a,o={}){const t=performance.now(),r=spawnSync(bin,a,{cwd:this.cwd,env:this.env,encoding:'utf8',timeout:120000,...o});if(r.error)throw r.error;return{code:r.status,out:r.stdout,err:r.stderr,ms:Math.round(performance.now()-t)}}
  git(...a){const r=this.run('git',['-c','user.name=T','-c','user.email=t@example.org',...a]);if(r.code)throw Error('git '+a+r.err);return r.out}
  bin(arm=this.arm){return join(ARMS,arm,'squeal')}
  cli(...a){const r=this.run(this.bin(),a);this.say(`  [${this.arm}: ${a.join(' ')}] exit ${r.code} ${r.ms} ms: ${(r.out+r.err).trim().replaceAll('\n',' | ').slice(0,300)}`);return r}
  go(a,input){const bin=this.bin(),cwd=this.cwd;return new Promise(done=>{const t=performance.now(),p=spawn(bin,a,{cwd,env:this.env});let out='',err='';p.stdout.on('data',d=>out+=d);p.stderr.on('data',d=>err+=d);const k=setTimeout(()=>{err+=' HANGS';p.kill('SIGKILL')},100000);
    p.on('close',code=>{clearTimeout(k);done({code,out,err,ms:Math.round(performance.now()-t)})});p.stdin.on('error',()=>{});p.stdin.end(input??'')})}
  // A named or pathless wait, with what it says in JSON.
  async ask(names,limit=40000){const r=await this.go(['status','--json','--wait',String(limit),...names]);let v={};try{v=JSON.parse(r.out)}catch{}
    const s=v.selection??{};const files=Object.fromEntries((s.testFiles??[]).map(f=>[f.path??f.testFile?.path,f.state+(f.result??f.verdict?':'+(f.result??f.verdict):'')]));
    const o={names,code:r.code,ms:r.ms,result:s.result,outcome:s.outcome??v.wait?.outcome,complete:s.complete??v.wait?.complete,paths:(s.paths??[]).map(p=>p.kind).join(),files,open:v.unconfirmedImports??0,untold:v.unconfirmedUntold,rev:v.revision,err:r.err.trim().slice(0,200),v};
    this.say(`  ask ${names.join('+')||'(all)'} -> exit ${o.code} ${o.ms} ms ${o.result} ${o.outcome} complete ${o.complete} kinds ${o.paths} open ${o.open}${o.untold?' untold':''} files ${JSON.stringify(files)} ${o.err}`);return o}
  async hook(event,session,extra={},harness='claude-code'){
    const name={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','post-tool-batch':'PostToolBatch',stop:'Stop','pre-tool-use':'PreToolUse','session-end':'SessionEnd'}[event];
    const r=await this.go(['hook',harness,event],JSON.stringify({session_id:session,cwd:this.cwd,hook_event_name:name,...extra}));
    const text=(r.out+'\n'+r.err).trim();return{event,session,code:r.code,ms:r.ms,text,t:Date.now()}}
  byHand(...files){const r=this.run('node',['node_modules/vitest/vitest.mjs','run',...files]);const t=(r.out+r.err).replace(/\x1b\[[0-9;]*m/g,'');
    return{code:r.code,red:[...new Set([...t.matchAll(/FAIL\s+(?:\|\w+\|\s+)?(test\/[\w./-]+\.test\.ts)/g)].map(m=>m[1]))].sort()}}
  install(offline=true){const r=this.run('pnpm',['install','--frozen-lockfile',...(offline?['--offline']:[]),'--config.confirm-modules-purge=false']);if(r.code)throw Error('pnpm '+r.out+r.err)}
  logs(){const d=this.main+'/.git/squeal';return exists(d)?ls(d,{recursive:true}).map(String).filter(x=>x.endsWith('.log')).flatMap(x=>read(d+'/'+x,'utf8').split('\n')).filter(x=>x.includes('walks of test')).map(x=>x.slice(11,24)+x.slice(x.indexOf('walks of test')+20)):[]}
  pids(){const out=[];const list=spawnSync('ps',['-axo','pid=,command='],{encoding:'utf8'}).stdout.split('\n');for(const l of list){const m=l.match(/^\s*(\d+) (.*)$/);if(!m||+m[1]===process.pid)continue;if(m[2].includes(this.dir+'/')&&!m[2].includes('ps -axo'))out.push([+m[1],m[2].slice(0,160)])}return out}
  kill(){const all=this.pids();for(const[p]of all)try{process.kill(p,'SIGKILL')}catch{}return all.length}
  async marked(ms=12000){const end=Date.now()+ms;while(Date.now()<end){if(this.logs().some(x=>/marked as made here|stored for other|always made/.test(x))){await wait(700);return true}await wait(150)}return false}
  db(){return new DatabaseSync(join(this.main,'.git/squeal/store.sqlite'),{timeout:4000})}
  // whom: node or vitest
  remote(planning,runner='vitest',whenLost='local'){const c=join(this.home,'.config/squeal');mkdir(c,{recursive:true});
    write(join(c,'pools.json'),JSON.stringify({repositories:{[this.main]:{target:'fake',start:'on-demand',runners:[runner],lanes:'all',planning,whenLost,environmentMode:'remote-key',diskCheck:{enabled:false}}}}));
    mkdir(join(this.home,'bin'),{recursive:true});write(join(this.home,'bin/ssh'),SSH);chmod(join(this.home,'bin/ssh'),0o700);this.env.PATH=join(this.home,'bin')+':'+process.env.PATH}
  asked(){return exists(join(this.home,'asked'))?read(join(this.home,'asked'),'utf8').split('\n').length-1:0}
  end(){try{this.run(this.bin(),['stop'])}catch{}return this.kill()}
}
// The project of every scene. price.ts is the bridge whose import list changes.
export const A='test/a.test.ts',B='test/b.test.ts',S='src/price.ts';
export function seed(p,{fillers=12,slow=0,config='',plain=false}={}){
  const V=process.env.V??'5';
  const pkg=JSON.parse(read(join(process.env.TEMPLATE,V,'package.json'),'utf8'));
  p.put('package.json',JSON.stringify(pkg,null,1));p.put('pnpm-lock.yaml',read(join(process.env.TEMPLATE,V,'pnpm-lock.yaml'),'utf8'));
  mkdir(p.at('vendor'),{recursive:true});for(const f of ls(join(process.env.TEMPLATE,V,'vendor')))write(p.at('vendor/'+f),read(join(process.env.TEMPLATE,V,'vendor',f)));
  if(exists(join(process.env.TEMPLATE,V,'pnpm-workspace.yaml')))p.put('pnpm-workspace.yaml',read(join(process.env.TEMPLATE,V,'pnpm-workspace.yaml'),'utf8'));
  p.put('.gitignore','node_modules/\nsrc/**/*.js\ndist/\n');
  p.put('squeal.config.json',JSON.stringify({baseline:{onStart:'lookup-only'},coverage:{enabled:false},complexity:{enabled:false},lint:{enabled:false}}));
  p.put('vitest.config.mjs',`${config.head??''}export default {${config.top??''}test:{include:['test/**/*.test.ts'],setupFiles:['./test/setup.ts'],maxWorkers:2${config.test??''}}};\n`);
  p.put('test/setup.ts',"globalThis.unit=1;\n");
  p.put('src/core.ts','export const one=1;\n');
  p.put('src/list.ts',"import {one} from './core';\nexport const n=one;\n");
  p.put('src/good.ts',"import {one} from './core';\nexport const n=one;// good\n");
  p.put('src/bad.ts',"import {one} from './core';\nexport const n=one+1;// bad\n");
  p.put(S,"export {n} from './list';\n");
  p.put(A,`import {test,expect} from 'vitest';\nimport {n} from '../src/price';\ntest('price',()=>expect(n).toBe(globalThis.unit));\n`);
  p.put(B,`import {test,expect} from 'vitest';\nimport {n} from '../src/list';\ntest('list',async()=>{await new Promise(r=>setTimeout(r,${slow}));expect(n).toBe(globalThis.unit)});\n`);
  p.put('test/r.test.ts',`import {test,expect} from 'vitest';\nimport {rate} from 'rates';\ntest('rate',()=>expect(rate).toBe(1));\n`);
  for(let i=0;i<fillers;i++)p.put(`test/more/m${i}.test.ts`,`import {test,expect} from 'vitest';\nimport {one} from '../../src/core';\ntest('m${i}',async()=>{await new Promise(r=>setTimeout(r,${slow}));expect(one).toBe(globalThis.unit)});\n`);
  p.git('init','-qb','main');p.git('add','-A');p.git('commit','-qm','seed');
}
// Something outside the tree decides where an import leads, and the plugin is slow with it after a change.
export const ROUTE={head:"import fs from 'node:fs';const mode=fs.readFileSync(process.env.HOME+'/route','utf8').trim();\n",top:`plugins:[{name:'book',configResolved(c){const p=c.plugins.find(x=>x.name==='alias');const old=p.resolveId.handler??p.resolveId;p.resolveId=async function(id,...a){if(!id.endsWith('/core'))return old.call(this,id,...a);if(mode!=='base')await new Promise(r=>setTimeout(r,2500));return mode==='bad'&&String(a[0]).endsWith('/list.ts')?import.meta.dirname+'/src/two.ts':import.meta.dirname+'/src/core.ts'}}}],`};
