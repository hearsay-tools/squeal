"""Own real-process probe: writer contention, retained starts, delivery, rollback."""
import concurrent.futures as cf, hashlib,json,os,pathlib,shutil,signal,socket,sqlite3,struct,subprocess as sp,tempfile,time,traceback
P=pathlib.Path;T=P(os.environ['TMPDIR']);O=T/'results';O.mkdir(exist_ok=True)
DIST=T/'b/plugins/claude-code/dist';NODE=shutil.which('node');rows=[]
def cmd(args,root,env,**kw):return sp.run(args,cwd=root,env=env,stdout=sp.PIPE,stderr=sp.PIPE,timeout=kw.pop('timeout',15),**kw)
def git(root,env,*args):
 r=cmd(['git',*args],root,env);assert r.returncode==0,r.stderr;return r.stdout

def receive(s):
 def exact(n):
  b=b''
  while len(b)<n:
   v=s.recv(n-len(b))
   if not v:raise EOFError()
   b+=v
  return b
 return json.loads(exact(struct.unpack('>I',exact(4))[0]))
def request(d,root,tag=None):
 paths=list((d/'squeal').glob('*.sock'))
 assert len(paths)==1,paths
 with socket.socket(socket.AF_UNIX) as s:
  s.settimeout(2);s.connect(str(paths[0]));h=receive(s)
  if tag is None:return h
  body=bytes([tag])+json.dumps([1,h[1],h[2],h[3],int(time.time()*1000)+2000,None],separators=(',',':')).encode()
  s.sendall(struct.pack('>I',len(body))+body);return receive(s)
def wait(fn,seconds=25):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  try:
   value=fn()
   if value:return value
  except (OSError,sqlite3.Error,AssertionError,EOFError):pass
  time.sleep(.05)
 raise TimeoutError('probe condition')
def hook(binary,tree,env,harness,event,session):
 names={'session-start':'SessionStart','session-end':'SessionEnd','post-tool-batch':'PostToolBatch','post-tool-use':'PostToolUse','user-prompt-submit':'UserPromptSubmit'}
 payload={'cwd':str(tree),'session_id':session,'hook_event_name':names[event],'source':'startup','prompt':'edit x','model':'gpt-6.1-sol','permission_mode':'bypassPermissions','tool_name':'Bash','tool_use_id':'probe-1','turn_id':'turn-1','tool_calls':[{'tool_name':'Edit'}]}
 began=time.monotonic();r=cmd([str(binary),'hook',harness,event],tree,env,input=json.dumps(payload).encode())
 return dict(ms=round((time.monotonic()-began)*1000,2),rc=r.returncode,out=r.stdout.decode(errors='replace'),err=r.stderr.decode(errors='replace'))
def case(label,seconds,harness,count=3,ended=True,crash=False,large=False):
 d=P(tempfile.mkdtemp(prefix='c-',dir=T));d.chmod(0o700);root=d/'repo';root.mkdir();binary=T/(label+'-squeal');daemon=None;lock=None
 env={'PATH':os.environ['PATH'],'HOME':str(d),'TMPDIR':str(d),'XDG_RUNTIME_DIR':str(d),'GIT_NO_REPLACE_OBJECTS':'1','CI':'true','SQUEAL_CI_DIST':str(DIST),'SQUEAL_RUNNER_HOST':str(DIST/'cli/squeal.mjs'),'CLAUDE_CODE_SESSION_ATTENDED':'1'}
 x=dict(label=label,hold_s=seconds,harness=harness,count=count,ended=ended,crash=crash,large=large)
 try:
  assert len(str(d/'squeal/squeal-0123456789abcdef.sock'))<104
  (root/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['*.test.cjs']}],'coverage':{'enabled':False}}))
  (root/'x.test.cjs').write_text("require('node:test')('pass',()=>{});\n")
  (root/'node_modules').mkdir();(root/'package.json').write_text('{"name":"cold-probe","private":true,"version":"1.0.0"}')
  (root/'.gitignore').write_text('node_modules/\n')
  git(root,env,'init','-q');git(root,env,'add','.');git(root,env,'-c','user.name=probe','-c','user.email=probe@example.invalid','commit','-qm','seed')
  trees=[root]
  for n in range(1,count):
   tree=d/('w'+str(n));git(root,env,'worktree','add','-qb','w'+str(n),str(tree));(tree/'node_modules').mkdir();trees.append(tree)
  log=open(d/'daemon.log','wb');daemon=sp.Popen([str(binary),'daemon',str(root)],cwd=root,env=env,stdout=log,stderr=log)
  wait(lambda:request(d,root)[4]=='ready')
  for n,tree in enumerate(trees):hook(binary,tree,env,harness,'session-start','old'+str(n))
  dbpath=root/'.git/squeal/store.sqlite'
  def ledger():
   with sqlite3.connect(dbpath) as db:return db.execute("SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.stamp'").fetchone()[0]>=count
  wait(ledger);request(d,root,8);daemon.wait(timeout=10);daemon=None
  with sqlite3.connect(dbpath) as db:
   db.execute("DELETE FROM meta WHERE key='dev.upgrade.032-1108'");db.execute("INSERT OR REPLACE INTO meta VALUES('remote-machine:old','{}')")
   if large:
    # Real SQLite pages, not an in-memory or sparse store: 3 GiB of old result payload.
    db.executemany("INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at,location_path) VALUES(?,?,'pass',0,'other',0,0,'0123456789abcdef0123456789abcdef-1',0,0,?)",((900000+i,str(i),'x'*32768) for i in range(98304)))
   db.commit();db.execute('PRAGMA wal_checkpoint(TRUNCATE)')
  x['bytes']=dbpath.stat().st_size
  lock=sqlite3.connect(dbpath);lock.execute('BEGIN IMMEDIATE');began=time.monotonic()
  daemon=sp.Popen([str(binary),'--serve-live',str(root/'.git')],cwd=root,env=env,stdout=log,stderr=log)
  wait(lambda:request(d,root)[4]=='starting',5)
  with cf.ThreadPoolExecutor(max_workers=count) as pool:x['starts']=list(pool.map(lambda nt:hook(binary,nt[1],env,harness,'session-start','new'+str(nt[0])),enumerate(trees)))
  for n,tree in enumerate(trees):
   (tree/'x.test.cjs').write_text("require('node:test')('edit',()=>{throw Error('intentional "+str(n)+"')});\n")
  if ended and count>1:x['end']=hook(binary,trees[-1],env,harness,'session-end','new'+str(count-1))
  x['pending']=request(d,root)[4]
  time.sleep(max(0,seconds-(time.monotonic()-began)))
  if crash:
   daemon.kill();daemon.wait();daemon=None
  lock.rollback();lock.close();lock=None
  if crash:
   daemon=sp.Popen([str(binary),'--serve-live',str(root/'.git')],cwd=root,env=env,stdout=log,stderr=log)
   x['restart']=hook(binary,root,env,harness,'session-start','restart')
  wait(lambda:request(d,root)[4]=='ready',60)
  time.sleep(3);x['stats']=request(d,root,7)
  x['telling']=[[] for _ in trees]
  for k in range(6):
   for n,tree in enumerate(trees):x['telling'][n].append(hook(binary,tree,env,harness,'post-tool-batch' if harness=='claude-code' else 'post-tool-use','new'+str(n)))
   time.sleep(1)
  with sqlite3.connect(dbpath) as db:x['fail_rows']=db.execute("SELECT worktree_id,count(*) FROM results WHERE outcome='fail' GROUP BY worktree_id").fetchall()
  x['ready_starts']=[hook(binary,root,env,harness,'session-start','warm'+str(k)) for k in range(30)]
 except Exception as e:x['error']=repr(e);x['traceback']=traceback.format_exc()
 finally:
  if lock:lock.close()
  if daemon:
   try:request(d,root,8);daemon.wait(timeout=10)
   except Exception:daemon.kill();daemon.wait()
  # Only processes started for this generated fixture, identifiable by its unique path.
  for line in sp.check_output(['ps','-axo','pid=,command=']).decode().splitlines():
   a=line.strip().split(None,1)
   if len(a)==2 and str(d) in a[1] and int(a[0])!=os.getpid():
    try:os.kill(int(a[0]),signal.SIGKILL)
    except ProcessLookupError:pass
  x['log']=(d/'daemon.log').read_text(errors='replace')[-6000:] if (d/'daemon.log').exists() else ''
  shutil.rmtree(d)
 rows.append(x);(O/'cold.json').write_text(json.dumps(rows,indent=2));print(json.dumps(x),flush=True)
if __name__=='__main__':
 for label in ['a','b','base']:
  for harness in ['claude-code','codex']:
   for seconds in [35,100]:case(label,seconds,harness)
 case('b',35,'claude-code',crash=True)
 case('b',35,'claude-code',count=1,ended=False,large=True)
