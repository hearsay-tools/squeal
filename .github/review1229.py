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
def home(n=14,size=3500,held=True,user=False,real=False):
 with tempfile.TemporaryDirectory(dir=R) as trash:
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
def basic(w,user=False):
 with home(2,200,True,user) as pre:
  cmd(w); after=snapshot();cmd(w,'undo');post=snapshot()
  print('NORMAL',w,'user',user,'after missing',sorted(pre.keys()-after.keys())[:5],'rollback',info(pre,post))
  if not user:
   z=U.read_bytes(); U.write_bytes(z[:-1]+b'!');B.chmod(0o755);delta=diff(post,snapshot());print('NEGATIVE',delta);assert delta==['bin/squeal','notes']
def live(w):
 with home(2,400,False,False,True) as pre:
  f=runtime('0.1.100');session('0.1.101');pre=snapshot()
  code='''import fs from 'node:fs';let paths=process.argv.slice(1);for(let f of paths){let m=await import(f); if(typeof m.runRuntimeHook!=='function')process.exit(2)}console.log('loaded'); process.stdin.once('data',async()=>{for(const f of paths){try{await import(f+'?reload');console.log('present')}catch(e){console.log(e.code)}}});'''
  with sp.Popen([node,'--input-type=module','-e',code,f,runtime('0.1.101')],cwd=H,env=env,stdin=sp.PIPE,stdout=sp.PIPE,text=True) as proc:
   try:
    assert proc.stdout.readline().strip()=='loaded'; assert str(f) in P('/proc',str(proc.pid),'cmdline').read_text()
    sp.run([node,'--import','tsx','--input-type=module','-e',"import {pruneVersions} from './src/harness/shared/version-copies.ts';pruneVersions(process.argv[1],'0.1.812')",D],env=env,check=True)
    assert not diff(pre,snapshot()),'stable pruned'
    cmd(w); h=json.loads((N/'previous.json').read_bytes());kept=[o['path'].split('/')[-3] for o in h['originals'] if o['path'].endswith('/runtime.mjs') and o['original']]
    cmd(w,'undo');post=snapshot();out,_=proc.communicate('go',timeout=10)
    print('LIVE',w,'stable kept both; saved',kept,'reimport unpinned+pinned',out.splitlines(),'rollback',info(pre,post), 'files',diff(pre,post)[:2]);assert proc.returncode==0
   finally:
    if proc.poll() is None:proc.terminate()
def mass(w,held):
 with home(400,375000,held) as pre:
  p=cmd(w,check=False);print('MASS',w,'pinned',held,'rc',p.returncode,'seconds',p.elapsed,p.stderr[-240:]);
  if p.returncode:
   print('failed install delta', info(pre,snapshot()));return
  active=snapshot(); h=json.loads((N/'previous.json').read_bytes());rs=[o for o in h['originals'] if o['path'].endswith('/runtime.mjs')];print('records',len(rs),'saved',sum(o['original']!=None for o in rs),'target',os.readlink(N/'current'))
  assert all(b'Written by Squeal' in P(o['path']).read_bytes() for o in rs) and len(rs)==401
  q=cmd('head-rs','undo',check=False);print('MASS via head-rs rollback',w,q.returncode,q.elapsed,q.stderr[-240:],info(pre,snapshot()),'journal',J.exists(),S.exists())
  assert not q.returncode

def trace(w,big):
 with home(size=940000 if big else 3500) as pre:
  q=cmd(w,cut=-1);steps=[(int(i),s) for i,s in re.findall(r'STEP (\d+) (.+)',q.stderr)]; post=snapshot();cmd(w,'undo');rolled=snapshot();print('TRACE',w,big,len(steps),'timing',q.elapsed, 'rollback',info(pre,rolled),'distinct',[(i,s) for i,s in steps if not s.startswith('/tools/pending/') and 'runtime.mjs' not in s]);assert len(steps)>22
  return post,rolled,steps

def state_delta(a,b):
 # Report every raw delta. A killed atomic write can strand an unpublished temp or empty parent.
 d=diff(a,b);bad=[s for s in d if not(s=='tools/versions' or s.startswith('tools/pending/') or s=='tools/pending' or '/.squeal-' in s)]
 return bad,len(d)-len(bad)
def kill(w,big,at,reader,preNew,preRollback,older=False):
 with home(size=940000 if big else 3500) as pre:
  p=cmd(w,cut=at,check=False);assert p.returncode in [-9,137] and f'STEP {at} ' in p.stderr,(p.returncode,p.stderr[-250:]); schema=json.loads(J.read_bytes())['schemaVersion'] if J.exists() else 0
  side='new' if (N/'current').is_symlink() else 'old'; target=preNew if side=='new' else pre
  if older:
   before=snapshot();r=cmd(reader,'recover',check=False);print('OLDER READER',w,at,reader,schema,r.returncode,r.stderr[-250:],'changes',diff(before,snapshot())[:3]);assert schema==2 and r.returncode and 'unknown state' in r.stderr and not diff(before,snapshot());reader='head-'+reader.split('-')[1]
  if schema:
   r=cmd(reader,'recover',check=False);assert 'Repaired an installation' in r.stdout and not J.exists(),(r.returncode,r.stdout[-180:],r.stderr[-260:]);assert not S.exists()
  bad,remnants=state_delta(target,snapshot()); print('CUT',w,big,at,schema,reader,side,'temp/dirs',remnants,'unexpected',len(bad),bad[:2])
  if bad:
   assert bad==['tools/hooks'] and (N/'hooks').is_dir() and not list((N/'hooks').iterdir()),bad
   print('HOOK DIR after repair',w,big,at,'mode',oct((N/'hooks').stat().st_mode))
  cmd(w);bad,_=state_delta(preNew,snapshot());assert not bad,('reinstall',bad[:4]);assert not S.exists() and not J.exists()
  cmd(w,'undo');bad,_=state_delta(preRollback,snapshot());assert not bad,('undo',bad[:4]);assert not S.exists() and not J.exists();return schema

def cuts(w,big):
 new,rollback,steps=trace(w,big); journals=[i for i,f in steps if f=='/tools/pending.json']; current=next(i for i,f in steps if f=='/tools/current'); first=journals[0];last=len(steps)-1
 other='rs' if w.endswith('sh') else 'sh'; reader='head-'+other
 if w.startswith('base'):
  indices=[first+3,current]
 else:
  indices=sorted(set([first,first+1,first+6,*journals,journals[-1]-1,current-2,current-1,current,current+1,current+5,last]+([0,5,first-1] if first else [])))
  if big:
   trial('schema2 refusal',kill,w,big,current,'base-'+other,new,rollback,True)
 for i in indices:
  try:kill(w,big,i,reader if i%2 or w.startswith('base') else w,new,rollback)
  except Exception:
   traceback.print_exc(limit=2);fails.append(('cut',w,big,i))
 print('completed',w,big,indices)
def deny(w):
 with home(size=940000) as pre:
  p=cmd(w,deny=True,check=False); print('DENY',w,p.returncode,p.stderr[-400:], 'journal',J.exists(),S.exists());assert p.returncode and 'DENY chmod=0' in p.stderr
  if S.exists():S.chmod(0o700)
  bad,extra=state_delta(pre,snapshot());print('denied',bad[:4],extra);assert not bad
  cmd(w);cmd(w,'undo');print('denied then install+undo',info(pre,snapshot()));assert not S.exists() and not J.exists()
# Supplemental evidence only. Keep the four observed extra directories visible.
def disk(w):
 import tarfile
 with home(size=940000):
  sp.run(['sudo','mount','-t','tmpfs','-o',f'size=128m,mode=0700,uid={os.getuid()},gid={os.getgid()}','tmpfs',N],check=True)
  try:
   (N/'versions').mkdir(mode=0o700)
   reserve=3*1024**2
   if w.endswith('rs'):
    with tarfile.open(source/'squeal-linux-x64.tar.gz') as tar:reserve+=sum((e.size+4095)//4096*4096 for e in tar)
   filler=N/'ballast';filler.touch(); pre=snapshot()
   with filler.open('wb') as f:os.posix_fallocate(f.fileno(),0,shutil.disk_usage(N).free-reserve)
   p=cmd(w,cut=-1,check=False);print('DISK',w,p.returncode,p.stderr[-580:]);assert p.returncode and ('ENOSPC' in p.stderr or 'No space left' in p.stderr) and '/tools/pending/' in p.stderr
   filler.write_bytes(b'');bad,extra=state_delta(pre,snapshot());print('DISK after',w,bad,extra);assert not bad
   cmd(w);cmd(w,'undo');post=snapshot();print('DISK retry',w,info(pre,post));assert not (pre.keys()-post.keys()) and not J.exists() and not S.exists()
  finally:sp.run(['sudo','umount',N],check=True)
def more(w,big):
 new,rollback,steps=trace(w,big); first=next(i for i,f in steps if f=='/tools/pending.json');current=next(i for i,f in steps if f=='/tools/current');other='rs' if w.endswith('sh') else 'sh'; reader='head-'+other
 if w.startswith('base'):
  indices=[current-2,current-1] if w.endswith('sh') else [first+4,current]
 else:
  indices=[first+i for i in [2,3,4,5,7,8,9,10,11,12,13]]
  if w.endswith('sh'):indices.extend([current-2,current-1])
 for i in indices:
  try:
   by=('base-'+other) if not big and w.startswith('head') and i==first+4 else reader
   kill(w,big,i,by,new,rollback)
  except Exception:
   traceback.print_exc(limit=2);fails.append(('cut',w,big,i))
 print('verified followup',w,big,indices)
for w in ways[2:]:trial('disk full',disk,w)
for big in [False,True]:
 for w in ways:trial('additional cuts',more,w,big)
for held in [True,False]:trial('400 versions shell to Rust',mass,'head-sh',held)
print('SUPPLEMENT ERRORS',fails)
if fails:raise SystemExit(1)
