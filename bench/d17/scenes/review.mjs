import {writeFileSync as write,readFileSync as read,renameSync as mv,symlinkSync as link,existsSync as exists,unlinkSync as unlink,chmodSync} from 'node:fs';
import {join} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
import {setTimeout as delay} from 'node:timers/promises';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
const run=promisify(execFile), scene=process.env.TRIAL;
const dir='assets/cache', deep=dir+'/below.tmp', rules='*.dir/\nnode_modules/\n*.tmp\nold/\n';
function spec(i,body){return `import {it,expect} from 'vitest';import fs from 'node:fs';import {f} from '../src/m${i}.js';it('read${i}',()=>{expect(f(1)).toBe(${i+2});${body}});\n`}
const list=(path,recursive=false)=>`if(fs.readdirSync('${path}',{recursive:${recursive}}).some(n=>n.endsWith('poison')))throw Error('saw poison '+${JSON.stringify(path)})`;
const file=p=>`expect(fs.readFileSync('${p}','utf8')).toBe('clean')`;
const gap = {
 files:10,
 write(s){
  s.put('.gitignore',rules);s.put(dir+'/tracked','clean');s.put(dir+'/out.dir/first.tmp','clean');s.put('vitest.config.js',`export default {test:{include:['test/*.test.js','assets/**/*.test.js'],cache:false}}`);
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
   try{db.exec('PRAGMA busy_timeout=1000');const rows=db.prepare(`SELECT t.path,t.key IS NULL AS missing,t.revision,t.pending,group_concat(distinct k.outcome||'/'||k.validity) as result FROM test_file_keys t LEFT JOIN checks c ON t.path=c.test_path LEFT JOIN known_states k ON c.id=k.check_id GROUP BY t.path ORDER BY t.path`).all();record(name,{store:rows.map(r=>[r.path,r.missing,r.revision,r.pending,r.result]),looks:log()});}finally{db.close()}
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
  let n=0,writer=setInterval(()=>{s.put(dir+'/out'+n+++'.tmp','x')},115);
  let press=setInterval(()=>s.put(...s.module(8)),305);
  try {
    await delay(16500);clearInterval(press);await delay(2000);state('writer');
    if(exists(slow))unlink(slow);
    if(['fixed','release'].includes(scene)){
      clearInterval(writer);let j=0;
      writer=setInterval(()=>{let k=j++%20; if(k>=10)s.put(dir+'/out'+(k-10)+'.tmp','x');else unlink(path(dir+'/out'+k+'.tmp'))},100);
      await delay(3500);state('fixed');
      s.put('.gitignore','node_modules/\n*.tmp\nold/\n');await delay(4000);state('unignore');
      if(scene==='release'){clearInterval(writer);await delay(4000);state('released');}
      const test=dir+'/out.dir/added.test.js';s.put(test,`import {it} from 'vitest';it('new',()=>{throw Error('new test')})`);
      await delay(3500);state('added');await delay(8500);state('later');await hand('added');await ask('snapshot',['status',test]);
      clearInterval(writer);await delay(3000);state('after');await ask('proof',['status',test,'--wait',6000]);unlink(path(test));
    }else{
      for(let i=0;i<5;i++) {
        if(i){writer=setInterval(()=>s.put(dir+'/out'+n+++'.tmp','x'),115);press=setInterval(()=>s.put(...s.module(8)),305);await delay(4000);clearInterval(press);await delay(1500)}
        await ask('before'+i,['status',s.test(0)]);write(slow,'');clearInterval(writer);await delay(50+i*65);
        const check=ask('edge'+i,['status',s.test(0),'--wait',13000]);await delay(1400);unlink(slow);await check;await delay(3800);state('after'+i);await hand('after'+i);
      }
    }
  }finally{clearInterval(writer);clearInterval(press)}
  await hand('end');s.row('end',await all('end',25000));state('end');
 }
};

const paired = {
 files:10,
 write(s){
  s.put('.gitignore',rules);s.put(dir+'/tracked','clean');s.put(deep+'/input','clean');s.put('vitest.config.js',`export default {test:{include:['test/*.test.js'],cache:false}}`);
  const tests=[list(dir),list('assets',true),list(deep),file(deep+'/input'),file(dir+'/tracked')];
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
  if(scene==='nested'){
   await measure('idle',()=>delay(6000));await measure('edits',async()=>{for(let i=0;i<10;i++){await a.edit(...s.module(9));await wait('edit'+i,9,8000)}}); await hand('edits');
  }
  let n=0,writer,pressure;
  const begin=()=>{writer=setInterval(()=>s.put(dir+'/out'+n+++'.tmp','x'),115)};
  const churn=()=>{pressure=setInterval(()=>s.put(...s.module(8)),305)};
  const end=()=>clearInterval(writer);
  const hide=async(name)=>{begin();churn();await measure(name,()=>delay(15200));clearInterval(pressure);await delay(1200);state(name)};
  try{
   if(scene!=='nested')write(join(side.env.TMPDIR,'git-stats.slow'),'');await hide('writer');await hand('writer');await ask('snapshot',['status',s.test(0)]);
   if(scene==='wait'){
    await a.edit(...s.module(0,true));await delay(1200);state('wait');await hand('wait');
    const gone=ask('left',['run','--all','--wait',60000],750);
    const clients=[gone,wait('wait',0,4000),all('wait',5000),ask('infinite',['run','--all','--wait'],39000),ask('infinite group',['run','tests',s.test(0),'--wait'],39000),stop('Stop busy')];
    await Promise.all(clients);state('after requests');end();await delay(7000);await fault('release',[0]);await a.prompt();await stop('Stop after');await a.edit(...s.module(0));
    for (const ms of [1000,2000,3000]){begin();await delay(4400);end();await delay(ms);state(`pause${ms}`)}await delay(15000);await fault('pauses',[0]);
   }else if(scene==='nested'){
    await a.edit(s.test(5),spec(5,list(dir)));s.put(dir+'/poison','');s.put(dir+'/bad.tmp/poison','');s.put(deep+'/poison','');s.put(deep+'/input','dirty');s.put(dir+'/tracked','dirty');
    await delay(2400);await fault('hidden',[0,1,2,3,4,5],5100);await all('during',3400);await stop('Stop hidden');
    end();await delay(220);s.put(deep+'/new/poison','');await delay(5800);await fault('released',[0,1,2,3,4,5]);await all('released');
    for (const p of [dir+'/poison',dir+'/bad.tmp/poison',deep+'/poison',deep+'/new/poison'])unlink(path(p));s.put(deep+'/input','clean');s.put(dir+'/tracked','clean');await fault('repair',[0,1,2,3,4,5]);
    write(join(side.env.TMPDIR,'git-stats.slow'),'');await hide('policy');s.put('.gitignore','node_modules/\nassets/cache/out*.tmp\nold/\n');await delay(1200);s.put(deep+'/poison','');s.put(deep+'/input','dirty');await delay(2600);await fault('unignore',[1,2,3],4000);end();await delay(7200);await fault('released policy',[1,2,3]);unlink(path(deep+'/poison'));s.put(deep+'/input','clean');
   }else{
    s.put(deep+'/input','dirty');s.put(deep+'/poison','');await delay(1900);await fault('linked',[1,2,3,5,6],3600);
    mv(path(dir),path('old'));await delay(730);mv(path(dir),path('trash.tmp'));mv(path('old'),path(dir));await delay(1200);await fault('back',[1,2,3,5,6],4800);
    end();mv(path(dir),path('old'));s.put(dir+'/tracked','dirty');s.put(deep+'/input','dirty');s.put(deep+'/poison','');await delay(6400);await fault('recreated',[0,1,2,3,4,5,6]);
    await hide('restart');await ask('stop',['stop']);s.put(dir+'/poison','');s.put(deep+'/input','clean');await ask('start',['start']);await delay(3000);await fault('new daemon',[0,1,2,3,4,5],4200);end();await delay(10500);await fault('quiet',[0,1,2,3,4,5,6]);
    unlink(path(dir+'/poison'));unlink(path(deep+'/poison'));s.put(dir+'/tracked','clean');
   }
  }finally{end();clearInterval(pressure)}
  await hand('end');s.row('end',await all('end',25000));state('end');
 }
};

const others = {
 files:10,
 write(s){
  s.put('.gitignore','assets/cache/\n'+rules);s.put(dir+'/tracked','clean');s.put(deep+'/input','clean');s.put('vitest.config.js',`export default {test:{include:['test/*.test.js'],cache:false}}`);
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
      const clients=[gone,wait('wait',0,4800),all('wait',6500),ask('infinite',['run','--all','--wait'],41000),ask('infinite group',['run',scene==='required'?'last':'tests',s.test(0),'--wait'],41000),stop('Stop busy')];
      await Promise.all(clients);state('after requests');
      s.put(dir+'/poison','');await delay(1100);await hand('poison');await ask('poison snapshot',['status',s.test(0)]);await stop('Stop poison');
      clearInterval(writer);await delay(9300);await fault('release',[0],12000);await a.prompt();await stop('Stop after');unlink(path(dir+'/poison'));
    }
  }finally{clearInterval(writer);clearInterval(press)}
  await hand('end');s.row('end',await all('end',25000));state('end');
 }
};

const required={...others, config:()=>({checks:[{name:'last',runner:'vitest',tests:['test/**'],at:'stop'}],stop:{slowWaitMs:4000,maxHolds:1}})};
export default (['fixed','release','straddle'].includes(scene)?gap:['nested','wait','link'].includes(scene)?paired:scene==='required'?required:others);
