import os,subprocess,pathlib,time,json,sqlite3,sys,signal
R=pathlib.Path.cwd();side=sys.argv[1];home=pathlib.Path('/tmp/review1131-disk');repo=home/'repo';repo.mkdir();env=dict(os.environ,HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home))
cli=[str(R/'rust/target/debug/squeal')] if side!='stable' else ['node',str(R/'stable/plugins/claude-code/dist/cli/squeal.mjs')]
if side.startswith('cross'):
 temp='/tmp/review1131-other';pathlib.Path(temp).mkdir(exist_ok=True);env.update(HOME=temp,TMPDIR=temp,XDG_RUNTIME_DIR=temp)
subprocess.run(['git','init','-q',str(repo)],check=True)
(repo/'.gitignore').write_text('node_modules\n');(repo/'node_modules').mkdir();(repo/'package.json').write_text('{}');(repo/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-only'}}));(repo/'x.test.mjs').write_text("import {test} from 'node:test';test('disk',()=>{});")
for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]:subprocess.run(['git',*args],cwd=repo,check=True)
log=open('/tmp/review1131-disk-daemon.log','wb');p=subprocess.Popen(cli+['daemon','.'],cwd=repo,env=env,stdout=log,stderr=log,start_new_session=True)
def call(args,timeout=40):return subprocess.run(cli+args,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
try:
 time.sleep(1);start=call(['start']);warm=call(['status','x.test.mjs','--wait=15000','--json'])
 with open(home/'filler','wb') as f:
  for _ in range(40 if side=='cross-fail' else 20):f.write(b'x'*1024*1024)
 free_before=os.statvfs(home).f_bavail*os.statvfs(home).f_frsize
 (repo/'x.test.mjs').write_text("import {test} from 'node:test';test('disk',()=>{for(let i=0;i<32;i++)console.log('x'.repeat(1024*1024))});")
 out=call(['status','x.test.mjs','--wait=15000','--json']);free_after=os.statvfs(home).f_bavail*os.statvfs(home).f_frsize
 db=sqlite3.connect('file:'+str(repo/'.git/squeal/store.sqlite')+'?mode=ro',uri=True);runs=db.execute('select id,log_dir,end_state from runs order by rowid').fetchall();db.close();log.flush()
 print(dict(side=side,start=start.returncode,warm=warm.returncode,exit=out.returncode,free_before=free_before,free_after=free_after,runs=[(id,pathlib.Path(path).exists(),state) for id,path,state in runs],daemon=pathlib.Path('/tmp/review1131-disk-daemon.log').read_text()[-800:]),flush=True)
 assert start.returncode==warm.returncode==out.returncode==0
 assert p.poll() is None and len(runs)>=2 and runs[-1][2]=='completed',runs
 last=repo/'.git/squeal/runs'/runs[-1][0]
 if side=='cross-fail':
  assert not last.exists() and free_after>=free_before-1048576
  assert "No space left on device" in pathlib.Path("/tmp/review1131-disk-daemon.log").read_text()
 else:
  assert (last/'node-test/app/events-0.ndjson').stat().st_size>=32*1024*1024
 (repo/'x.test.mjs').write_text("import {test} from 'node:test';test('disk after',()=>{});")
 assert call(['status','x.test.mjs','--wait=15000','--json']).returncode==0
 print('result, follow-up, and log checks passed', flush=True)
 call(["stop"],timeout=20)
finally:
 try:os.killpg(p.pid,signal.SIGKILL)
 except ProcessLookupError:pass
 p.wait();log.close()
