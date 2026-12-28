import os,sys,json,time,subprocess,tempfile,pathlib,sqlite3,signal,shutil,threading,statistics,random
P=pathlib.Path
BASE=P(os.environ.get('REVIEW_BASE','/tmp/review'))
TMP=P(tempfile.mkdtemp(prefix='ps-review-',dir='/tmp/review'))
home=TMP/'home'; home.mkdir(); runtime=TMP/'run'; runtime.mkdir()
env={k:v for k,v in os.environ.items() if k in ('PATH','LD_LIBRARY_PATH')}
env.update(HOME=str(home),XDG_RUNTIME_DIR=str(runtime),TMPDIR=str(TMP),SQUEAL_RUNNER_HOST=str(BASE/'head/plugins/claude-code/dist/cli/squeal.mjs'),GIT_NO_REPLACE_OBJECTS='1')
install=home/'versions/0.2.0-beta.242/bin'; install.mkdir(parents=True)
exe=install/'squeal'; exe.symlink_to(BASE/'head-bin')
root=TMP/'app'; root.mkdir()
children=[]; results={}; raw=[]
def cmd(args,cwd=None,ok=True,timeout=20):
 p=subprocess.run([str(x) for x in args],cwd=cwd or TMP,env=env,capture_output=True,text=True,timeout=timeout)
 if ok and p.returncode: raise RuntimeError((args,p.returncode,p.stdout[-2000:],p.stderr[-2000:]))
 return p

def wait(f,why):
 end=time.monotonic()+20
 while time.monotonic()<end:
  if f(): return
  time.sleep(.025)
 raise RuntimeError('timeout '+why)

def launch():
 log=open(TMP/'daemon.log','a')
 p=subprocess.Popen([str(exe),'--serve-live',str(root/'.git')],cwd=root,env=env,stdout=log,stderr=log); children.append(p)
 wait(lambda:any(runtime.rglob('*.sock')) and p.poll() is None,'daemon socket')
 # Readiness is checked by the following joining command, which already retries boundedly.
 time.sleep(.2)
 return p

def held(p):
 out=[]
 try:
  for fd in (P('/proc')/str(p.pid)/'fd').iterdir():
   try: s=os.readlink(fd)
   except OSError: continue
   if '/squeal/locks/' in s and s.endswith('.sqlite'): out.append(s)
 except FileNotFoundError: pass
 return sorted(set(out))

def stored(expected):
 try:
  db=sqlite3.connect('file:'+str(root/'.git/squeal/store.sqlite')+'?mode=ro',uri=True,timeout=.1)
  names={r[0] for r in db.execute('select root from worktrees')}; db.close()
  return set(map(str,expected)).issubset(names)
 except sqlite3.Error: return False

def rows(j,p):
 return [d for r in j['repositories'] for d in r['daemons'] if d['pid']==p.pid]

def ps(binary=exe,full=False):
 begin=time.monotonic(); p=cmd([binary,'ps','--json']+(['--full'] if full else []),ok=False,timeout=4)
 elapsed=time.monotonic()-begin
 assert p.returncode in (0,1),(p.returncode,p.stderr)
 return json.loads(p.stdout),elapsed,p.returncode

def check(p,expected,counts=None):
 j,elapsed,code=ps(); rr=rows(j,p); assert len(rr)==1,(p.pid,j)
 d=rr[0]; got=d['worktrees']; assert got is not None,d
 actual=[w['root'] for w in got]
 assert set(actual)==set(map(str,expected)),(actual,expected,j.get('unknown'))
 assert len(actual)==len(set(actual))
 if counts is not None:
  for w in got:
   assert (w['pending'],w['running'])==counts[w['root']],w
  assert d['work']['pending']==sum(counts[w['root']][0] for w in got),d
  assert d['work']['running']==sum(counts[w['root']][1] for w in got),d
 raw.append({'stage':len(expected),'elapsed':elapsed,'code':code,'daemon':d,'unknown':j['unknown']})
 return d

def stop(p):
 if p.poll() is None:
  p.send_signal(signal.SIGCONT); p.kill()
 p.wait(timeout=10)
 # Remove only sockets belonging to this isolated test, so stale-file output does not grow.
 for f in runtime.rglob('*.sock'):
  f.unlink(missing_ok=True)

try:
 cmd(['git','init','-q',root]); (root/'squeal.config.json').write_text('{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}')
 cmd(['git','add','.'],root); cmd(['git','-c','user.name=probe','-c','user.email=probe@example.org','commit','-qm','init'],root)
 # Forty git worktrees; the existing clone cap serves32, with100,000 waiting rows.
 # Deleted/stopped roots are replaced by new registrations.
 allroots=[root]
 for i in range(1,40):
  target=TMP/('many/w%d'%i); target.parent.mkdir(exist_ok=True)
  cmd(['git','worktree','add','-q','-b','many%d'%i,target],root)
  allroots.append(target)
 p=launch()
 for i,target in enumerate(allroots[:32]):
  cmd([exe,'daemon',target],target)
  wait(lambda:stored(allroots[:i+1]),'settled timing registration '+str(i))
 allroots=allroots[:32]
 wait(lambda:len(held(p))==32,'thirty-two served worktrees'); wait(lambda:stored(allroots),'all stored registrations'); p.send_signal(signal.SIGSTOP)
 store=root/'.git/squeal/store.sqlite'
 db=sqlite3.connect(store,timeout=2); allids=dict(db.execute('select root,id from worktrees'))
 db.execute('delete from test_file_keys')
 for r in allroots:
  db.executemany("insert into test_file_keys(worktree_id,project,path,key,revision,pending) values (?,'probe',?,'k',1,'queued')",((allids[str(r)],f'test-{k}.test.cjs') for k in range(3125)))
 db.commit(); db.close()
 counts={str(r):(3125,0) for r in allroots}; check(p,allroots,counts)
 # Four other processes take and drop SQLite locks all the time; one of them writes this store.
 churn="""
import sqlite3,sys,time
db=sqlite3.connect(sys.argv[1],timeout=5)
db.execute('create table if not exists meta(key text primary key,value text)')
k=0
while True:
 db.execute("insert or replace into meta(key,value) values ('probe',?)",(str(k),)); db.commit(); k+=1; time.sleep(.0005)
"""
 busy=[subprocess.Popen([sys.executable,'-c',churn,str(f)]) for f in [store,TMP/'x1.db',TMP/'x2.db',TMP/'x3.db']]
 children.extend(busy); time.sleep(1)
 assert all(q.poll() is None for q in busy)
 # The two sources alone, equal numbers of reads. The daemon is stopped: all 32 locks are held.
 locks=set(held(p)); inodes={os.stat(f).st_ino for f in locks}; assert len(inodes)==32
 fds=[fd for fd in os.listdir(f'/proc/{p.pid}/fd') if os.readlink(f'/proc/{p.pid}/fd/{fd}') in locks]
 def table():
  return {int(l.split()[5].split(':')[2]) for l in open('/proc/locks') if ' POSIX ' in l and ' WRITE ' in l and '->' not in l and int(l.split()[4])==p.pid} & inodes
 def info():
  out=set()
  for fd in fds:
   t=open(f'/proc/{p.pid}/fdinfo/{fd}').read()
   if any(l.startswith('lock:') and 'POSIX' in l and 'WRITE' in l for l in t.splitlines()): out.add(os.stat(f'/proc/{p.pid}/fd/{fd}').st_ino)
  return out
 raw_reads=5000
 for name,read in [('proc_locks',table),('fdinfo',info)]:
  sizes=[len(read()) for _ in range(raw_reads)]
  results[name]={'reads':raw_reads,'reads_with_an_omission':sum(n<32 for n in sizes),'fewest':min(sizes)}
 print(json.dumps(results),flush=True)
 # squeal ps, before and after, in turn.
 bins=[('before',BASE/'old-bin'),('after',BASE/'head-bin')]
 out={k:{'reads':0,'partial_without_unknown':0,'partial_with_unknown':0,'shown':[]} for k,_ in bins}
 end=time.monotonic()+420; i=0
 while i<80 and time.monotonic()<end:
  for label,binary in bins if i%2==0 else bins[::-1]:
   j,elapsed,code=ps(binary); d=rows(j,p)[0]; o=out[label]; o['reads']+=1
   trees=d['worktrees']; pending=d['work']['pending']
   if trees is None or len(trees)!=32 or pending!=100000:
    named=any(u['what'].startswith(f'daemon {p.pid} ') for u in j['unknown'])
    o['partial_with_unknown' if named else 'partial_without_unknown']+=1
    o['shown'].append([None if trees is None else len(trees),pending])
  i+=1
 assert all(q.poll() is None for q in busy)
 results['squeal_ps']=out
 print('RESULT '+json.dumps(results),flush=True)
 a=out['after']; assert a['reads']>=40 and not a['shown'] and results['fdinfo']['reads_with_an_omission']==0
finally:
 for p in children:
  if p.poll() is None:
   p.send_signal(signal.SIGCONT); p.kill(); p.wait()
