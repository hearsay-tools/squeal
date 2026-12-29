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
  if(runner === 'pytest') return `import os,time,pathlib,signal,subprocess\ndef failure():\n    assert False, 'first-${token}'\ndef test_it():\n    p=pathlib.Path(${top})\n    n=p/'seen-${token}'\n    if not n.exists():\n        n.touch()\n        failure()\n    ${(behavior==='term'||behavior==='slow')?"signal.signal(signal.SIGTERM, lambda *_: None)":"pass"}\n    ${behavior==='late'?"signal.signal(signal.SIGTERM, lambda *_: (p/'late').write_text('pass'))":"pass"}\n    ${behavior==='fork'?"child=subprocess.Popen(['bash','-c','trap \"\" TERM; exec -a REVIEW1065_CHILD sleep 40']); (p/'child').write_text(str(child.pid))":"pass"}\n    (p/'pid').write_text(str(os.getpid()))\n    (p/'entered').touch()\n    end=time.monotonic()+${behavior==='slow'?'3':'15'}\n    while not (p/'go').exists() and time.monotonic()<end: time.sleep(.005)\n    ${scenario==='undo'?'failure()':'assert True'}\n`.replaceAll('REVIEW1065_CHILD',token);
  return `${js}const fs=require('node:fs');const cp=require('node:child_process');const p=${top};${group!=='A'||scenario!=='other'?`process.title='review1065-${token}';`:''}test('it',async()=>{const fail=()=>{throw Error('first-${token}')};const n=p+'/seen-${token}';if(!fs.existsSync(n)){fs.writeFileSync(n,'');fail();}${behavior==='term'||behavior==='slow'?"process.on('SIGTERM',()=>{});":''}${behavior==='late'?"process.on('SIGTERM',()=>fs.writeFileSync(p+'/late','pass'));":''}${behavior==='fork'?"const c=cp.spawn('bash',['-c','trap \"\" TERM; exec -a REVIEW1065_CHILD sleep 40'],{stdio:'ignore'});fs.writeFileSync(p+'/child',String(c.pid));":''}fs.writeFileSync(p+'/pid',String(process.pid));fs.writeFileSync(p+'/entered','');const end=Date.now()+${behavior==='slow'?'3000':'15000'};while(!fs.existsSync(p+'/go')&&Date.now()<end)await new Promise(r=>setTimeout(r,5));${scenario==='undo'?'fail();':''}});\n`.replaceAll('REVIEW1065_CHILD',token);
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
    put(root,file,held(root,token,group==='B'?scenario:(group==='C'?'term':'normal')));
    rec.breakAt=Date.now();
    await until(async()=>{await hook();return rec.messages.some(m=>m.text.includes('first-'+token));});
    rec.failureAt=Date.now();
    await until(()=>existsSync(join(root,'.git','probe','entered')));
    rec.enteredAt=Date.now();
    activeId=docker('ps','-q','--filter','label=org.squeal.managed');assert(activeId&&!activeId.includes('\n'),activeId);
    rec.containerBefore=activeId;
    const pids=['pid','child'].filter(p=>existsSync(join(root,'.git','probe',p))).map(p=>readFileSync(join(root,'.git','probe',p),'utf8').trim());
    rec.pids=pids;
    const heldRun=db.prepare('SELECT id FROM runs WHERE end_state IS NULL ORDER BY started_at DESC LIMIT 1').get()?.id;
    rec.heldRun=heldRun;
    rec.beforeEditRevision=db.prepare('SELECT max(number) n FROM revisions').get().n;
    const editTxStart=txs().at(-1)?.id??0;
    const expectedPass=!(group==='A'&&['second-break','other','undo'].includes(scenario));
    const changeContainer=()=>{
      rec.containerChangeAt=Date.now();
      if(scenario==='stopped')docker('stop','-t','0',activeId);
      if(scenario==='restarted'){try{rec.restartReply=docker('restart','-t','0',activeId);}catch(e){if(!String(e.stderr).includes('marked for removal'))throw e;rec.restartRace=String(e.stderr);}}
      if(scenario==='replaced'){
        const info=JSON.parse(docker('inspect',activeId))[0];docker('rm','-f',activeId);
        const labels=Object.entries(info.Config.Labels).flatMap(([k,v])=>['--label',`${k}=${v}`]);
        docker('run','-d','--name',info.Name.slice(1),...labels,'--mount',`type=bind,source=${root},target=${root}`,'--entrypoint','sleep',image,'infinity');
      }
      if(scenario==='retagged')docker('tag','review1065:changed',image);
      if(scenario==='upgraded')docker('exec','--user','0',activeId,'/opt/venv/bin/pip','install','-q','pytest==9.2.0');
      if(scenario==='consent')writeFileSync(consentPath,JSON.stringify({allow:{[root]:{enabled:false,targets:['api']}}}));
      rec.containerChangeEndedAt=Date.now();
    };
    if(group==='C'){rec.changePhase=round%2?'after':'before';if(rec.changePhase==='before')changeContainer();}
    rec.editAt=Date.now();
    if(group==='A'&&scenario==='other') {put(root,other,plain(false,token+'other-final'));put(root,'.git/probe/go','');}
    else if(group==='A'&&scenario==='rename'){unlinkSync(join(root,file));put(root,runner==='pytest'?'test_renamed.py':'renamed.test.js',plain(true,token));}
    else if(group==='A'&&scenario==='delete'){unlinkSync(join(root,file));}
    else if(group==='A'&&scenario==='undo'){const was=readFileSync(join(root,file),'utf8');put(root,file,plain(true,token));await sleep(50);put(root,file,was);put(root,'.git/probe/go','');}
    else {put(root,file,plain(expectedPass,token));if(group==='A'&&scenario==='quick'){await sleep(50);put(root,file,plain(true,token+'second'));}}
    if(group==='A'&&scenario==='named')request=side.status(root,['--wait','30000',file]);
    if(group==='C'&&rec.changePhase==='after')changeContainer();
    if(group==='C'&&scenario==='consent'){
      await until(async()=>{const s=await side.status(root);rec.withdrawn=s;return s.text.includes('--allow-container');});
      assert(!known().some(k=>k.path===file&&k.outcome==='pass'&&k.validity==='current'));
    }else{
      // Passive hook reads preserve the edit's autonomous scheduling. The final
      // status wait is issued only after its message arrived, except named.
      const target=group==='A'&&scenario==='rename'?(runner==='pytest'?'test_renamed.py':'renamed.test.js'):(group==='A'&&scenario==='other'?other:file);
      const deliveryKind=(group==='A'&&['delete','rename'].includes(scenario))?'RESOLVED':expectedPass?'PASS':'FAIL';
      const deliveryPath=(group==='A'&&['delete','rename'].includes(scenario))?file:target;
      const delivered=()=>rec.messages.some(m=>m.at>=rec.editAt
        &&m.text.split('\n').some(l=>l.startsWith(deliveryKind+'  [app] '+deliveryPath+' >'))
        &&(expectedPass||deliveryKind==='RESOLVED'||m.text.includes('final-'+token)));
      await until(async()=>{
        await hook();
        // Observe the hook every 10 ms until it tells this edit. A current
        // old outcome alone cannot send the loop into a blocking status call.
        if(!(group==='A'&&scenario==='undo')&&!delivered())return false;
        const keys=db.prepare('SELECT path,key,pending FROM test_file_keys').all();
        if(group==='A'&&scenario==='delete')return !keys.some(k=>k.path===file);
        const k=known().find(k=>k.path===target);
        if(!k||k.outcome!==(expectedPass?'pass':'fail')||k.validity!=='current')return false;
        if(group==='A'&&scenario==='second-break')return txs().some(t=>t.id>editTxStart&&t.path===target&&t.kind==='fail-changed'&&t.revision>rec.beforeEditRevision);
        if(group==='A'&&['undo','rename'].includes(scenario))return true;
        return txs().some(t=>t.id>editTxStart&&t.path===target&&t.to_outcome===(expectedPass?'pass':'fail')&&t.revision>rec.beforeEditRevision);
      });
      rec.currentAt=Date.now();
      rec.final=await side.status(root,['--wait','30000',target]);
      if(!(group==='A'&&scenario==='delete'))assert.equal(rec.final.code,expectedPass?0:1,rec.final.text);
      if(request){rec.named=await request;assert.equal(rec.named.code,expectedPass?0:1,rec.named.text);}
      await sleep(100);await hook();await hook();
      const targetLines=(path,kind)=>rec.messages.filter(m=>m.at>=rec.editAt&&m.text.split('\n').some(l=>l.startsWith(kind+'  [app] '+path+' >')));
      const messagesForFinal=targetLines((group==='A'&&['delete','rename'].includes(scenario))?file:target,(group==='A'&&['delete','rename'].includes(scenario))?'RESOLVED':expectedPass?'PASS':'FAIL');
      if(!(group==='A'&&scenario==='undo')){
        assert.equal(messagesForFinal.length,1,'final message exactly once: '+JSON.stringify(rec.messages));
        rec.toldAt=messagesForFinal[0].at;rec.ms=rec.toldAt-rec.editAt;
      }else{
        // Same bytes and still failing: no new outcome and no late flake pass.
        assert.equal(targetLines(file,'PASS').length,0,'undo leaked a pass');
        assert.equal(targetLines(file,'FAIL').length,0,'undo repeated its failure');
        rec.ms=null;
      }
      if(group==='A'&&scenario==='other'){
        assert.equal(targetLines(file,'PASS').length,1,'unrelated edit lost the real flake');
        assert(rec.messages.some(m=>m.at>=rec.editAt&&m.text.includes('Flaky: FAIL -> PASS')));
      }else if(group==='A'&&['delete','rename'].includes(scenario)){
        assert.equal(targetLines(file,'PASS').length,0,'removed file leaked a pass');
      }
      if(!['other','undo'].includes(scenario)&&heldRun){
        assert.equal(db.prepare('SELECT count(*) n FROM results WHERE run_id=?').get(heldRun).n,0,'cut repeat saved a late result');
      }

      // Compare with a plain runner inside a real container, independent of
      // Squeal's result decoder. A repeat's switch is already open for undo.
      put(root,'.git/probe/go','');
      const cmd=runner==='pytest'?['/opt/venv/bin/python','-m','pytest','-q']:runner==='jest'?['/opt/deps/node_modules/.bin/jest','--runInBand','--no-cache']:['node','--test'];
      try{rec.plain=docker('run','--rm','--mount',`type=bind,source=${root},target=${root}`,'-w',root,image,...cmd);rec.plainCode=0;}
      catch(e){rec.plain=String(e.stdout)+String(e.stderr);rec.plainCode=e.status;}
      // Undo's repeat naturally passes at unchanged bytes. For other, first
      // file flakes to pass, but the unrelated file fails.
      assert.equal(rec.plainCode,(group==='A'&&['second-break','other','undo'].includes(scenario))?1:0,rec.plain);
    }
    rec.known=known();rec.transitions=txs().filter(t=>t.id>txStart);
    const survivors=()=>{
      const live=docker('ps','-q','--filter','label=org.squeal.managed').split('\n').filter(Boolean);
      const found=[];
      for(const id of live){
        try{
          const entries=docker('exec',id,'sh','-c','for p in /proc/[0-9]*/cmdline; do printf "%s " "$p"; tr "\\000" " " < "$p" 2>/dev/null; echo; done').split('\n');
          for(const line of entries)if(!line.includes(' runner-host ')&&!line.includes('warm-worker.cjs')&&(line.includes('review1065-'+token)||line.includes(' '+token+' ')||(id===activeId&&scenario!=='other'&&pids.some(pid=>line.startsWith('/proc/'+pid+'/')))))found.push({id,line});
        }catch{}
      }
      return found;
    };
    // Consent can be refused before the previous cut has drained.
    if(group==='C'&&scenario==='consent')await until(()=>survivors().length===0,10000);
    rec.survivors=survivors();assert.equal(rec.survivors.length,0,JSON.stringify(rec.survivors));
    if(group==='B'){
      await sleep(5000);await hook();rec.survivorsAfterFiveSeconds=survivors();
      assert.equal(rec.survivorsAfterFiveSeconds.length,0,JSON.stringify(rec.survivorsAfterFiveSeconds));
      assert.equal(db.prepare('SELECT count(*) n FROM results WHERE run_id=?').get(heldRun).n,0,'late store write');
      const passes=rec.messages.filter(m=>m.at>=rec.editAt&&m.text.split('\n').some(l=>l.startsWith('PASS  [app] '+file+' >')));
      assert.equal(passes.length,1,'late duplicate delivery');
    }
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
if(process.env.COUNTED){
  const before=readFileSync(process.env.COUNTED,'utf8').trim().split('\n').filter(Boolean).length;
  const rec=await trial('counted',0);assert(rec.ok,rec.error);
  const hits=readFileSync(process.env.COUNTED,'utf8').trim().split('\n').filter(Boolean).length-before;
  appendFileSync(join(output,'counter.jsonl'),JSON.stringify({group,runner,scenario,hits})+'\n');
  if(runner==='pytest'&&group==='A'&&scenario==='fix')assert(hits>0,'short path never ran');
  console.log('SHORT_PATH',runner,group,scenario,hits);
}
if(group==='B'&&rounds>1){
  const upper=xs=>xs.sort((a,b)=>a-b)[Math.floor(xs.length/2)];
  const base=upper(records.filter(r=>r.side==='base').map(r=>r.ms));
  const head=upper(records.filter(r=>r.side==='head').map(r=>r.ms));
  console.log('B_TIMING',JSON.stringify({runner,scenario,base,head,delta:head-base,ratio:head/base}));
  // Scheduling noise below 100 ms is not a clearly longer wait. Retain every
  // raw pair, as required; never rerun a cell that crosses this bound.
  assert(head<=base+100,`cleanup regressed by ${head-base} ms`);
}
if(group==='A'&&scenario==='second-break'&&rounds===30){
  const upper=xs=>xs.sort((a,b)=>a-b)[Math.floor(xs.length/2)];
  const base=upper(records.filter(r=>r.side==='base').map(r=>r.ms));
  const head=upper(records.filter(r=>r.side==='head').map(r=>r.ms));
  console.log('SECOND_BREAK_TIMING',JSON.stringify({runner,base,head,delta:head-base}));
  assert(head<=base+40,`normal-use second-break regressed by ${head-base} ms`);
}
console.log(`test result: ok. ${records.length} passed; 0 failed;`);
