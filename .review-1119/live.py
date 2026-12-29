import os,pathlib,subprocess,tempfile,time,json,sqlite3,threading,statistics,shutil,sys
from corpus import fill,keep,P,CUTOFF
BIN=pathlib.Path(sys.argv[1]).resolve();LABEL=sys.argv[2]
NODE=shutil.which('node');BUNDLE=pathlib.Path('plugins/claude-code/dist/cli/squeal.mjs').resolve()
def out(row):print(json.dumps(row),flush=True)
with tempfile.TemporaryDirectory() as td:
 td=pathlib.Path(td);root=td/'repo';root.mkdir(mode=0o700);home=td/'home';home.mkdir(mode=0o700)
 def git(*args):subprocess.run(['git','-C',str(root),*args],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=20)
 git('init','-q')
 (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False},'lint':{'enabled':False},'store':{'retentionDays':7}}))
 test=root/'x.test.mjs'
 test.write_text("import test from 'node:test'; test('live',()=>{});\n")
 git('add','.');git('-c','user.email=t@example.org','-c','user.name=T','commit','-qm','seed')
 (root/'node_modules').mkdir()
 runtime=td/'run';runtime.mkdir(mode=0o700)
 env={**os.environ,'XDG_RUNTIME_DIR':str(runtime),'HOME':str(home),'TMPDIR':str(td),'GIT_NO_REPLACE_OBJECTS':'1'}
 def cli(op,*args,body=None,allow=False):
  cmd=[str(BIN),op,str(root),*map(str,args)]
  r=subprocess.run(cmd,input=body,capture_output=True,env=env,timeout=40)
  if r.returncode and not allow:raise Exception((cmd,r.returncode,r.stdout.decode(),r.stderr.decode()))
  return json.loads(r.stdout)
 cli('init')
 log=open(P/(LABEL+'-daemon.log'),'wb');server=None
 def start():
  global server,inc,reg
  server=subprocess.Popen([str(BIN),'serve',str(root)],env=env,stdout=log,stderr=log)
  deadline=time.monotonic()+25
  while True:
   try:
    ping=cli('ping')
    if ping['lifecycle']=='ready':inc=ping['server'];break
    if server.poll() is not None:raise Exception(('daemon ended before ready',server.returncode))
    if time.monotonic()>deadline:raise Exception(('daemon not ready',ping))
   except Exception:
    if time.monotonic()>deadline:raise
    time.sleep(.1)
  body=b''.join((k+'='+v).encode()+b'\0' for k,v in env.items())
  reg=cli('register',inc,root,home,'/usr/bin/git',NODE,BUNDLE,body=body)['registration']
 def request_baseline():
  deadline=time.monotonic()+40
  while True:
   reply=cli('request',inc,root,reg,'30000','app','x.test.mjs',allow=True)
   if 'error' not in reply:return
   if reply['error']!='Busy' or time.monotonic()>=deadline:raise Exception(('baseline request',reply))
   time.sleep(.1)
 def stop():
  result=cli('shutdown',inc);server.wait(timeout=30)
  out({'kind':'live-shutdown','variant':LABEL,'reply':result})
  return result['writers']['main']['writeMaxHoldUs']
 def db():return sqlite3.connect(root/'.git/squeal-dev/store.sqlite',timeout=5)
 def wait_result(after):
  by=time.monotonic()+40
  while time.monotonic()<by:
   with db() as c:
    row=c.execute("SELECT r.rowid,r.key,r.recorded_at FROM results r JOIN checks ch ON ch.id=r.check_id WHERE ch.full_name='live' AND r.recorded_at>=? ORDER BY r.recorded_at DESC LIMIT 1",(after,)).fetchone()
   if row:return row
   time.sleep(.025)
  raise Exception('no result after edit')
 start()
 # First request is only a baseline. Subsequent edits rely on observation.
 request_baseline()
 first=wait_result(0)
 with db() as c:
  fill(c,8871,rows=400000,wtrees=32,history=1024)
  all_keys=[r[0] for r in c.execute("SELECT DISTINCT key FROM results WHERE key LIKE 'k%' ORDER BY key")]
  keys=[all_keys[round((len(all_keys)-1)*(.5+i/60))] for i in range(25)]
  # A separate registered worktree can begin using the exact candidate keys.
  for i,key in enumerate(keys[:8]):
   c.execute("INSERT INTO test_file_keys(worktree_id,project,path,key,revision) VALUES ('w1','p',?,?,1)",(f'use{i}',key))
  c.commit()
  # Recompute independently in Python, using the wall-clock cutoff for this real run.
  now=int(time.time()*1000);import corpus;corpus.CUTOFF=now-7*86400000
  expected=keep(c)
  protected={r[0]:r[1:] for r in c.execute('SELECT rowid,check_id,key,worktree_id,recorded_at FROM results') if r[2] in expected}
  initial=c.execute('SELECT count(*) FROM results').fetchone()[0]
 out({'kind':'live-seed','variant':LABEL,'initial':initial,'protected':len(protected),'raw':list(protected.items())[:4]})
 latencies=[];locks=[];errors=[];exit_event=threading.Event()
 def other():
  c=db();c.execute('PRAGMA busy_timeout=1000')
  for i,key in enumerate(keys[8:]):
   try:
    c.execute('BEGIN IMMEDIATE')
    at=int(time.time()*1000)
    c.execute("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (?,?,'pass',1,'w1',1,0,'r1',?,?)",(900000+i,key,at,at))
    # Capture the rows this new use protects while our write excludes cleanup.
    for r in c.execute('SELECT rowid,check_id,key,worktree_id,recorded_at FROM results WHERE key=?',(key,)):protected[r[0]]=r[1:]
    c.commit()
   except Exception as e: errors.append(repr(e));c.rollback()
   if exit_event.wait(.2):break
  c.close()
 # Wait until the actual one-minute cleaner starts removing rows.
 deadline=time.monotonic()+180
 while time.monotonic()<deadline:
  with db() as c: count=c.execute('SELECT count(*) FROM results').fetchone()[0]
  if count<initial:break
  time.sleep(.04)
 else:raise Exception('cleaner did not delete')
 out({'kind':'live-cleaning-start','variant':LABEL,'remaining':count})
 th=threading.Thread(target=other);th.start()
 try:
  for i in range(12):
   at=int(time.time()*1000);edit_began=time.monotonic()
   test.write_text("import test from 'node:test'; test('live',()=>{});\n// revision "+str(i)+'\n')
   row=wait_result(at);ms=(time.monotonic()-edit_began)*1000;latencies.append(ms)
   out({'kind':'live-edit','variant':LABEL,'edit':i,'ms':ms,'raw_result':row})
   if i==3:
    th.join(timeout=10)
    locks.append(stop())
    with db() as c: out({'kind':'live-restart-midway','variant':LABEL,'remaining':c.execute('SELECT count(*) FROM results').fetchone()[0]})
    start();request_baseline()
  th.join(timeout=10)
  # Restart preserves the shared hour marker. Remove only our isolated marker
  # so a second actual cleaner cycle can finish within this bounded run.
  with db() as c:c.execute("DELETE FROM meta WHERE key='prune:last-at'");c.commit()
  by=time.monotonic()+180
  while time.monotonic()<by:
   with db() as c:
    corpus.CUTOFF=int(time.time()*1000)-7*86400000
    expected_now=keep(c)
    actual=list(c.execute('SELECT rowid,check_id,key,worktree_id,recorded_at FROM results'))
    due=[r for r in actual if r[2] not in expected_now]
   if not due:break
   time.sleep(.2)
  else:raise Exception(('unfinished cleanup',len(due)))
  with db() as c:
   actual={r[0]:r[1:] for r in c.execute('SELECT rowid,check_id,key,worktree_id,recorded_at FROM results')}
   lost=[(rid,row,actual.get(rid)) for rid,row in protected.items() if actual.get(rid)!=row]
  out({'kind':'live-protection','variant':LABEL,'lost':lost[:10],'protected':len(protected),'remaining':len(actual),'connection_errors':errors})
  assert not lost and not errors
 finally:
  exit_event.set();th.join(timeout=10)
  if server.poll() is None:locks.append(stop())
 out({'kind':'live-summary','variant':LABEL,'edit_median_ms':statistics.median(latencies),'edit_max_ms':max(latencies),'write_max_hold_us':max(locks),'edit_count':len(latencies),'protected_lost':0,'raw_holds_us':locks,'raw_latencies_ms':latencies})
