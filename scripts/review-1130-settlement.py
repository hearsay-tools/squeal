"""Independent failure-to-local-pass scenes, no CLI interception."""
import hashlib,json,os,pathlib,sqlite3,subprocess,tempfile,time
native=os.environ['SQUEAL_BIN'];node=os.environ['SQUEAL_PEER_NODE'];stable=[os.environ['SQUEAL_NODE'],'/tmp/review-stable/plugins/claude-code/dist/cli/squeal.mjs']
totals={v:dict(scenes=0,settled=0,unsettled=0,local_passes=0) for v in ['head','stable']}
for iteration in range(20):
 for version in (['head','stable'] if iteration%2==0 else ['stable','head']):
  command=[native] if version=='head' else stable
  with tempfile.TemporaryDirectory(prefix='review-1130-settle-') as tmp:
   home=pathlib.Path(tmp);repo=home/'repo';repo.mkdir();peer=home/'peer';runtime=home/'runtime';runtime.mkdir(mode=0o700)
   env=dict(os.environ,HOME=tmp,XDG_CONFIG_HOME=str(home/'config'),XDG_RUNTIME_DIR=str(runtime),XDG_CACHE_HOME=str(home/'cache'))
   def run(args,root=repo,timeout=30):return subprocess.run(args,cwd=root,env=env,capture_output=True,text=True,timeout=timeout)
   def git(*args):
    p=run(['git','-c','user.name=probe','-c','user.email=probe@example.invalid',*args]);assert p.returncode==0,p.stderr
   def cli(root,*args):return run([*command,*args],root)
   dbpath=repo/'.git/squeal/store.sqlite';own=hashlib.sha256(str(repo.resolve()).encode()).hexdigest()[:16]
   def rows(sql,args=()):
    with sqlite3.connect(f'file:{dbpath}?mode=ro',uri=True,timeout=1) as db:return db.execute(sql,args).fetchall()
   def wait_file(path,seconds=20):
    deadline=time.monotonic()+seconds
    while not path.exists() and time.monotonic()<deadline:time.sleep(.02)
    assert path.exists(),str(path)
   git('init','-q')
   (repo/'.gitignore').write_text('node_modules/\n')
   config={'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'runner':{'timeoutMs':65000},'nodeTest':[{'name':'app','node':node,'include':['*.test.mjs']}]}
   (repo/'squeal.config.json').write_text(json.dumps(config))
   (repo/'x.test.mjs').write_text("""import test from 'node:test';import {appendFileSync,existsSync} from 'node:fs';import {setTimeout} from 'node:timers/promises';test('x',async()=>{if(process.cwd().endsWith('/peer'))throw Error('peer failed');appendFileSync('../own-starts','start\\n');while(!existsSync('../release'))await setTimeout(10);appendFileSync('../own-passes','pass\\n');});""")
   git('add','.');git('commit','-qm','files');git('worktree','add','-q','--detach',str(peer))
   for root in [repo,peer]:(root/'node_modules').mkdir()
   try:
    p=cli(peer,'start');assert p.returncode==0,(version,p.returncode,p.stdout,p.stderr)
    p=cli(peer,'run','--all','--wait','20000');assert p.returncode==1,(version,p.returncode,p.stdout,p.stderr)
    peer_fail=rows("SELECT count(*) FROM results WHERE outcome='fail'")[0][0];assert peer_fail>0
    cli(peer,'stop','--until-start')
    p=cli(repo,'start');assert p.returncode==0,(version,p.stdout,p.stderr)
    wait_file(home/'own-starts')
    before=cli(repo,'status','--full').stdout
    initial=rows("SELECT c.test_path,s.validity,s.pending_phase,s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND c.kind='file'",[own])
    began=time.monotonic();(home/'release').write_text('go')
    samples=[];settled=False
    while True:
     p=cli(repo,'status','--full');snapshot=cli(repo,'status','--json')
     data=rows("SELECT k.path,k.pending,s.outcome,s.validity,r.outcome FROM test_file_keys k JOIN checks c ON c.project=k.project AND c.test_path=k.path AND c.kind='file' LEFT JOIN known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id LEFT JOIN results r ON r.check_id=c.id AND r.key=k.key WHERE k.worktree_id=?",[own])
     elapsed=int((time.monotonic()-began)*1000)
     header=json.loads(snapshot.stdout);header=header.get('header',header)
     current=header.get('testFileCounts',{}).get('current')==1 and header.get('daemon',{}).get('state')=='alive'
     settled=current and len(data)==1 and data[0][1:] == (None,'pass','current','pass') and (home/'own-passes').exists()
     sample=dict(at_ms=elapsed,rows=data,current=current,status=p.stdout)
     if not samples or sample['rows']!=samples[-1]['rows'] or current!=samples[-1]['current']:samples.append(sample)
     if settled or elapsed>=60000:break
     time.sleep(.2)
    passes=len((home/'own-passes').read_text().splitlines()) if (home/'own-passes').exists() else 0
    totals[version]['scenes']+=1;totals[version]['settled' if settled else 'unsettled']+=1;totals[version]['local_passes']+=passes
    print('RAW_SETTLEMENT '+json.dumps(dict(version=version,iteration=iteration,peer_fail=peer_fail,initial_rows=initial,initial_status=before,settled=settled,elapsed_ms=elapsed,local_passes=passes,samples=samples),sort_keys=True),flush=True)
   finally:
    (home/'release').write_text('go')
    for root in [repo,peer]:
     try:cli(root,'stop','--until-start')
     except subprocess.TimeoutExpired:pass
print('RAW_SETTLEMENT_TOTAL '+json.dumps(totals,sort_keys=True),flush=True)
assert all(t['scenes']==20 and t['unsettled']==0 and t['local_passes']>=20 for t in totals.values()),totals
