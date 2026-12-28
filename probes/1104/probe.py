#!/usr/bin/env python3
"""Independent 1104, real native hooks, isolated HOME. CASE BIN ROUNDS LABEL."""
import atexit, json, os, random, signal, sqlite3, subprocess, sys, tempfile, threading, time
CASE,BIN,ROUNDS,LABEL=sys.argv[1:]; BIN=os.path.abspath(BIN); ROUNDS=int(ROUNDS)
H=os.path.realpath(tempfile.mkdtemp(prefix='rev1104-',dir='/tmp')); os.chmod(H,0o700)
ENV=dict(SQUEAL_RUNNER_HOST=os.path.abspath('plugins/claude-code/dist/cli/squeal.mjs'),PATH=os.environ['PATH'],HOME=H,TMPDIR=H,XDG_RUNTIME_DIR=H,GIT_NO_REPLACE_OBJECTS='1',CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='3540000')
R=H+'/repo';os.mkdir(R)
W={}; ids={}; faults=[]; unfinished=[]; completed=0; yielded=0
rng=random.Random(1104)
def log(**kw): print(json.dumps(dict(label=LABEL,**kw)),flush=True)
def git(*args,cwd=R): subprocess.run(['git',*args],cwd=cwd,env=ENV,check=True,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE)
PASS="import test from 'node:test';test('sample',()=>{});\n"
def bad(mark): return "import test from 'node:test';test('sample',()=>{throw Error('%s')});\n"%mark
git('init','-q');os.mkdir(R+'/node_modules')
open(R+'/squeal.config.json','w').write(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],coverage=dict(enabled=False),stop=dict(waitMs=0))))
open(R+'/x.test.mjs','w').write(PASS);git('add','.');git('-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture')
def tree(i):return H+'/tree-'+str(i)
def mk(n):
 for i in range(1,n+1):
  git('worktree','add','--detach','-q',tree(i));os.mkdir(tree(i)+'/node_modules')
def db(q,*a):
 c=sqlite3.connect('file:'+R+'/.git/squeal/store.sqlite?mode=ro',uri=True,timeout=3)
 try:return c.execute(q,a).fetchall()
 finally:c.close()
def served():
 try:
  rows=db('select id,root from worktrees'); locks={x.split()[-3].split(':')[-1] for x in open('/proc/locks') if '->' not in x}
 except (OSError,sqlite3.Error):return set()
 result=set()
 for wid,root in rows:
  try:
   i=int(root.rsplit('-',1)[-1]);ids[i]=wid
   if str(os.stat(R+'/.git/squeal/locks/'+wid+'.sqlite').st_ino) in locks:result.add(i)
  except (ValueError,OSError):pass
 return result
def processes():
 result=[]
 for p in os.listdir('/proc'):
  if p.isdigit():
   try:
    args=open('/proc/'+p+'/cmdline').read().split('\0')
    if len(args)>2 and args[1].startswith('--serve-live') and args[2].startswith(H):result.append(int(p))
   except OSError:pass
 return result
def kill_daemon():
 ps=processes()
 for p in ps:
  try:os.kill(p,signal.SIGKILL)
  except ProcessLookupError:pass
 return ps
def cleanup():
 for p in W.values():
  if p.poll() is None:p.terminate()
 for p in W.values():
  try:p.wait(timeout=2)
  except subprocess.TimeoutExpired:p.kill();p.wait()
 kill_daemon()
atexit.register(cleanup)
def wait(f,sec=8):
 by=time.monotonic()+sec
 while time.monotonic()<by:
  if f():return True
  time.sleep(.025)
 return False
EV={'session-start':'SessionStart','user-prompt-submit':'UserPromptSubmit','pre-tool-use':'PreToolUse','post-tool-batch':'PostToolBatch','post-tool-use':'PostToolUse','stop':'Stop','stop-slow':'Stop','session-end':'SessionEnd'}
def payload(i,event,session=None):return json.dumps(dict(cwd='.',session_id=session or 's'+str(i),hook_event_name=event,source='startup',prompt='go',stop_hook_active=False,tool_name='Edit',tool_input=dict(file_path=tree(i)+'/x.test.mjs'),tool_calls=[dict(tool_name='Edit')]))
def cli(i,*args,inp='',timeout=25):
 t=time.monotonic()
 try:
  p=subprocess.run([BIN,*args],cwd=tree(i),env=ENV,input=inp,capture_output=True,text=True,timeout=timeout)
  return dict(code=p.returncode,out=p.stdout,err=p.stderr,ms=round((time.monotonic()-t)*1000,1))
 except subprocess.TimeoutExpired:return dict(code=124,out='',err='timeout',ms=round((time.monotonic()-t)*1000,1))
def hook(i,name,session=None):return cli(i,'hook','claude-code',name,inp=payload(i,EV[name],session))
def txt(o):return o['out']+o['err']
def atomic(i,body,name='x.test.mjs'):
 path=tree(i)+'/'+name;tmp=tree(i)+'/next';open(tmp,'w').write(body);os.replace(tmp,path)
def waiter(i,ms='3540000',session=None,event='Stop'):
 key=(i,session or 's'+str(i));old=W.get(key)
 if old and old.poll() is None:
  old.terminate();old.wait(timeout=3)
 env=dict(ENV,SQUEAL_WAITER_TIMEOUT_MS=ms)
 p=subprocess.Popen([BIN,'hook','claude-code','waiter'],cwd=tree(i),env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 p.stdin.write(payload(i,event,session));p.stdin.close();p.stdin=None;W[key]=p
 def parked():
  if p.poll() is not None:return False
  try:return 'nanosleep' in open('/proc/%s/wchan'%p.pid).read() and any(os.path.basename(os.readlink('/proc/%s/fd/%s'%(p.pid,f))).startswith('waiter-') for f in os.listdir('/proc/%s/fd'%p.pid))
  except OSError:return False
 ok=wait(parked,5)
 if not ok:unfinished.append(dict(tree=i,stage='park',code=p.poll()));log(park=False,tree=i,code=p.poll())
 return p,ok

def start(i,baseline=True):
 o=hook(i,'session-start')
 if 'registered at revision' not in txt(o):unfinished.append(dict(tree=i,stage='start',result=o));return False
 if baseline:
  v=cli(i,'run','tests','x.test.mjs','--wait','10000')
  if v['code'] not in (0,1):unfinished.append(dict(tree=i,stage='baseline',result=v));return False
 hook(i,'stop');p,ok=waiter(i)
 return ok

def result(i,marker=None):
 o=cli(i,'status','--wait','10000','x.test.mjs')
 ok=o['code']==(1 if marker else 0) and (not marker or marker in txt(o))
 return ok,o

def tell(i,marker=None,prior=None):
 outputs=[] if prior is None else [prior];seen=bool(prior and (marker in txt(prior) if marker else 'FAIL -> PASS' in txt(prior)))
 for n in range(25 if not seen else 3):
  o=hook(i,'post-tool-batch');outputs.append(o)
  if marker and marker in txt(o) or not marker and 'FAIL -> PASS' in txt(o):
   seen=True
  if seen:
   for _ in range(2):outputs.append(hook(i,'post-tool-batch'))
   break
  time.sleep(.1)
 n=sum(marker in txt(o) if marker else 'FAIL -> PASS' in txt(o) for o in outputs)
 return n,outputs

def fail(round,why,**extra):
 faults.append(dict(round=round,why=why,**extra));log(fault=faults[-1])

def A():
 global completed,yielded
 N=40 if LABEL=='head' else 32;mk(N)
 for i in range(1,33):start(i)
 log(pilot=True,served=sorted(served()),alive=sum(p.poll() is None for p in W.values()))
 # Head rotates absent roots; base executes same return calls below capacity.
 actions=['session-start','user-prompt-submit','pre-tool-use','post-tool-batch','stop','stop-slow','status','run']
 for r in range(ROUNDS):
  before=served();absent=sorted(set(range(1,N+1))-before)
  i=absent[r%len(absent)] if absent else r%32+1
  # Half return with a fresh failure, half with the known ledger unchanged.
  marker='gap_%s_%s'%(i,r) if r%2==0 else None
  if marker:atomic(i,bad(marker))
  time.sleep(.6)
  act=actions[r%len(actions)]
  if act in EV:o=hook(i,act)
  elif act=='status':o=cli(i,'status')
  else:o=cli(i,'run','tests','x.test.mjs','--wait','10000')
  after=served();gone=sorted(before-after);yielded+=len(gone)
  if LABEL=='head' and not gone:unfinished.append(dict(round=r,stage='no displacement',before=sorted(before),after=sorted(after)))
  waiters={str(g):W.get((g,'s'+str(g))).poll() if W.get((g,'s'+str(g))) else 'none' for g in gone}
  if any(v is not None for v in waiters.values()):fail(r,'displaced waiter absent',waiters=waiters)
  ok,v=result(i,marker if marker else known.get(i))
  if not ok:fail(r,'wrong result',value=v,marker=marker or known.get(i))
  # Registration headers are snapshots, and do not spend transition news.
  prior=o if act not in ('status','run','session-start') else None
  if marker:
   n,ns=tell(i,marker,prior)
   if n!=1:fail(r,'failure count',count=n,outputs=ns)
   known[i]=marker
  else:
   ns=[hook(i,'post-tool-batch') for _ in range(3)];n=sum(bool(known.get(i)) and known[i] in txt(x) for x in ns)
   if n:fail(r,'known failure repeated',count=n,outputs=ns)
  hook(i,'stop');p,parked=waiter(i)
  log(round=r,tree=i,first=act,left=gone,waiters=waiters,call=o,verdict=v,told=n,parked=parked)
  completed+=1
 # A yielded waiter's session-end and absolute deadline.
 if LABEL=='head':
  i=next(iter(set(range(1,N+1))-served()));p=W.get((i,'s'+str(i)));o=hook(i,'session-end');ended=wait(lambda:p.poll() is not None,3)
  log(lifecycle='session-end',tree=i,call=o,exited=ended,result=p.communicate() if ended else None)
  if not ended:fail('end','waiter outlived session')
 # <=32: no foreground calls for two seconds; watchers must remain.
 else:
  a=served();time.sleep(2);log(no_pressure=sorted(served()),unchanged=a==served())
known={}

def gate(i,marker,passing=False):
 entered=H+'/entered-'+str(i);release=H+'/go-'+str(i)
 for path in (entered,release):
  if os.path.exists(path):os.unlink(path)
 body="import test from 'node:test';import fs from 'node:fs';test('gated',async()=>{fs.writeFileSync(%s,'1');while(!fs.existsSync(%s))await new Promise(r=>setTimeout(r,5));%s});"%(json.dumps(entered),json.dumps(release),'' if passing else "throw Error('%s')"%marker)
 atomic(i,body)
 return entered,release

def B():
 global completed,yielded
 mk(33)
 for i in range(1,33):start(i)
 log(pilot=True,served=sorted(served()),alive=sum(p.poll() is None for p in W.values()))
 events=['edit','finish-fail','finish-pass','stop','second-stop','kill','term']
 for r in range(ROUNDS):
  # Refill after a daemon restart with explicit user starts, never the waiter.
  if len(served())<32:
   for i in range(1,34):
    if len(served())>=32:break
    if i not in served():cli(i,'start');hook(i,'session-start');hook(i,'stop');waiter(i)
  before=served();out=sorted(set(range(1,34))-before)
  if not out:unfinished.append(dict(round=r,stage='no newcomer'));continue
  X=out[0];kind=events[r%7]
  # An existing empty waiter must be oldest, giving it a definite chance.
  candidates=[i for i in before if W.get((i,'s'+str(i))) and W[(i,'s'+str(i))].poll() is None]
  if not candidates:unfinished.append(dict(round=r,stage='no live candidate'));break
  V=candidates[r%len(candidates)];marker='race_%s_%s'%(V,r);release=None
  if kind in ('finish-fail','finish-pass','second-stop'):
   entered,release=gate(V,marker,kind=='finish-pass')
   if not wait(lambda:os.path.exists(entered),8):unfinished.append(dict(round=r,stage='gate not entered'));continue
   hook(V,'post-tool-batch');hook(V,'stop');waiter(V)
   if kind=='second-stop':hook(V,'session-start','second');hook(V,'stop','second');waiter(V,session='second')
  # Touch the other roots; native status is a real foreground use.
  for i in sorted(before-{V}):cli(i,'status')
  time.sleep(.65);offset=rng.uniform(-.02,.1);res={};t0=time.monotonic()+.04
  def newcomer():
   time.sleep(max(0,t0-time.monotonic()));res['new']=hook(X,'session-start')
  def event():
   time.sleep(max(0,t0+offset-time.monotonic()))
   if kind=='edit':atomic(V,bad(marker))
   elif kind.startswith('finish-'):open(release,'w').write('go')
   elif kind=='stop':res['stop']=hook(V,'stop')
   elif kind=='second-stop':res['stop']=hook(V,'stop','second');open(release,'w').write('go')
   elif kind=='kill':res['killed']=kill_daemon()
   elif kind=='term':W[(V,'s'+str(V))].terminate()
  ts=[threading.Thread(target=f) for f in (newcomer,event)]
  for t in ts:t.start()
  for t in ts:t.join()
  time.sleep(.1);after=served();gone=sorted(before-after) if processes() else []
  left=V in gone;yielded+=left
  if kind=='kill':res['restart']=cli(V,'start');res['newstart']=cli(X,'start')
  want=marker if kind in ('edit','finish-fail','second-stop') else known.get(V)
  if kind=='finish-pass':want=None
  ok,v=result(V,want)
  if not ok:fail(r,'wrong final result',kind=kind,value=v,want=want)
  if kind in ('edit','finish-fail','finish-pass','second-stop'):
   # Collect whichever channel won. The main waiter may have woken by exit 2.
   outs=[];second_outs=[]
   for key in [(V,'s'+str(V)),(V,'second')]:
    p=W.get(key)
    if p and p.poll() is not None:
     so,se=p.communicate();(second_outs if key[1]=='second' else outs).append(dict(code=p.returncode,out=so,err=se,ms=0))
   seen=sum(marker in txt(o) for o in outs)
   if want==marker:
    if seen:ns=[hook(V,'post-tool-batch') for _ in range(3)];n=seen+sum(marker in txt(o) for o in ns)
    else:n,ns=tell(V,marker)
    if n!=1:fail(r,'failure count',kind=kind,count=n,waiter=outs,hooks=ns)
    known[V]=marker
   else:n=0;ns=[hook(V,'post-tool-batch') for _ in range(3)];known[V]=None
   res.update(waiter_outputs=outs,second_outputs=second_outs,news=ns,told=n)
  if kind=='term':
   p=W[(V,'s'+str(V))];exited=wait(lambda:p.poll() is not None,3);res['terminated']=exited
   if not exited:fail(r,'waiter ignored SIGTERM')
  hook(V,'stop');waiter(V)
  # Re-arm a newcomer only if actually served, leaving limit refusals visible.
  if X in served():hook(X,'stop');waiter(X)
  log(round=r,event=kind,offset_ms=round(offset*1000,2),victim=V,newcomer=X,yielded=left,left=gone,result=v,observations=res)
  completed+=1

def D():
 global completed,yielded
 mk(33 if LABEL=='head' else 32)
 for i in range(1,33):start(i)
 def switches(p):
  try:return int(next(l.split(':')[1] for l in open('/proc/%s/status'%p.pid) if l.startswith('voluntary_ctxt_switches:')))
  except (OSError,StopIteration):return None
 p=W[(1,'s1')];a=switches(p);before=served();time.sleep(2);b=switches(p)
 log(named_test='no_pressure',before=sorted(before),after=sorted(served()),waiter_alive=p.poll() is None,switches_2sec=None if a is None or b is None else b-a)
 if served()!=before or before!=set(range(1,33)):fail('no-pressure','a quiet registration vanished')
 for name in ['session-start','user-prompt-submit','pre-tool-use','post-tool-batch','stop','stop-slow','status','run']:
  rows=[]
  for i in range(1,9):
   o=hook(i,name) if name in EV else cli(i,'status') if name=='status' else cli(i,'run','tests','x.test.mjs','--wait','10000')
   rows.append(o)
  log(named_test='hook_times_and_text',hook=name,rows=rows)
  completed+=len(rows)
 if LABEL=='head':
  # A short waiter is definitely oldest. Refresh all its peers before pressure.
  hook(1,'stop');p,ok=waiter(1,ms='4000');born=time.monotonic()
  for i in range(2,33):cli(i,'status')
  time.sleep(.6);o=hook(33,'session-start');gone=1 not in served();yielded+=gone
  still=1 not in served();a=switches(p);time.sleep(.8);b=switches(p)
  log(named_test='deadline-displaced',left=gone,still_absent=still,call=o,switches_800ms=None if a is None or b is None else b-a)
  ended=wait(lambda:p.poll() is not None,5);elapsed=round((time.monotonic()-born)*1000,1)
  so,se=p.communicate() if ended else ('','still alive')
  log(named_test='deadline-exit',left=gone,exited=ended,elapsed_ms=elapsed,code=p.poll(),out=so,err=se)
  if not ended or so or se:fail('deadline','not silent or still alive',elapsed_ms=elapsed)
  if 1 in served():fail('deadline','waiter readmitted itself')

def ledger(i):
 wid=db('select id from worktrees where root=?',tree(i))[0][0]
 return dict(states=db("select c.kind,c.full_name,k.outcome,k.validity,k.summary,k.fingerprint from known_states k join checks c on c.id=k.check_id where worktree_id=?",wid),views=db('select c.full_name,v.outcome,v.fingerprint,v.told_at from consumer_views v join checks c on c.id=v.check_id where v.worktree_id=? and v.session_id=?',wid,'s'+str(i)),consumer=db('select registered_at,last_seen_at,last_delivered_at from consumers where worktree_id=? and session_id=?',wid,'s'+str(i)),turn=db('select value from meta where key=?','turn:'+wid))

def paired_stop(i):
 # The host runs both entries for the same Stop. No synthetic Slow-only return.
 return [hook(i,'stop'),hook(i,'stop-slow')]

def collect(i,channels,tag='old-waiter',terminate=False):
 p=W.get((i,'s'+str(i)))
 if p is None or getattr(p,'collected',False):return
 natural=p.poll() is not None
 if not natural and terminate:p.terminate()
 if natural or terminate:
  so,se=p.communicate(timeout=3);p.collected=True
  channels.append(dict(channel=tag,natural=natural,code=p.returncode,out=so,err=se,ms=0))

def return_hook(i,name):
 if name=='session-start':
  pay=json.loads(payload(i,'SessionStart'));pay['source']='resume'
  return cli(i,'hook','claude-code',name,inp=json.dumps(pay))
 return hook(i,name)

def delivery(i,marker,channels,want):
 seen=lambda:sum(marker in txt(o) for o in channels)
 # Read both the asynchronous channel and ordinary boundaries, then three
 # additional boundaries. CLI status/run snapshots do not settle hook news.
 for _ in range(30):
  collect(i,channels)
  if seen()>=want:break
  channels.append(dict(channel='post-tool-batch',**hook(i,'post-tool-batch')))
  time.sleep(.1)
 for _ in range(3):
  channels.append(dict(channel='post-tool-batch',**hook(i,'post-tool-batch')));time.sleep(.12);collect(i,channels)
 collect(i,channels,terminate=True)
 return seen()

def E():
 global completed,yielded
 mk(40)
 for i in range(1,41):
  o=hook(i,'session-start')
  if 'registered at revision' not in txt(o):unfinished.append(dict(tree=i,stage='initial-start',result=o));continue
  ok,v=result(i)
  if not ok:unfinished.append(dict(tree=i,stage='initial-pass',result=v));continue
  paired_stop(i);waiter(i)
 log(pilot=True,registered_beforehand=40,served=sorted(served()),alive=sum(p.poll() is None for p in W.values()))
 acts=['session-start','user-prompt-submit','pre-tool-use','post-tool-batch','stop','status','run']
 for r in range(32):
  absent=sorted(set(range(1,41))-served())
  if not absent:unfinished.append(dict(round=r,stage='no displaced root'));continue
  i=absent[r%len(absent)];with_edit=r<24;act=acts[r%len(acts)]
  marker='gap_return_%s'%r if with_edit else 'known_return_%s'%r
  preparation=None
  if not with_edit:
   # Prove a failure was actually shown and committed before displacing it.
   o=hook(i,'user-prompt-submit');atomic(i,bad(marker));ok,v=result(i,marker)
   prep=[];n=delivery(i,marker,prep,1);preparation=dict(verdict=v,count=n,channels=prep)
   if not ok or n!=1:
    unfinished.append(dict(round=r,stage='known failure not prepared',details=preparation));continue
   paired_stop(i);waiter(i)
   for peer in sorted(served()-{i}):cli(peer,'status')
   time.sleep(.65)
   attempts=[]
   for _ in range(5):
    if i not in served():break
    peer=next(iter(set(range(1,41))-served()))
    attempts.append(hook(peer,'session-start'))
    paired_stop(peer);waiter(peer)
   if i in served():unfinished.append(dict(round=r,stage='known failure not displaced',attempts=attempts));continue
  before=ledger(i);absent_before=i not in served();p=W.get((i,'s'+str(i)));alive_before=p is not None and p.poll() is None
  if not absent_before or not alive_before:
   unfinished.append(dict(round=r,stage='not displaced with a live waiter',absent=absent_before,alive=alive_before));continue
  # This is the only edit of the round, made without a watch and without a hook.
  if with_edit:atomic(i,bad(marker))
  channels=[]
  if act in EV:
   oo=paired_stop(i) if act=='stop' else [return_hook(i,act)]
   channels.extend(dict(channel=act if k==0 else 'stop-slow',**o) for k,o in enumerate(oo));first=oo
  elif act=='status':first=[cli(i,'status')]
  else:first=[cli(i,'run','tests','x.test.mjs','--wait','10000')]
  back=i in served();ok,v=result(i,marker)
  n=delivery(i,marker,channels,1 if with_edit else 0)
  after=ledger(i);paired=paired_stop(i);waiter(i)
  if not ok:fail(r,'wrong result',value=v,marker=marker)
  if n!=(1 if with_edit else 0):fail(r,'delivery count',with_edit=with_edit,count=n,channels=channels)
  if any('FAIL -> PASS' in txt(o) for o in channels):fail(r,'recovery without a pass',channels=channels)
  log(round=r,with_edit=with_edit,tree=i,first=act,absent_before=absent_before,old_waiter_alive=alive_before,ledger_before=before,back_on_first_call=back,first_outputs=first,verdict=v,delivery_count=n,channels=channels,ledger_after=after,preparation=preparation,stop_pair=paired)
  yielded+=1;completed+=1

try:
 if CASE=='A':A()
 elif CASE=='B':B()
 elif CASE=='D':D()
 elif CASE=='E':E()
 elif CASE=='N':
  mk(2)
  for i in (1,2):start(i)
  before=served();time.sleep(2);after=served()
  ok=before==after=={1,2} and all(p.poll() is None for p in W.values())
  log(named_test='no_pressure_retains_empty_waiters',before=sorted(before),after=sorted(after),alive=sum(p.poll() is None for p in W.values()),passed=ok)
  if not ok:sys.exit(1)
 else:raise ValueError(CASE)
finally:
 log(summary=True,case=CASE,completed=completed,yielded=yielded,faults=faults,unfinished=unfinished)
