import os,sys,json,sqlite3,subprocess,tempfile,time,random,hashlib,signal,shutil
from pathlib import Path
ROOT=Path.cwd(); BIN=ROOT/'rust/target/debug/squeal'; KIND=sys.argv[1]; rng=random.Random(1131)
def row(**v): print(json.dumps(v),flush=True)
def call(args,root,env,timeout=60):
 return subprocess.run([str(BIN),*args],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
def run_series():
 with tempfile.TemporaryDirectory(prefix='review1131-') as tmp:
  home=Path(tmp); root=home/'repo'; root.mkdir(); other=home/'other'; other.mkdir(); (other/'sentinel').write_text('must stay')
  env=dict(os.environ,HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home)); env.pop('HSQ_TASK_ID',None)
  subprocess.run(['git','init','-q',str(root)],check=True)
  (root/'.gitignore').write_text('node_modules\n.venv\n')
  cfg={'coverage':{'enabled':False},'complexity':{'enabled':False},'baseline':{'onStart':'lookup-then-run-missing'},'store':{'retentionDays':1}}
  if KIND=='node': cfg['nodeTest']=[{'name':'app','include':['*.test.mjs']}]
  if KIND=='jest': cfg['jest']=[{'name':'app','config':'jest.config.cjs'}]; (root/'jest.config.cjs').write_text("module.exports={testMatch:['**/*.test.cjs']}")
  if KIND=='pytest': cfg['pytest']=[{'name':'app','include':['test_*.py'],'python':sys.executable}]
  (root/'squeal.config.json').write_text(json.dumps(cfg)); (root/'package.json').write_text('{}')
  if KIND=='vitest': (root/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs']}}")
  (root/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True)
  ext='test_sample.py' if KIND=='pytest' else ('x.test.cjs' if KIND=='jest' else 'x.test.mjs')
  def write(w,i,fail=False):
   if KIND=='pytest': text=f"def test_probe():\n    print('sample-{i}')\n    assert {not fail}\n"
   elif KIND=='jest': text=f"test('probe',()=>{{console.log('sample-{i}');expect({str(not fail).lower()}).toBe(true)}})"
   else: text=f"import {{test}} from '{'vitest' if KIND=='vitest' else 'node:test'}';test('probe',()=>{{console.log('sample-{i}');{'throw Error(\"failed\")' if fail else ''}}})"
   (w/ext).write_text(text)
  write(root,0)
  for args in [['add','.'],['-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed']]: subprocess.run(['git',*args],cwd=root,check=True)
  peer=home/'peer'; subprocess.run(['git','worktree','add','-q','--detach',str(peer)],cwd=root,check=True); (peer/'node_modules').symlink_to(ROOT/'node_modules',target_is_directory=True)
  daemon=None; log=open(home/'daemon.log','wb'); stats={'series':0,'kills':0,'missing':0,'why_missing':0,'wrong_exit':0,'outside_changed':0,'time_forwards':0,'stable':0}
  def start(extra={}):
   nonlocal daemon
   daemon=subprocess.Popen([str(BIN),'daemon','.'],cwd=root,env=dict(env,**extra),stdout=log,stderr=log); time.sleep(.5); call(['start'],root,env)
  def end(kill=False):
   nonlocal daemon
   if daemon and daemon.poll() is None:
    if kill: daemon.kill()
    else: call(['stop'],root,env)
    try: daemon.wait(timeout=10)
    except subprocess.TimeoutExpired: daemon.kill(); daemon.wait()
   daemon=None
  start()
  try:
   for i in range(80):
    w=rng.choice([root,peer]); fail=rng.random()<.25; write(w,i+1,fail)
    if rng.random()<.2:
     time.sleep(rng.uniform(0,.15)); end(True); stats['kills']+=1; start()
    t=time.monotonic(); out=call(['status',ext,'--wait=15000','--json'],w,env)
    if out.returncode!=int(fail): stats['wrong_exit']+=1
    # Inspect settled output, including the stop boundary every ten sequences.
    if i%10==9: end()
    dbpath=root/'.git/squeal/store.sqlite'
    db=sqlite3.connect(dbpath)
    logs=db.execute("select id,log_dir from runs where end_state is not null").fetchall()
    missing=[id for id,path in logs if path and not Path(path).exists()]; stats['missing']+=len(missing)
    if fail:
     why=call(['why','probe','--include-logs','--json'],w,env)
     try: whydata=json.loads(why.stdout); state=whydata.get('runLog',{}).get('state'); console=whydata.get('runLog',{}).get('console')
     except Exception: state='unparsed'; console=None
     if state in ['pruned','not-vitest','unparsed'] or not console: stats['why_missing']+=1
    if i%10==9:
     # Store remains inspectable on stop; restart each sequence group.
     start()
    stats['series']+=1
    row(part=KIND,sequence=i,root=w.name,expected=int(fail),exit=out.returncode,ms=round(1000*(time.monotonic()-t),2),rows=len(logs),missing=missing)
    db.close()
   end()
   # An actual future-wall-clock daemon pass, no fake monotonic clock.
   fake='/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1'
   if Path(fake).exists(): start({'LD_PRELOAD':fake,'FAKETIME':'+10d','FAKETIME_DONT_FAKE_MONOTONIC':'1'}); time.sleep(8); end(); stats['time_forwards']+=1
   # Stable interoperation on the same store, with the old CLI in foreground.
   stable=ROOT/'stable/plugins/claude-code/dist/cli/squeal.mjs'
   if stable.exists():
    p=subprocess.Popen(['node',str(stable),'daemon','.'],cwd=root,env=env,stdout=log,stderr=log); time.sleep(2)
    out=subprocess.run(['node',str(stable),'status',ext,'--wait=15000','--json'],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=30)
    stop=subprocess.run(['node',str(stable),'stop'],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=20)
    try: p.wait(timeout=10)
    except subprocess.TimeoutExpired: p.kill();p.wait()
    stats['stable']+=1;row(part=KIND,stable_exit=out.returncode,stable_stop=stop.returncode)
   start(); out=call(['status',ext,'--wait=15000','--json'],root,env); end();row(part=KIND,after_stable_exit=out.returncode)
   stats['outside_changed']=int((other/'sentinel').read_text()!='must stay' or len(list(other.iterdir()))!=1)
   db=sqlite3.connect(root/'.git/squeal/store.sqlite'); ids={r[0] for r in db.execute('select id from runs')}; runs=root/'.git/squeal/runs'; orphans=[]
   for p in runs.iterdir() if runs.exists() else []:
    if p.name not in ids and time.time()-p.stat().st_mtime>86400: orphans.append(p.name)
   row(part=KIND,summary=stats,old_orphans=orphans)
   if stats['wrong_exit'] or stats['outside_changed']: raise SystemExit(1)
  finally:
   end(True); log.close()
if KIND in ['node','vitest','jest','pytest']: run_series()
