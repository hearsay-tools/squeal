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
 # Writer runs continuously; log each commit's duration and associate it with the concurrent reader.
 halt=threading.Event(); writes=[]; phase=['idle']; errors=[]
 def writer():
  conn=sqlite3.connect(store,timeout=1); k=0
  try:
   while not halt.is_set():
    start=time.monotonic(); label=phase[0]
    conn.execute("insert or replace into meta(key,value) values ('review-writer',?)",(str(k),)); conn.commit()
    writes.append((label,(time.monotonic()-start)*1000)); k+=1; time.sleep(.001)
  except Exception as e: errors.append(repr(e))
  finally: conn.close()
 thread=threading.Thread(target=writer); thread.start(); times={'base':[],'head':[]}; exits={'base':{},'head':{}}
 for i in range(50):
  for label,binary in [('base',BASE/'base-bin'),('head',exe)] if i%2==0 else [('head',exe),('base',BASE/'base-bin')]:
   phase[0]=label; j,elapsed,code=ps(binary); times[label].append(elapsed*1000); exits[label][code]=exits[label].get(code,0)+1
   if label=='head':
    d=rows(j,p)[0]; assert len(d['worktrees'])==32,d
    assert d['work']['pending']==100000 and d['work']['running']==0,d
 halt.set(); thread.join(); assert not errors,errors
 # Successful hook-equivalent writers took no timeout while the daemon was unable to answer IPC.
 def stats(xs):
  xs=sorted(xs); return {'n':len(xs),'median_ms':statistics.median(xs),'p95_ms':xs[int(.95*(len(xs)-1))],'max_ms':max(xs)}
 results['B']={'ps':{k:stats(v) for k,v in times.items()},'exit_codes':exits,'writes':{k:stats([v for label,v in writes if label==k]) for k in times},'writer_errors':errors,'daemon_sigstopped':True,'worktrees':40,'served_worktrees':32,'test_rows':100000}
 (TMP/'timings.json').write_text(json.dumps({'ps':times,'writes':writes}))
 stop(p)
 # Read-only checks on a quiescent clone: contents, sizes and file set remain stable.
 def files():
  return {str(f.relative_to(root/'.git/squeal')):(f.stat().st_size,f.stat().st_mtime_ns) for f in (root/'.git/squeal').rglob('*') if f.is_file()}
 before=files(); ps(); after=files(); assert before==after,[(k,before.get(k),after.get(k)) for k in before.keys()|after.keys() if before.get(k)!=after.get(k)]
 results['readonly_quiescent']={'unchanged_files':len(before),'new_daemons':0}
 print(json.dumps(results,indent=2),flush=True)
 (BASE/'probe-results.json').write_text(json.dumps(results,indent=2)); (BASE/'probe-path').write_text(str(TMP)); (TMP/'snapshots.json').write_text(json.dumps(raw))
finally:
 for p in children:
  if p.poll() is None:
   p.send_signal(signal.SIGCONT); p.kill(); p.wait()
