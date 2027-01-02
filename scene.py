from pathlib import Path
import os,sys,subprocess as sp,time,tempfile,sqlite3,json,hashlib,statistics,signal,socket,threading,concurrent.futures,collections
now=time.monotonic
home=Path(os.environ['TMPDIR']); root=Path.cwd()
exe={v:str(home/v/'squeal') for v in ['head','base','old','compat']}
host={v:str(home/v/'plugins/claude-code/dist/cli/squeal.mjs') for v in exe}
def call(cmd,wd,env,inp='',check=True):
 p=sp.run(cmd,cwd=wd,env=env,input=inp,text=True,capture_output=True,timeout=30)
 if check and p.returncode: raise Exception(cmd,p.returncode,p.stdout[-500:],p.stderr[-500:])
 return p
class Scene:
 def __init__(self,v,n):
  self.v=v;self.d=Path(tempfile.mkdtemp(dir=home)); self.roots=[self.d/('r'+str(i)) for i in range(n)];r=self.roots[0];r.mkdir(); self.db=r/'.git/squeal/store.sqlite'
  self.env=dict(HOME=str(self.d),PATH=os.environ['PATH'],TMPDIR=str(self.d),XDG_RUNTIME_DIR=str(self.d),CLAUDE_CODE_SESSION_ATTENDED='1',SQUEAL_WAITER_TIMEOUT_MS='1800000',SQUEAL_RUNNER_HOST=host[v],GIT_NO_REPLACE_OBJECTS='1')
  git=lambda *a:call(['git',*a],r,self.env)
  git('init','-q'); (r/'squeal.config.json').write_text(json.dumps(dict(nodeTest=[dict(name='app',include=['**/*.test.mjs'])],coverage=dict(enabled=False),lint=dict(enabled=False),complexity=dict(enabled=False),stop=dict(waitMs=0))))
  if 'groups' in sys.argv[1]:
   config=r/'squeal.config.json';cfg=json.loads(config.read_text());cfg['checks']=[dict(name='core',at='edit',runner='nodeTest',project='app')];config.write_text(json.dumps(cfg))
  (r/'x.test.mjs').write_text("import test from 'node:test';test('initial',()=>{});")
  (r/'.gitignore').write_text('node_modules/\n');git('add','.');git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','seed')
  for w in self.roots[1:]:git('worktree','add','-q','--detach',str(w))
  for w in self.roots:
   (w/'node_modules').mkdir(); self.cli(w,'start')
 def cli(self,r,*a):return call([exe[self.v],*a],r,self.env)
 def daemon(self):
  for f in Path('/proc').glob('[0-9]*/cmdline'):
   try: cmd=f.read_bytes().split(b'\0')
   except OSError:continue
   if str(self.roots[0]/'.git').encode() in cmd and any(a.startswith(b'--serve-live') for a in cmd):return f.parent
  raise Exception('daemon not found')
 def hook(self,r,s,name,ev=None,ver=None,more=None,ms=None):
  v=ver or self.v; env=self.env.copy(); env.update(more or {});
  if ms:env['SQUEAL_WAITER_TIMEOUT_MS']=str(ms)
  inp=json.dumps(dict(session_id=s,cwd=str(r),source='startup',prompt='go',hook_event_name=ev or ''.join(t.capitalize() for t in name.split('-')),stop_hook_active=False,tool_calls=[dict(tool_name='Edit')]))
  cmd=[exe.get(v,''),'hook','claude-code',name] if v!='stable' else ['node','--disable-warning=ExperimentalWarning',str(home/'stable/plugins/claude-code/dist'/f'{name}.mjs')]
  if name!='waiter':return call(cmd,r,env,inp).stdout
  p=sp.Popen(cmd,cwd=r,env=env,stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE,text=True);p.stdin.write(inp);p.stdin.close();return p
 def open(self,r,s):
  text=self.hook(r,s,'session-start');assert 'registered' in text,(r,s,text)
 def stop(self):
  for r in self.roots:self.cli(r,'stop')
def stats(pid):
 st={k:v.strip() for k,v in (line.split(':',1) for line in (pid/'status').read_text().splitlines())}
 fds=list((pid/'fd').glob('*')); return dict(fd=len(fds),sockets=sum(os.readlink(f).startswith('socket:') for f in fds if f.is_symlink()),threads=st['Threads'],rss=st['VmRSS'],cpu=(sum(map(int,(pid/'stat').read_text().split()[13:15]))/os.sysconf('SC_CLK_TCK')))
def soak():
 a=Scene('head',32);pid=a.daemon();print('no sessions',pid,stats(pid));ws=[]
 for r in a.roots:
  for i in range(3):
   s='session'+r.name+'x'+str(i);a.open(r,s);a.hook(r,s,'stop');ws.append((r,s,a.hook(r,s,'waiter','Stop')))
 time.sleep(8);t=now()
 for at in [0,60,300,600,900,1200]:
  time.sleep(max(0,t+at-now()));alive=[p for _,_,p in ws if p.poll() is None]; print('SOAK',at,len(alive),collections.Counter(Path(f'/proc/{p.pid}/wchan').read_text() for p in alive),stats(pid))
  if len(alive)!=96:print([(p.returncode,p.stdout.read()[:100],p.stderr.read()[:200]) for _,_,p in ws if p.returncode!=None][:4]);raise Exception('not alive')
 for r,s,p in ws:
  a.hook(r,s,'user-prompt-submit'); assert p.wait(4)==0 and not p.stderr.read()
 print('released',stats(pid));a.stop()
if __name__=='__main__' and sys.argv[1]=='soak':soak()

def turn(a,r,s):
 wt=hashlib.sha256(str(r).encode()).hexdigest()[:16]
 with sqlite3.connect(a.db) as c:
  rows=c.execute("select value from meta where key like 'turn:%' and key like ?",('%'+wt+'%',)).fetchall()
  return next((json.loads(v).get(s+'\nmain') for v, in rows),None)
def gate(a,r,label,method='edit'):
 path=a.d/label; sock=socket.socket(socket.AF_UNIX);sock.bind(str(path));sock.listen(8);sock.settimeout(20)
 body=f"""import test from 'node:test';import net from 'node:net';
test('gated',async()=>{{await new Promise((ok,fail)=>net.connect('{path}').on('end',ok).on('error',fail).resume());throw Error('{label}')}});"""
 (a.d/'next').write_text(body);(a.d/'next').replace(r/'x.test.mjs')
 try: peer,_=sock.accept()
 except Exception:
  print('gate failed',a.v,method,a.cli(r,'status','--full').stdout[-1200:]);raise
 sock.settimeout(0.25)
 def repeat():
  while True:
   try: conn,_=sock.accept();conn.close()
   except TimeoutError:continue
   except OSError:return
 threading.Thread(target=repeat,daemon=True).start()
 return peer,sock

def triggered(a,r,s,label,method,ver=None,more=None):
 a.hook(r,s,'user-prompt-submit')
 if method in ['idleTS','idleSQL']:
  assert not a.hook(r,s,'stop');print('IDLE before',turn(a,r,s));p=a.hook(r,s,'waiter','Stop',ms=90000);time.sleep(1.0);peer,sock=gate(a,r,label,method)
 else:
  peer,sock=gate(a,r,label,method);a.hook(r,s,'post-tool-batch')
 if method in ('stable','late','empty','external','idleTS','idleSQL'):
  if method not in ['idleTS','idleSQL']:p=a.hook(r,s,'waiter','Stop' if method=='late' else 'UserPromptSubmit',ver,more,90000)
  time.sleep(0.85)
  if method in ('stable','idleTS'):
   print('stable before',turn(a,r,s));print('TS Stop',a.hook(r,s,'stop',ver='stable')[:200]);print('stable after',turn(a,r,s))
  elif method in ('external','idleSQL'):
   wt=hashlib.sha256(str(r).encode()).hexdigest()[:16]
   with sqlite3.connect(a.db) as c:
    key=c.execute("select key from test_file_keys where worktree_id=? and path='x.test.mjs'",(wt,)).fetchone()[0]
    k,v=c.execute("select key,value from meta where key like 'turn:%' and key like ?",('%'+wt+'%',)).fetchone(); row=json.loads(v);row[s+'\nmain']=dict(turn='idle',testFiles=['app\0x.test.mjs'],newTestFiles=False,keys={'app\0x.test.mjs':key});c.execute('update meta set value=? where key=?',(json.dumps(row),k))
  elif method=='empty':assert not a.hook(r,s,'stop')
 else:
  assert not a.hook(r,s,'stop'); p=a.hook(r,s,'waiter','Stop',ver,more,12000);time.sleep(0.50)
 if method in ['kill','restart']:
  if method=='kill':os.kill(int(a.daemon().name),signal.SIGKILL);time.sleep(.35)
  else:a.cli(r,'stop')
  a.cli(r,'start')
  if method=='kill':
   for rt in a.roots:
    if rt!=r:a.cli(rt,'start')
 if method=='branch':call(['git','switch','-qc',label],r,a.env)
 state=turn(a,r,s)
 if method in ['idleTS','idleSQL']:print('IDLE after',state)
 wchan=Path(f'/proc/{p.pid}/wchan'); channel=wchan.read_text() if wchan.exists() else 'exited'
 t=now();peer.close()
 try:rc=p.wait(75)
 except sp.TimeoutExpired:p.terminate();rc=p.wait(4)
 ms=round((now()-t)*1000);err=p.stderr.read();out=p.stdout.read();sock.close()
 after=a.hook(r,s,'post-tool-batch');ok=rc==2 and label in err and not out and label not in after
 print('RESULT',a.v,len(a.roots),label,method,ver,channel,rc,ms,'ok' if ok else 'MISS', 'duplicate' if label in after and label in err else '', '' if ok else (state,err[:360],out[:140],after[:300]))
 return ms if ok else None

def mixed():
 for i,(daemon,hook,method) in enumerate([('base','base','stable'),('head','head','stable'),('base','base','external'),('head','head','external'),('head','stable','normal'),('compat','old','empty'),('old','compat','empty'),('base','old','normal'),('old','base','normal'),('head','old','normal'),('old','head','normal')]):
  a=Scene(daemon,1);r=a.roots[0];s='session';a.open(r,s);time.sleep(1)
  try:triggered(a,r,s,'mixed'+str(i),method,hook)
  finally:a.stop()

def pair(n,methods):
 scenes={v:Scene(v,n) for v in ['base','head']}; sessions={}; counts=collections.defaultdict(list)
 for v,a in scenes.items():
  for i,r in enumerate(a.roots):
   s=f'session{i}';a.open(r,s);a.hook(r,s,'stop');sessions[v,i]=a.hook(r,s,'waiter','Stop')
 for method in methods:
  for j in range(1 if method in ['idleTS','idleSQL'] else 20):
   for v,a in scenes.items():
    i=j%n;r=a.roots[i];s=f'session{i}';a.hook(r,s,'user-prompt-submit');p=sessions[v,i];assert p.wait(4)==0,(p.returncode,p.stderr.read())
    val=triggered(a,r,s,method+str(j),method);counts[v,method].append(val);a.hook(r,s,'stop');sessions[v,i]=a.hook(r,s,'waiter','Stop')
  for v in scenes:
   sample=counts[v,method];good=[t for t in sample if t];print('SUMMARY',v,n,method,len(good),statistics.median(good) if good else None,max(good,default=None),sample)
 for v,a in scenes.items():
  for i,r in enumerate(a.roots):a.hook(r,f'session{i}','user-prompt-submit');assert sessions[v,i].wait(4)==0
  a.stop()
if __name__=='__main__':
 m=sys.argv[1]
 if m=='mixed':mixed()
 if m.startswith('pair'):pair(int(m.split('-')[1]),m.split('-')[2:])

def frame(s):
 def get(n):
  b=b''
  while len(b)<n:
   part=s.recv(n-len(b))
   if not part:raise EOFError
   b+=part
  return b
 head=get(4);return head+get(int.from_bytes(head,'big'))
class Relay:
 def __init__(self,a,kind):
  self.real=next((a.d/'squeal').glob('*.sock'));self.folder=a.d/kind;self.folder.mkdir(mode=0o700);(self.folder/'squeal').mkdir(mode=0o700);p=self.folder/'squeal'/self.real.name
  self.server=socket.socket(socket.AF_UNIX);self.server.bind(str(p));p.chmod(0o600);self.server.listen(20);self.kind=kind;self.calls=[];self.polls=[];self.acts=[];self.started=threading.Event();self.done=threading.Event()
  threading.Thread(target=self.accept,daemon=True).start()
 def accept(self):
  while not self.done.is_set():
   try:c,_=self.server.accept()
   except OSError:return
   self.calls.append(now());threading.Thread(target=self.forward,args=(c,),daemon=True).start()
 def forward(self,c):
  try:
   with c,socket.socket(socket.AF_UNIX) as u:
    u.connect(str(self.real));c.sendall(frame(u));req=frame(c);body=req[5:];poll=b'"poll"' in body;self.acts.append((req[4],poll))
    if poll:
     self.polls.append(now());self.started.set()
     if self.kind=='busy':
      b=json.dumps([1,json.loads(body)[3],False,0],separators=(',',':')).encode();c.sendall(len(b).to_bytes(4,'big')+b);return
     if self.kind=='eof':return
     if self.kind=='hang':self.done.wait(10);return
    u.sendall(req);c.sendall(frame(u))
    if poll and self.kind=='linger':self.done.wait(85)
  except (OSError, EOFError):pass

def relay():
 a=Scene('head',1);r=a.roots[0];time.sleep(1)
 for kind in ['close','busy','eof','hang','linger']:
  s='t'+kind;a.open(r,s);a.hook(r,s,'stop');q=Relay(a,kind);pid=a.daemon();start=now();child=a.hook(r,s,'waiter','Stop',more=dict(XDG_RUNTIME_DIR=str(q.folder)),ms=80000)
  reached=q.started.wait(4);print('RELAY',kind,'started',reached,'acts',q.acts[:12]);assert reached
  time.sleep(4 if kind!='linger' else 62);print('RELAY',kind,'elapsed',round(now()-start,2),'call-count',len(q.calls),'poll times',[round(t-start,3) for t in q.polls[:40]],'daemon',stats(pid),'waiter',child.poll());assert len(q.polls)<20
  a.hook(r,s,'user-prompt-submit');q.done.set();q.server.close();print('RELAY',kind,'exit',child.wait(8),child.stdout.read()[:80],child.stderr.read()[:160]);assert child.returncode==0
 a.stop()
if __name__=='__main__' and sys.argv[1]=='relay':relay()
if __name__=='__main__' and sys.argv[1].startswith('turn'):
 import turn
 turn.main(int(sys.argv[1].split('-')[1]))
if __name__=='__main__' and sys.argv[1]=='first':import first
if __name__=='__main__' and sys.argv[1].startswith('more'):
 import more
 n=int(sys.argv[1].split('-')[1]);more.methods(n);more.fresh(n)
if __name__=='__main__' and sys.argv[1]=='short':import short
if __name__=='__main__' and sys.argv[1]=='default':import importlib;importlib.import_module('default')
if __name__=='__main__' and sys.argv[1].startswith('retry-'):import retry
if __name__=='__main__' and sys.argv[1]=='renew':import renew
if __name__=='__main__' and sys.argv[1]=='last':import last
if __name__=='__main__' and sys.argv[1]=='cause':import cause
if __name__=='__main__' and sys.argv[1]=='votes':import votes
