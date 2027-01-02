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
   s='session'+str(i);a.open(r,s);a.hook(r,s,'stop');ws.append((r,s,a.hook(r,s,'waiter','Stop')))
 time.sleep(8);t=now()
 for at in [0,60,300,600,900,1200]:
  time.sleep(max(0,t+at-now()));alive=[p for _,_,p in ws if p.poll() is None]; print('SOAK',at,len(alive),collections.Counter(Path(f'/proc/{p.pid}/wchan').read_text() for p in alive),stats(pid));assert len(alive)==96
 for r,s,p in ws:
  a.hook(r,s,'user-prompt-submit'); assert p.wait(4)==0 and not p.stderr.read()
 print('released',stats(pid));a.stop()
if __name__=='__main__' and sys.argv[1]=='soak':soak()
