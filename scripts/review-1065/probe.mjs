// Independent real-Docker edit/repeat probes. Each trial owns its HOME and store.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdirSync, writeFileSync, readFileSync, existsSync, renameSync, unlinkSync, symlinkSync, appendFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
import {Side, sleep} from './side.mjs';

const [group, runner, scenario] = process.argv.slice(2);
const output = resolve('evidence');
mkdirSync(output, {recursive:true});
const image = 'review1065:base';
const docker = (...args) => execFileSync('docker', args, {encoding:'utf8',timeout:30000}).trim();
const rounds = +(process.env.ROUNDS ?? (group === 'A' ? 14 : 10));
const records=[];
const ext = runner === 'pytest' ? 'py' : 'js';
const file = runner === 'pytest' ? 'test_x.py' : 'x.test.js';
const other = runner === 'pytest' ? 'test_y.py' : 'y.test.js';
const pathOf = (root, path) => join(root, path);
const put = (root,path,text) => writeFileSync(pathOf(root,path),text);
const js = runner === 'node-test' ? "const test=require('node:test');" : '';
const plain = (pass, token) => runner === 'pytest'
  ? `def test_it():\n    assert ${pass?'True':'False'}, 'final-${token}'\n`
  : `${js}test('it',()=>{if(!${pass})throw Error('final-${token}')});\n`;

function held(root,token,behavior) {
  const top = JSON.stringify(join(root,'.git','probe'));
  // The repeated run is deliberately capable of a late pass. Its controls are
  // in .git so changing a control does not edit the tracked test inputs.
  if(runner === 'pytest') return `import os,time,pathlib,signal,subprocess\ndef test_it():\n    p=pathlib.Path(${top})\n    n=p/'seen-${token}'\n    if not n.exists():\n        n.touch()\n        assert False, 'first-${token}'\n    ${(behavior==='term'||behavior==='slow')?"signal.signal(signal.SIGTERM, lambda *_: None)":"pass"}\n    ${behavior==='late'?"signal.signal(signal.SIGTERM, lambda *_: (p/'late').write_text('pass'))":"pass"}\n    ${behavior==='fork'?"child=subprocess.Popen(['sh','-c','trap \"\" TERM; sleep 40']); (p/'child').write_text(str(child.pid))":"pass"}\n    (p/'pid').write_text(str(os.getpid()))\n    (p/'entered').touch()\n    end=time.monotonic()+${behavior==='slow'?'3':'15'}\n    while not (p/'go').exists() and time.monotonic()<end: time.sleep(.005)\n`;
  return `${js}const fs=require('node:fs');const cp=require('node:child_process');const p=${top};test('it',async()=>{const n=p+'/seen-${token}';if(!fs.existsSync(n)){fs.writeFileSync(n,'');throw Error('first-${token}');}${behavior==='term'||behavior==='slow'?"process.on('SIGTERM',()=>{});":''}${behavior==='late'?"process.on('SIGTERM',()=>fs.writeFileSync(p+'/late','pass'));":''}${behavior==='fork'?"const c=cp.spawn('sh',['-c','trap \"\" TERM; sleep 40'],{stdio:'ignore'});fs.writeFileSync(p+'/child',String(c.pid));":''}fs.writeFileSync(p+'/pid',String(process.pid));fs.writeFileSync(p+'/entered','');const end=Date.now()+${behavior==='slow'?'3000':'15000'};while(!fs.existsSync(p+'/go')&&Date.now()<end)await new Promise(r=>setTimeout(r,5));});\n`;
}
async function trial(sideName, round) {
  const token=`${group}-${scenario}-${round}-${sideName}`;
  const work=resolve('scratch',token);
  const root=join(work,'repo'); mkdirSync(root,{recursive:true});
  const side=new Side('beta',resolve('installs',sideName),work);
  side.env.SQUEAL_REVIEW_HITS='/tmp/review1065-hits';
  const rec={group,runner,scenario,side:sideName,round,messages:[],checks:[],began:Date.now()};
  let db, request;
  let activeId;
  const known = () => db.prepare("SELECT c.test_path path,k.outcome,k.validity,k.pending_phase FROM known_states k JOIN checks c ON c.id=k.check_id WHERE c.kind='test' ORDER BY c.test_path").all();
  const txs = () => db.prepare("SELECT t.id,c.test_path path,t.kind,t.to_outcome,t.revision FROM transitions t JOIN checks c ON c.id=t.check_id WHERE c.kind='test' ORDER BY t.id").all();
  async function hook(){const text=await side.toolCall('Read',file,root);if(text)rec.messages.push({at:Date.now(),text});return text;}
  async function until(fn,limit=25000){const end=Date.now()+limit;while(Date.now()<end){if(await fn())return;await sleep(10);}throw Error(`deadline ${token}: ${JSON.stringify(db&&known())}`);}
  try {
    execFileSync('git',['init','-q',root]);
    execFileSync('git',['-C',root,'config','user.name','probe']);execFileSync('git',['-C',root,'config','user.email','probe@example.invalid']);
    mkdirSync(join(root,'.git','probe'));
    const config={baseline:{onStart:'lookup-then-run-missing'},coverage:{enabled:false},containers:{api:{image,keyMode:'image-id'}}};
    if(runner==='pytest')config.pytest=[{name:'app',include:['test_*.py'],python:'/opt/venv/bin/python',container:'api'}];
    if(runner==='node-test')config.nodeTest=[{name:'app',include:['*.test.js'],container:'api'}];
    if(runner==='jest')config.jest=[{name:'app',config:'jest.config.js',include:['*.test.js'],container:'api'}];
    put(root,'squeal.config.json',JSON.stringify(config));
    put(root,'.gitignore','node_modules\n__pycache__\n.pytest_cache\n');
    put(root,'package.json','{"name":"probe","private":true}');
    if(runner==='jest'){put(root,'jest.config.js',"module.exports={testEnvironment:'node',testMatch:['**/*.test.js']};");symlinkSync('/opt/deps/node_modules',join(root,'node_modules'));}
    put(root,file,plain(true,token+'initial'));put(root,other,plain(true,token+'other'));
    execFileSync('git',['-C',root,'add','.']);execFileSync('git',['-C',root,'commit','-qm','fixture']);
    const consent=join(side.env.HOME,'.config','squeal');mkdirSync(consent,{recursive:true});
    const consentPath=join(consent,'containers.json');writeFileSync(consentPath,JSON.stringify({allow:{[root]:{enabled:true,targets:['api']}}}));
    rec.start=await side.start(root);
    rec.checks.push(await side.squeal(['start'],{cwd:root}));
    rec.initial=await side.status(root,['--wait','30000',file]);assert.equal(rec.initial.code,0,rec.initial.text);
    db=new DatabaseSync(join(root,'.git','squeal','store.sqlite'),{readOnly:true});
    await hook();
    const txStart=txs().at(-1)?.id??0;
    put(root,file,held(root,token,group==='B'?scenario:'normal'));
    rec.breakAt=Date.now();
    await until(async()=>{await hook();return rec.messages.some(m=>m.text.includes('first-'+token));});
    rec.failureAt=Date.now();
    await until(()=>existsSync(join(root,'.git','probe','entered')));
    rec.enteredAt=Date.now();
    activeId=docker('ps','-q','--filter','label=org.squeal.managed');assert(activeId&&!activeId.includes('\n'),activeId);
    rec.containerBefore=activeId;
    const pids=['pid','child'].filter(p=>existsSync(join(root,'.git','probe',p))).map(p=>readFileSync(join(root,'.git','probe',p),'utf8').trim());
    rec.pids=pids;
    const expectedPass=!(group==='A'&&['second-break','other','undo'].includes(scenario));
    rec.editAt=Date.now();
    if(group==='A'&&scenario==='other') {put(root,other,plain(false,token+'other-final'));put(root,'.git/probe/go','');}
    else if(group==='A'&&scenario==='rename'){renameSync(join(root,file),join(root,'renamed.'+(runner==='pytest'?'py':'test.js')));put(root,runner==='pytest'?'test_renamed.py':'renamed.test.js',plain(true,token));if(runner==='pytest')unlinkSync(join(root,'renamed.py'));}
    else if(group==='A'&&scenario==='delete'){unlinkSync(join(root,file));}
    else if(group==='A'&&scenario==='undo'){const was=readFileSync(join(root,file),'utf8');put(root,file,plain(true,token));await sleep(50);put(root,file,was);put(root,'.git/probe/go','');}
    else {put(root,file,plain(expectedPass,token));if(group==='A'&&scenario==='quick'){await sleep(50);put(root,file,plain(true,token+'second'));}}
    if(group==='A'&&scenario==='named')request=side.status(root,['--wait','30000',file]);
    if(group==='C') {
      if(scenario==='stopped')docker('stop','-t','0',activeId);
      if(scenario==='restarted')docker('restart','-t','0',activeId);
      if(scenario==='replaced'){
        const info=JSON.parse(docker('inspect',activeId))[0];docker('rm','-f',activeId);
        const mounts=info.Mounts.flatMap(m=>['--mount',`type=bind,source=${m.Source},target=${m.Destination}${m.RW?'':',readonly'}`]);
        const labels=Object.entries(info.Config.Labels).flatMap(([k,v])=>['--label',`${k}=${v}`]);
        docker('run','-d','--name',info.Name.slice(1),...labels,...mounts,'--entrypoint','sleep',image,'infinity');
      }
      if(scenario==='retagged')docker('tag','review1065:changed',image);
      if(scenario==='upgraded')docker('exec','--user','0',activeId,'/opt/venv/bin/pip','install','-q','pytest==9.1.1');
      if(scenario==='consent')writeFileSync(consentPath,JSON.stringify({allow:{[root]:{enabled:false,targets:['api']}}}));
    }
    if(group==='C'&&scenario==='consent'){
      await until(async()=>{const s=await side.status(root);rec.withdrawn=s;return /allow-container|consent|refus|not allowed|container.*allow/i.test(s.text);});
      assert(!known().some(k=>k.path===file&&k.outcome==='pass'&&k.validity==='current'));
    }else{
      // Passive hook reads preserve the edit's autonomous scheduling. The final
      // status wait is issued only after its message arrived, except named.
      const target=group==='A'&&scenario==='rename'?(runner==='pytest'?'test_renamed.py':'renamed.test.js'):(group==='A'&&scenario==='other'?other:file);
      await until(async()=>{
        await hook();
        const keys=db.prepare('SELECT path,key,pending FROM test_file_keys').all();
        if(group==='A'&&scenario==='delete')return !keys.some(k=>k.path===file);
        const k=known().find(k=>k.path===target);
        if(!k||k.outcome!==(expectedPass?'pass':'fail')||k.validity!=='current')return false;
        if(group==='A'&&scenario==='undo')return true;
        return txs().some(t=>t.id>txStart&&t.path===target&&t.to_outcome===(expectedPass?'pass':'fail')&&t.revision>0);
      });
      rec.toldAt=Date.now();
      rec.ms=rec.toldAt-rec.editAt;
      rec.final=await side.status(root,['--wait','30000',target]);
      if(!(group==='A'&&scenario==='delete'))assert.equal(rec.final.code,expectedPass?0:1,rec.final.text);
      if(request){rec.named=await request;assert.equal(rec.named.code,expectedPass?0:1,rec.named.text);}
      await sleep(50);await hook();await hook();
      // Compare with a plain runner inside a real container, independent of
      // Squeal's result decoder. A repeat's switch is already open for undo.
      put(root,'.git/probe/go','');
      const cmd=runner==='pytest'?['/opt/venv/bin/python','-m','pytest','-q']:runner==='jest'?['/opt/deps/node_modules/.bin/jest','--runInBand','--no-cache']:['node','--test'];
      try{rec.plain=docker('run','--rm','--mount',`type=bind,source=${root},target=${root}`,'-w',root,image,...cmd);rec.plainCode=0;}
      catch(e){rec.plain=String(e.stdout)+String(e.stderr);rec.plainCode=e.status;}
      // Undo's repeat naturally passes at unchanged bytes. For other, first
      // file flakes to pass, but the unrelated file fails.
      assert.equal(rec.plainCode,(group==='A'&&['second-break','other'].includes(scenario))?1:0,rec.plain);
    }
    rec.known=known();rec.transitions=txs().filter(t=>t.id>txStart);
    const live=docker('ps','-q','--filter','label=org.squeal.managed').split('\n').filter(Boolean);
    rec.survivors=[];
    for(const id of live)for(const pid of pids){try {const cmd=docker('exec',id,'sh','-c',`cat /proc/${pid}/cmdline 2>/dev/null || true`);if(cmd)rec.survivors.push({id,pid,cmd});}catch{}}
    assert.equal(rec.survivors.length,0,JSON.stringify(rec.survivors));
    rec.runs=db.prepare('SELECT revision,end_state,count(*) n FROM runs GROUP BY revision,end_state').all();
    rec.results=db.prepare('SELECT r.revision,r.outcome,c.test_path path FROM results r JOIN checks c ON c.id=r.check_id ORDER BY r.recorded_at').all();
    rec.ok=true;
  }catch(e){rec.error=String(e.stack);rec.ok=false;}
  finally{
    db?.close();
    rec.stop=await side.squeal(['stop'],{cwd:root});
    const left=docker('ps','-aq','--filter','label=org.squeal.managed').split('\n').filter(Boolean);if(left.length)docker('rm','-f',...left);
    if(group==='C'&&scenario==='retagged')docker('tag','review1065:original',image);
    appendFileSync(join(output,'samples.jsonl'),JSON.stringify(rec)+'\n');
    console.log(JSON.stringify({token,ok:rec.ok,ms:rec.ms,error:rec.error}));
  }
  return rec;
}
for(let round=0;round<rounds;round++)for(const side of round%2?['head','base']:['base','head']){
  const rec=await trial(side,round);records.push(rec);
  if(!rec.ok)process.exit(1); // Preserve the first failure; never retry a product miss.
}
if(group==='A' && scenario==='fix' && process.env.COUNTED){
  const rec=await trial('counted',0);assert(rec.ok,rec.error);
  const hits=readFileSync(process.env.COUNTED,'utf8').trim().split('\n').filter(Boolean).length;
  assert(hits>0,'short path never ran');console.log('SHORT_PATH',runner,hits);
}
console.log(`test result: ok. ${records.length} passed; 0 failed;`);
