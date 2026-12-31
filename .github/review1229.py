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
head=['head-sh','head-rs'];fails=[]
places=[N,B.parent,runtime('0.1.100').parent]
valid='.squeal-'+'df'*16
def letters():
 for place in places:
  for s in ['.squeal-backups',valid]:write(place/s/'my-drafts/letter',b'unrelated backup',0o640)
  write(place/'.squeal-invoice',b'other',0o600)
def stopped(w,where):
 p=cmd(w,cut=where,check=False);print('STOP',w,where,'rc',p.returncode,p.stderr[-135:].strip());assert p.returncode in [-9,137] and 'CUT '+where in p.stderr
 return json.loads(J.read_bytes()) if J.exists() else {}
def recover(r):
 p=cmd(r,'recover',check=False);print('REPAIR',r,'rc',p.returncode,p.stdout[:74].strip(),p.stderr[-115:].strip());assert 'Repaired an installation' in p.stdout and not J.exists()
def loss(pre):
 after=snapshot();return [k for k in pre if pre[k]!=after.get(k) and not stat.S_ISDIR(pre[k][0])]
# Replay the original interrupted beta.261 and both new writers. No edits to their records.
for w in ['base-rs']+head:
 for r in head:
  with home(2,3500,False,True):
   letters();before=snapshot();j=stopped(w,'published0');print('PLAN',w,len(j['changes']),j['made'],j.get('temp'));assert j['changes'] and ('temp' in j)==(w in head)
   recover(r);bad=loss(before);print('REPLAY',w,r,'temp',j.get('temp'),'loss',bad);assert not bad
   cmd(r);cmd(r,'undo');bad=loss(before);print('FOLLOW',r,'loss',bad);assert not bad
print('FIRST STAGE COMPLETE');(T/'first-good').touch()
def trial(fn,*args):
 try:fn(*args)
 except Exception:
  traceback.print_exc(limit=3);fails.append((fn.__name__,*args))
def phase(w,r,where):
 with home(14,940000,False,True):
  letters();before=snapshot();j=stopped(w,where);temp=j.get('temp');debris=[k for k in snapshot() if k not in before and re.fullmatch(r'(.*/)?\.squeal-[a-f0-9]{32}',k)]
  if j:
   assert j['schemaVersion']==2 and re.fullmatch(r'\.squeal-[a-f0-9]{32}',temp) and all(P(k).name==temp for k in debris)
   recover(r)
  else:assert where in ['record-dir0','written0']
  bad=loss(before);after=snapshot();left=[k for k in debris if k in after];print('BOUNDARY',w,r,where,'temp',temp,'changes',len(j.get('changes',[])),'created',debris,'left',left,'loss',bad);assert not bad
  cmd(r);cmd(r,'undo');bad=loss(before);print('RETRY',w,r,where,bad);assert not bad and not J.exists()
for w,r in [head,head[::-1]]:
 for where in ['record-dir0','written0','published0','spill-dir1','record-dir1','written1','published1','plugin-dir2','bin-dir2','record-dir2','written2','published2']:
  trial(phase,w,r,where)
# Check the fresh-native-home refusal with the same encoded length as round 2.
for w in head:
 with home(700,404436,False,False):
  N.rename(R/('aside-'+w));before=snapshot();p=cmd(w,check=False);out=p.stderr;after=snapshot();delta=diff(before,after);print('TEXT',w,p.returncode,out[-480:],'delta',delta[:6]);assert p.returncode==1 and 'take 361 MB, and Squeal can keep 360 MB. No installed files were changed.' in out and all(k not in before and stat.S_ISDIR(after[k][0]) for k in delta)
# Bad names in an otherwise intact schema-1 journal. The control writer uses no temp field.
for r in head:
 for name in ['../.squeal-backups','.squeal-backups',valid]:
  with home(2,3500,False,True):
   letters();write(H/'.squeal-backups/my-drafts/letter',b'outside');before=snapshot();j=stopped('base-rs','published0');assert 'temp' not in j
   j['temp']=name;write(J,json.dumps(j).encode(),0o600);recover(r);print('NAMED',r,name,'loss',loss(before))
 # Genuine name, genuine transaction, no change to the record. A restored folder now occupies that name, not a pending write.
 with home(2,3500,False,True):
  before=snapshot();j=stopped(r,'published0');target=B.parent/j['temp'];assert not target.exists();f=target/'my-drafts/letter';write(f,b'unrelated backup',0o640);recover(r);print('REPLACEMENT',r,j['temp'],'letter',f.exists(),'old loss',loss(before))
print('ERRORS',fails);assert not fails
