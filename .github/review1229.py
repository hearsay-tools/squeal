import os, json, stat, hashlib, subprocess as sp, tempfile, shutil, contextlib, time, collections, traceback, re
from pathlib import Path as P
T=P(os.environ['TMPDIR']); R=T/'journal'; R.mkdir(); H=R/'home'; N=H/'tools'; J=N/'pending.json'; S=N/'pending'
D=H/'.codex/plugins/data/squeal-hearsay'; V=D/'versions'; pin=D/'runtime/sessions'; B=H/'bin/squeal'; U=H/'notes'; source=R/'assets'; vers='0.2.0-beta.901'; fixture=R/'release'; repo=P.cwd(); node=shutil.which('node')
fixture.write_text('#!/bin/sh\necho '+vers+'\n');fixture.chmod(0o755)
sp.run([node,'--import','tsx','scripts/package-rust-bundle.ts','--binary',fixture,'--target','x86_64-unknown-linux-musl','--version',vers,'--out',source],check=True)
env=dict(HOME=str(H),PATH=str(P(node).parent)+':/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',XDG_RUNTIME_DIR=str(H/'run'),TMPDIR=str(R/'scratch'),SQUEAL_RELEASE_SOURCE=str(source),SQUEAL_BIN_DIR=str(B.parent),SQUEAL_NATIVE_HOME=str(N),XDG_STATE_HOME=str(H/'state'),XDG_CONFIG_HOME=str(H/'config'),XDG_DATA_HOME=str(H/'data'),XDG_CACHE_HOME=str(H/'cache'))
(R/'scratch').mkdir(); sha=lambda b:hashlib.sha256(b).hexdigest(); runtime=lambda name:V/name/'dist/runtime.mjs'
def write(f,b,mode=0o644):
 f.parent.mkdir(parents=True,exist_ok=True); f.write_bytes(b);f.chmod(mode)
def doc(f,obj): write(f,json.dumps(obj).encode()+b'\n')
def session(name):
 sid='s'+name; doc(pin/(sha(sid.encode())+'.json'),dict(schema=1,sessionId=sid,version=name))
def put(name,b,mode=0o644):
 write(runtime(name),b,mode);doc(V/name/'runtime.json',dict(schema=1,version=name,nodeFloor='22.19.0',files={'dist/runtime.mjs':dict(sha256=sha(b),mode=mode)}))
def snapshot():
 out={}
 for f in H.rglob('*'):
  m=f.lstat().st_mode
  data=os.readlink(f) if stat.S_ISLNK(m) else sha(f.read_bytes()) if stat.S_ISREG(m) else ''
  out[str(f.relative_to(H))]=(m,data)
 return out
def diff(a,b):return sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
def info(a,b):
 d=diff(a,b); x=[k for k in d if k in a]; y=[k for k in d if k not in a]; runtime_loss=[k for k in x if k.endswith('/dist/runtime.mjs') and k not in b]; changed=[k for k in x if k not in runtime_loss]; unexpected=[k for k in y if k!='state/squeal/installed' and not k.startswith('tools/versions/')]
 return dict(old=len(a),delta=len(d),missingRuntime=len(runtime_loss),otherOld=changed[:6],added=len(y),extra=unexpected[:4])
@contextlib.contextmanager
def home(n=14,size=3500,held=True,user=False,real=False,disk=False):
 with tempfile.TemporaryDirectory(dir=R) as trash:
  if disk:
   H.mkdir()
   sp.run(['sudo','mount','-t','tmpfs','-o',f'size=192m,mode=0700,uid={os.getuid()},gid={os.getgid()}','tmpfs',H],check=True)
   assert shutil.disk_usage(H).total==192*1024**2
  try:
   for f in [N/'versions',B.parent,H/'run',H/'state/squeal',pin]:f.mkdir(parents=True,mode=0o700)
   shutil.copy2('plugins/codex/bin/squeal-launcher',B); B.chmod(0o751)
   shutil.copytree('plugins/codex',H/'.codex/plugins/cache/hearsay/squeal/1.0.4')
   write(U,b'\0\xffmine\n',0o640); (H/'ref').symlink_to('notes');write(H/'.codex/config.toml',b'# untouched\n',0o600)
   if user:write(S/'my-drafts/letter',b'not part of Squeal',0o640)
   doc(D/'runtime/current.json',dict(schema=1,version='0.1.812'))
   put('0.1.812',b'export function runRuntimeHook(){}\n',0o640)
   for i in range(n):
    name=f'0.1.{100+i}'
    b=('export function runRuntimeHook(){return "'+name+'"}\n//').encode().ljust(size,b'a')
    if real and i==0:
     shutil.copytree('plugins/codex/seed',V/name)
     mf=V/name/'runtime.json'; m=json.loads(mf.read_bytes());m['version']=name
     pf=V/name/'.codex-plugin/plugin.json';p=json.loads(pf.read_bytes());p['version']=name;doc(pf,p);m['files']['.codex-plugin/plugin.json']['sha256']=sha(pf.read_bytes());doc(mf,m)
    else:put(name,b,0o640 if i%2 else 0o644)
    if held:session(name)
    os.utime(V/name,(1000000000,1000000000))
   yield snapshot()
  finally:
   if S.is_dir(): S.chmod(0o700)
   if disk:sp.run(["sudo","umount",H],check=True)
   if H.exists():H.rename(P(trash)/'finished')
def cmd(w,action='up',cut=None,deny=False,check=True):
 sh=w.endswith('sh'); key=w.split('-')[0]; cli=['sh',T/(key+'.sh')] if sh else [T/key,'update']
 e=env.copy()
 if action=='undo': cli+=['--rollback','--yes']
 elif action=='recover' and sh:cli+=['--native','--recover']
 else:
  cli+=['--prerelease','--version',vers,'--yes']+(['--codex'] if sh else [])
  if action=='recover':e['SQUEAL_RELEASE_SOURCE']=str(R/'absent')
 if cut!=None or deny:
  e.update(LD_PRELOAD=str(T/'steps.so'),TRIAL_HOME=str(H))
  if cut!=None:e['CUT']=str(cut)
  if deny:e['DENY']='yes'
 t=time.monotonic(); p=sp.run(cli,cwd=H,env=e,capture_output=True,text=True,timeout=300);p.elapsed=round(time.monotonic()-t,2)
 if check and p.returncode:raise Exception((w,action,p.returncode,p.stdout[-250:],p.stderr[-500:]))
 return p
ways=['base-sh','base-rs','head-sh','head-rs'];fails=[]
def trial(name,fn,*args):
 print('TRIAL',name,*args[:4],flush=True)
 try:fn(*args)
 except Exception:
  traceback.print_exc(limit=3);fails.append((name,args[:4]))
import tarfile
head=['head-sh','head-rs']
with tarfile.open(source/'squeal-linux-x64.tar.gz') as tar:stage=sum((e.size+4095)//4096*4096 for e in tar)
print('STAGED',stage)
def disk(w,action,phase):
 with home(size=940000,held=False,user=True,disk=True) as pre:
  if action=='undo':cmd(w)
  initial=snapshot();ballast=H/'ballast';ballast.touch();extra={}
  if phase in ['journal','spill']:
   budget=(stage if w.endswith('rs') and action=='up' else 0)+(3*1024**2 if phase=='spill' else 0)
   with ballast.open('wb') as f:os.posix_fallocate(f.fileno(),0,shutil.disk_usage(H).free-budget)
  else:
   extra=dict(FILL=str(1 if phase=='fullrecord' else 3 if action=='up' else 2),KEEP=str(0 if phase=='fullrecord' else 1536*1024))
  free=shutil.disk_usage(H).free;env.update(extra)
  try:p=cmd(w,action,cut=-1,check=False)
  finally:
   for k in extra:env.pop(k)
   remaining=shutil.disk_usage(H).free;ballast.write_bytes(b'')
  mid=snapshot();lost=[k for k in initial if initial[k]!=mid.get(k)]; user=[k for k in lost if k not in ['bin/squeal','tools/current','tools/previous.json','state/squeal/installed'] and not k.endswith('/dist/runtime.mjs')];print('DISK',w,action,phase,'free',free,remaining,'rc',p.returncode,'first',p.stderr[:120],'last',p.stderr[-410:],'pending',J.exists(),'changed',len(lost),lost[:4],'user',user,'extra',info(initial,mid))
  a=cmd(w,action,check=False); print('RETRY',a.returncode,a.stdout[-135:],a.stderr[-210:]);b=cmd(w,'undo',check=False) if action=='up' else None;post=snapshot();loss=[k for k in pre if pre[k]!=post.get(k)];journals=[k for k in post if k.startswith(('tools/pending.json','tools/squeal-journal-'))];print('AFTER',w,action,phase,'rc',a.returncode,b.returncode if b else None,'loss',loss[:5], 'journals',journals[:3],info(pre,post))
  assert not user and not loss and not journals and not a.returncode and (not b or not b.returncode)
  assert p.returncode and ('ENOSPC' in p.stderr or 'No space left' in p.stderr) and (not extra or 'FILL publication=' in p.stderr)
for w in head:
 for action in ['up','undo']:
  for phase in ['journal','spill','fullrecord','publish']:trial('disk',disk,w,action,phase)
print('DISK ERRORS',fails)
# Two genuine archives. The second update sees history from beta.261 and an existing native pointer.
second='0.2.0-beta.902'; orig=vers;source2=R/'assets2';fixture.write_text('#!/bin/sh\necho '+second+'\n')
sp.run([node,'--import','tsx','scripts/package-rust-bundle.ts','--binary',fixture,'--target','x86_64-unknown-linux-musl','--version',second,'--out',source2],check=True)
limit=360<<20; enc=lambda n:(n+2)//3*4; overhead=enc(P('plugins/codex/bin/squeal-launcher').stat().st_size)+enc(len(b'export function runRuntimeHook(){}\n'));n=700; size=((limit-overhead)//(4*n)+1)*3
print('LIMIT',limit,'launcher+current',overhead,'raw',n*size,'encoded',n*enc(size)+overhead,'one fewer',(n-1)*enc(size)+overhead,'seed',P('plugins/codex/seed/dist/runtime.mjs').stat().st_size,'mem',P('/proc/meminfo').read_text().splitlines()[0])
def select(later):
 global vers
 vers=second if later else orig;env['SQUEAL_RELEASE_SOURCE']=str(source2 if later else source)
def refuse(w,later):
 before=snapshot();p=cmd(w,check=False);after=snapshot();out=p.stdout+p.stderr;delta=diff(before,after);print('REFUSAL',w,later,p.returncode,p.elapsed,'text',out[-650:],'delta',len(delta),delta[:10]);assert p.returncode and 'Squeal can keep 360 MB' in out
 path=P(out.split('folders of the oldest versions in ')[1].split(' and try again.')[0]);assert path==V
 return path,delta
def retry(w,later,pre):
 directory,delta=refuse(w,later)
 with tempfile.TemporaryDirectory(dir=R) as q:
  oldest=directory/'0.1.100';oldest.rename(P(q)/oldest.name);wanted={k:v for k,v in pre.items() if not k.startswith(str(oldest.relative_to(H)))}
  p=cmd(w,check=False);hist=N/'previous.json';print('FOLLOW',w,later,'moved',oldest.name,'rc',p.returncode,p.elapsed,p.stderr[-450:],'history',hist.stat().st_size if hist.exists() else None,'current',os.readlink(N/'current') if (N/'current').is_symlink() else None);assert p.returncode==0
  a=cmd(w,'undo',check=False);post=snapshot();print('ROLLBACK',w,later,'rc',a.returncode,a.elapsed,a.stderr[-380:],'revived?',oldest.exists(),info(wanted,post));assert not a.returncode and not oldest.exists() and all(post.get(k)==v for k,v in wanted.items()) and not J.exists() and not delta
for later in [False,True]:
 for w in ['head-rs','head-sh']:
  select(False)
  with home(n,size,False,False) as pre:
   if later:
    p=cmd('base-rs',check=False);print('BASE-RS',w,'rc',p.returncode,p.elapsed,p.stderr[-350:],'history',(N/'previous.json').stat().st_size if (N/'previous.json').exists() else None)
    if p.returncode:fails.append(('base',w));continue
    select(True)
   trial('limit',retry,w,later,pre)
select(False)
# First run with no native home at all, including a direct check for persistent empty parent directories.
with home(n,size,False,False):
 for w in head:
  if N.exists():N.rename(R/('aside-'+w))
  trial('newhome',refuse,w,False)
print('ERRORS',fails);assert not fails
