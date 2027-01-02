import {writeFileSync as write,readFileSync as read,renameSync as mv,symlinkSync as link,existsSync as exists,unlinkSync as unlink,chmodSync} from 'node:fs';
import {join} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
import {setTimeout as delay} from 'node:timers/promises';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
const run=promisify(execFile), scene=process.env.TRIAL;
const dir='assets/cache', deep=dir+'/below.tmp', rules='assets/cache/\nnode_modules/\n*.tmp\nold/\n';
function spec(i,body){return `import {it,expect} from 'vitest';import fs from 'node:fs';import {f} from '../src/m${i}.js';it('read${i}',()=>{expect(f(1)).toBe(${i+2});${body}});\n`}
const list=(path,recursive=false)=>`if(fs.readdirSync('${path}',{recursive:${recursive}}).some(n=>n.endsWith('poison')))throw Error('saw poison '+${JSON.stringify(path)})`;
const file=p=>`expect(fs.readFileSync('${p}','utf8')).toBe('clean')`;
export default {
 files:10,
 write(s){
  s.put('.gitignore',rules);s.put(dir+'/tracked','clean');s.put(deep+'/input','clean');s.put('vitest.config.js',`export default {test:{include:['test/*.test.js'],cache:false}}`);
  const tests=[list(dir)];if(scene==='policy')tests.push(list('assets',true),list(deep),file(deep+'/input'),file(dir+'/tracked'));
  if(scene==='link'){link('assets/cache/below.tmp',join(s.cwd,'alias'));tests.push(file('alias/input'),list('alias'));}
  if(scene==='wait')tests.length=1;
  tests.forEach((v,i)=>s.put(s.test(i),spec(i,v)));
  const log=join(s.side.env.TMPDIR,'git-stats');write(log,'');const git=join(s.side.env.TMPDIR,'git');
  write(git,`#!/bin/sh\ncase " $* " in *' status '*) echo look >> '${log}';; esac\nif test -f '${log}.slow'; then /bin/sleep 0.145; fi\nexec /usr/bin/git "$@"\n`);chmodSync(git,0o755);s.side.env.PATH=s.side.env.TMPDIR+':'+s.side.env.PATH;
 },
 async run(s){
  const {agent:a,cwd,side}=s,arm=s.record.arm;
  const path=p=>join(cwd,p), log=()=>read(join(side.env.TMPDIR,'git-stats'),'utf8').trim().split('\n').filter(Boolean).length;
  const record=(name,obj)=>{s.record.answers.push({name,at:a.time(),...obj});console.log('EVIDENCE',arm,name,JSON.stringify(obj).slice(0,1250));s.kit.save()};
  const state=(name)=>{
   const db=new DatabaseSync(path('.git/squeal/store.sqlite'),{readOnly:true});
   try{db.exec('PRAGMA busy_timeout=1000');const rows=db.prepare(`SELECT t.path,t.key IS NULL AS missing,t.revision,t.pending,group_concat(distinct k.outcome||'/'||k.validity) as result FROM test_file_keys t LEFT JOIN checks c ON t.path=c.test_path LEFT JOIN known_states k ON c.id=k.check_id GROUP BY t.path ORDER BY t.path`).all();record(name,{store:rows.map(r=>[r.path.slice(5,7),r.missing,r.revision,r.pending,r.result]),looks:log()});}finally{db.close()}
  };
  const hand=async name=>{
   const output=join(side.env.TMPDIR,'hand'+Date.now()+'.json');let text;try{text=(await run(process.execPath,['node_modules/vitest/vitest.mjs','run','--reporter=json','--outputFile='+output],{cwd,env:side.env,timeout:30000})).stdout}catch(e){text=e.stdout||''}
   if(exists(output))text=read(output,'utf8');else if(text.startsWith('JSON report written to '))text=read(text.trim().slice(23),'utf8');let cases;try{cases=JSON.parse(text).testResults.map(t=>[t.name.split('/').pop(),t.status]).sort()}catch(e){record(name+' invalid Vitest',{text:text.slice(-1000)});throw e}
   record(name+' hand',{cases});return cases;
  };
  const ask=async (name,args,ms=42000)=>{const {code,text,ms:took}=await side.squeal(args.map(String),{cwd,ms});record(name,{args,code,took,text:text.slice(0,5000)});return code};
  const wait=(name,i,ms=5000)=>ask(name+' m'+i,['status',s.test(i),'--wait',ms]);
  const all=(name,ms=16000)=>ask(name,['run','--all','--wait',ms]);
  const stop=async name=>{const t=Date.now();try{const said=await a.stop();record(name,{ms:Date.now()-t,held:a.holds,said})}catch(e){record(name,{ms:Date.now()-t,error:e.message})}};
  const fault=async (name,ids,ms=7000)=>{state(name+' before');const truth=await hand(name);const codes=await Promise.all(ids.map(i=>wait(name,i,ms)));for (let [n,id] of ids.entries()) {let expected=truth.find(t=>t[0]===s.test(id).split('/').pop())?.[1];if(codes[n]===0&&expected!=='passed'||codes[n]===1&&expected!=='failed')s.kit.wrong(name+' '+id,`code ${codes[n]} actual ${expected}`)}state(name+' after')};
  await a.prompt();await hand('initial');s.row('initial',await all('initial',30000));state('start');
  const measure=async(label,work)=>{const before=s.kit.meter.seconds(),n=log();await work();s.row(label+' cpu',s.kit.meter.seconds()-before);s.row(label+' git status',log()-n)};

  const slow=join(side.env.TMPDIR,'git-stats.slow');
  if(scene!=='normal')write(slow,'');
  let n=0,writer=setInterval(()=>s.put(dir+'/out'+n+++'.tmp','x'),115);
  let press=setInterval(()=>s.put(...s.module(8)),305);
  try {
    await delay(16500);clearInterval(press);await delay(2000);state('writer');
    if(exists(slow))unlink(slow);
    await a.edit(...s.module(0));await delay(1700);await hand('writer');await ask('snapshot',['status',s.test(0)]);state('after edit');
    if(scene==='policy'){
      await a.edit(s.test(5),spec(5,list(dir)));s.put(dir+'/poison','');s.put(deep+'/poison','');s.put(deep+'/input','dirty');s.put(dir+'/tracked','dirty');
      await delay(3200);await fault('spoiled',[0,1,2,3,4,5],3500);
      s.put('.gitignore','node_modules/\nassets/cache/out*.tmp\n');await delay(1700);s.put(dir+'/another/.gitignore','*.made\n');s.put(dir+'/another/.git/HEAD','ref: refs/heads/main\n');
      await delay(1800);await fault('unignored',[0,1,2,3,4,5],3900);
      clearInterval(writer);await delay(220);s.put(deep+'/new/poison','');await delay(9000);await fault('after',[0,1,2,3,4,5],12500);
      for(const path1 of [dir+'/poison',deep+'/poison',deep+'/new/poison'])unlink(path(path1));s.put(dir+'/tracked','clean');s.put(deep+'/input','clean');
    }else{
      const gone=ask('left',['run','--all','--wait',60000],750);
      const clients=[gone,wait('wait',0,4800),all('wait',6500),ask('infinite',['run','--all','--wait'],41000),ask('infinite group',['run','tests',s.test(0),'--wait'],41000),stop('Stop busy')];
      await Promise.all(clients);state('after requests');
      s.put(dir+'/poison','');await delay(1100);await hand('poison');await ask('poison snapshot',['status',s.test(0)]);await stop('Stop poison');
      clearInterval(writer);await delay(9300);await fault('release',[0],12000);await a.prompt();await stop('Stop after');unlink(path(dir+'/poison'));
    }
  }finally{clearInterval(writer);clearInterval(press)}
  await hand('end');s.row('end',await all('end',25000));state('end');
 }
};
