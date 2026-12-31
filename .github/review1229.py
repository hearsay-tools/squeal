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
def live(w,r):
 with home(2,400,False,False,True) as pre:
  f=runtime('0.1.100');session('0.1.101');pre=snapshot()
  code='''import fs from 'node:fs';let paths=process.argv.slice(1);for(let f of paths){let m=await import(f); if(typeof m.runRuntimeHook!=='function')process.exit(2)}console.log('loaded'); process.stdin.once('data',async()=>{for(const f of paths){try{await import(f+'?reload');console.log('present')}catch(e){console.log(e.code)}}});'''
  with sp.Popen([node,'--input-type=module','-e',code,f,runtime('0.1.101')],cwd=H,env=env,stdin=sp.PIPE,stdout=sp.PIPE,text=True) as proc:
   try:
    assert proc.stdout.readline().strip()=='loaded'; assert str(f) in P('/proc',str(proc.pid),'cmdline').read_text()
    sp.run([node,'--import','tsx','--input-type=module','-e',"import {pruneVersions} from './src/harness/shared/version-copies.ts';pruneVersions(process.argv[1],'0.1.812')",D],env=env,check=True)
    assert not diff(pre,snapshot()),'stable pruned'
    cmd(w); h=json.loads((N/'previous.json').read_bytes());kept=[o['path'].split('/')[-3] for o in h['originals'] if o['path'].endswith('/runtime.mjs') and o['original']]
    cmd(r,'undo');post=snapshot();out,_=proc.communicate('go',timeout=10)
    print('LIVE',w,r,'stable kept both; saved',kept,'reimport unpinned+pinned',out.splitlines(),'rollback',info(pre,post), 'files',diff(pre,post)[:2]);assert proc.returncode==0 and out.splitlines()==["present","present"] and len(kept)==3 and all(post.get(k)==v for k,v in pre.items())
   finally:
    if proc.poll() is None:proc.terminate()
head=['head-sh','head-rs'];base=['base-sh','base-rs']
# Distinct sibling names, including a syntactically valid journal folder, with user entries in each.
def sibling(w,r,big):
 with home(14,940000 if big else 3500,False,True):
  for name in ['squeal-journal-mine','squeal-journal-'+('de12'*8)]:
   write(N/name/'my-drafts/letter',b'my own',0o640);write(N/name/('c1'*32),b'my other file',0o644)
  pre=snapshot();u=cmd(w);after=snapshot();d=cmd(r,'undo');post=snapshot()
  newloss=[k for k in pre if k.startswith('tools/') and pre[k]!=after.get(k)]; loss=[k for k in pre if pre[k]!=post.get(k)];print('SIBLING',w,r,big,'rc',u.returncode,d.returncode,'loss',newloss,loss,info(pre,post));assert not newloss and not loss
for big in [False,True]:
 for w in head:
  for r in head:sibling(w,r,big)
for w in head:
 for r in head:live(w,r)
# No editing pending.json: stop after its first publication, before mkdir, then put a link or an unrelated directory there.
def stopped(w,big):
 p=cmd(w,cut=0,check=False); assert p.returncode in [-9,137] and 'STEP 0 /tools/pending.json' in p.stderr,p.stderr
 j=json.loads(J.read_bytes()); print('STOP',w,big,p.returncode,'schema',j['schemaVersion'],'changes',len(j['changes']),'made',j['made'],'files',len(j.get('saved',{}).get('files',[])));return j
def repair(r):
 p=cmd(r,'recover',check=False);print('REPAIR',r,'rc',p.returncode,'stdout',p.stdout[:105].strip(),'stderr',p.stderr[-140:].strip());assert 'Repaired an installation' in p.stdout and not J.exists()
for link in [True,False]:
 for w in head:
  for r in head:
   with home(size=940000,held=False,user=True) as pre:
    j=stopped(w,True);assert j['schemaVersion']==2 and j['changes']==[]
    folder=N/('squeal-journal-'+j['saved']['id']);assert not folder.exists()
    if link:folder.symlink_to(S,target_is_directory=True)
    else:folder.mkdir(mode=0o755)
    write(folder/'my-notes',b'not in record',0o640);write(folder/('cf'*32),b'not a blob')
    if link:write(S/j['saved']['files'][0],b'unrelated in link target')
    before=snapshot(); repair(r);after=snapshot();loss=[k for k in before if k.startswith(('tools/pending/','tools/squeal-journal-')) and before[k]!=after.get(k)]
    print('FOREIGN',w,r,'link',link,'loss',loss,'originals',info(pre,after));assert not loss
# An actual first pending.json from Rust beta.261 and an intact unrelated backup folder in the configured native home.
# The exact same killed writer for each reader; also check with the repaired Rust writer.
def interrupted(w,r):
 with home(2,3500,False,True):
  f=N/'.squeal-backups'/'my-drafts/letter';write(f,b'unrelated backup',0o640)
  before=snapshot();j=stopped(w,False);assert j['schemaVersion']==1
  print('FIRST change paths', [str(P(c['path']).relative_to(H)) for c in j['changes']]); assert f.exists();repair(r);after=snapshot()
  loss=[k for k in before if before[k]!=after.get(k)];print('INTERRUPTED',w,r,'before',before[str(f.relative_to(H))],'after',after.get(str(f.relative_to(H))),'lost',loss);return loss
for w in ['base-rs','head-rs']:
 for r in base+head:
  loss=interrupted(w,r)
  if r in base:assert not loss
  elif loss:raise SystemExit('BLOCKER unrelated backup removed during recovery')
print('FIRST STAGE COMPLETE')
