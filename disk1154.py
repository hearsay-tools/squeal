import sys,os,time,pathlib,subprocess,sqlite3,shutil,tempfile,hashlib,random,json,fcntl,contextlib
P=pathlib.Path; original=P.cwd();shard=int(sys.argv[1]); trial=P(tempfile.mkdtemp(dir='/tmp',prefix='check-'));root=trial/'r';root.mkdir()
dbdir=root/'.git/squeal';main=dbdir/'store.sqlite';mark=dbdir/'store.sqlite.check-failed';runfile=original/'evidence.jsonl'
binaries={'stable':['node',str(original/'stable/plugins/claude-code/dist/cli/squeal.mjs')],'new':[str(original/'squeal')]}
env=dict(PATH=os.environ['PATH'],HOME=str(trial),XDG_RUNTIME_DIR=str(trial),TMPDIR=str(trial),XDG_CONFIG_HOME=str(trial/'c'),SQUEAL_RUNNER_HOST=str(original/'plugins/claude-code/dist/cli/squeal.mjs'))
def emit(**v):
 with runfile.open('a') as f:print(json.dumps(v),file=f)
def run(who,*args):
 try:
  x=subprocess.run(binaries[who]+list(args),cwd=root,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=28)
  return [x.returncode,(x.stdout+x.stderr)[:510]]
 except subprocess.TimeoutExpired:return [124,'timeout']
def test(name):
 (root/'x.test.mjs').write_text("import t from 'node:test';t('pass-%s',()=>{});t('fail-%s',()=>{throw Error('real failure %s')});"%(name,name,name))
def until(fn,limit):
 end=time.monotonic()+limit
 while time.monotonic()<end:
  if fn():return True
  time.sleep(.045)
 return False
def quiet():
 try:
  with (dbdir/'daemon-lifetime.lock').open('rb') as guard:fcntl.flock(guard,fcntl.LOCK_EX|fcntl.LOCK_NB)
 except FileNotFoundError:pass
 except BlockingIOError:return False
 return True
def rows(name):
 try:
  with contextlib.closing(sqlite3.connect(f'file:{main}?mode=ro',uri=True,timeout=.1)) as db:
   answer=db.execute('SELECT c.full_name,r.outcome FROM results r JOIN checks c ON c.id=r.check_id').fetchall()
   return all(any(out==value and value+'-'+name in check for check,out in answer) for value in ['pass','fail'])
 except sqlite3.Error:return False
def saved():return [p for p in dbdir.glob('store.sqlite.corrupt-*') if not p.name.endswith(('-wal','-shm','-journal','.check-failed'))]
def reset():
 assert quiet();shutil.rmtree(dbdir);dbdir.mkdir(mode=0o700)
 for file,content in snap.items():(dbdir/file).write_bytes(content)
 test('seed')
def trial_one(side,i,damaged):
 reset();main.write_bytes(damaged);d={'first':run(side,'start')};until(lambda:saved() or mark.exists(),3)
 if mark.exists() or d['first'][0]!=0:
  if side=='new':until(quiet,6)
  else:time.sleep(.35)
  d['second']=run(side,'start')
 d['archived']=len(saved());d['match']=[p.read_bytes()==damaged for p in saved()];d['correct']=False
 if d.get('second',d['first'])[0]==0:
  if d['archived']:d['original']=until(lambda:rows('seed'),6)
  name='after'+str(i);test(name);d['changed']=until(lambda:rows(name),8);d['status']=run(side,'status');d['correct']=d.get('original',True) and d['changed'] and 'fail-'+name in d['status'][1]
 run(side,'stop');assert until(quiet,6);return d
subprocess.run(['git','init','-q',str(root)],check=True);(root/'squeal.config.json').write_text(json.dumps({'node':'session','nodeTest':[{'name':'app','include':['*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}));test('seed')
start=run('new','start');assert start[0]==0 and until(lambda:rows('seed'),12),start
assert run('new','stop')[0]==0;assert until(quiet,6)
with contextlib.closing(sqlite3.connect(main)) as db:
 db.executemany('insert into meta values (?,?)',[(f'pad{i}','y'*4096) for i in range(24)]);db.execute("delete from meta where key like 'store.full-check%'");db.commit();db.execute('pragma wal_checkpoint(TRUNCATE)');assert db.execute('pragma integrity_check').fetchall()==[('ok',)]
snap={p.name:p.read_bytes() for p in dbdir.glob('*.sqlite')};clean=snap['store.sqlite'];n=len(clean)//4096
print('seed',len(clean),flush=True);failures=[]
for i in range(shard,200,4):
 rng=random.Random(74183400+i);style=['zeros','random','swap','random','random'][i%5]
 for attempt in range(150):
  data=bytearray(clean);page=39 if i==1 and attempt==0 else rng.randrange(1,n);p=4096*page
  if style=='swap':
   q=4096*rng.randrange(1,n);data[p:p+4096],data[q:q+4096]=data[q:q+4096],data[p:p+4096]
  else:data[p:p+4096]=rng.randbytes(4096) if style=='random' else bytes(4096)
  tmp=trial/'oracle';tmp.write_bytes(data)
  try:
   with contextlib.closing(sqlite3.connect(tmp)) as db:oracle=db.execute('pragma integrity_check(1)').fetchone()[0]
   if oracle!='ok':break
  except sqlite3.Error as e:
   oracle=str(e)
   if getattr(e,'sqlite_errorcode',0)&255 in (11,26):break
 else:raise AssertionError(i)
 results={k:trial_one(k,i,data) for k in ('stable','new')};bad=(results['stable']['correct'] and not results['new']['correct']) or results['new']['archived']>1
 if bad:failures.append(i)
 print(i,page,style,[(a['correct'],a['archived'],a['match']) for a in results.values()],flush=True)
 emit(i=i,page=page,style=style,oracle=oracle,hash=hashlib.sha256(data).hexdigest(),block=bad,**results)
print('BLOCKERS',failures);assert not failures
