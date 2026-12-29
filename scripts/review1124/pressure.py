from disk_snapshot import *
import contextlib
assert os.getenv('GITHUB_ACTIONS')=='true' and os.getenv('RUNNER_ENVIRONMENT')=='github-hosted'
version,fs,n=sys.argv[1:4]; out=Path(os.environ['RUNNER_TEMP'])/'out'
def space(p):
 st=os.statvfs(p);return st.f_bavail*st.f_frsize
@contextlib.contextmanager
def device():
 with tempfile.TemporaryDirectory(prefix='iso-') as name:
  parent=Path(name);mount=parent/'m';mount.mkdir();image=parent/'volume'
  def sudo(*args):sp.run(['sudo',*args],check=True)
  if fs in ('tmpfs','unfilled'):sudo('mount','-t','tmpfs','-o','size=12m,mode=0700,uid='+str(os.getuid()),'tmpfs',mount)
  else:
   with image.open('wb') as v:v.truncate(384*1024*1024)
   if fs=='ext4':sudo('mkfs.ext4','-q','-F','-m','0','-b','4096','-E','lazy_itable_init=0',image)
   else:sudo('mkfs.xfs','-f','-q',image)
   sudo('mount','-o','loop',image,mount)
  try:
   assert mount.is_mount() and space(mount)<400*1024*1024
   sudo('chown',str(os.getuid()),mount);yield mount
  finally:
   if sp.run(['sudo','umount',mount]).returncode:sudo('umount','--lazy',mount)
def fill(mount,kib):
 target=kib*1024;filler=mount/'filler'
 with filler.open('wb',buffering=0) as f:
  if fs=='tmpfs':
   try:
    while True:f.write(b'z'*4096)
   except OSError as e:assert e.errno==28,e
   f.truncate(f.tell()-target)
  else:
   os.fsync(f.fileno());length=space(mount)-4*1024*1024;os.posix_fallocate(f.fileno(),0,length)
   for _ in range(10):
    os.fsync(f.fileno());delta=space(mount)-target
    if not delta:break
    if delta<0:f.truncate(length+delta)
    else:
     try:os.posix_fallocate(f.fileno(),length,delta)
     except OSError:
      delta=delta//8192*4096;os.posix_fallocate(f.fileno(),length,delta)
    length+=delta
 available=space(mount);assert available==target,(available,target)
 return filler,available
def saved(f,old):
 with tempfile.TemporaryDirectory() as tmp:
  for p in f.store.glob('store.sqlite*'):shutil.copyfile(p,Path(tmp)/p.name)
  try:
   with contextlib.closing(sqlite3.connect(Path(tmp)/'store.sqlite')) as db:
    return old <= {r[0] for r in db.execute('select distinct run_id from results')}
  except sqlite3.Error:return False
def details(f):
 result={}
 with tempfile.TemporaryDirectory() as tmp:
  for p in f.store.glob('*.sqlite*'):
   if not p.is_file():continue
   shutil.copyfile(p,Path(tmp)/p.name)
  for name in ['store','code','lint']:
   file=Path(tmp)/(name+'.sqlite')
   if not file.exists():continue
   with contextlib.closing(sqlite3.connect(file)) as db:
    result[name]=db.execute('pragma integrity_check').fetchall()
    if name=='store':result['result']=db.execute('select c.full_name,r.outcome,r.run_id from results r join checks c on c.id=r.check_id').fetchall()
 return result
def trial(mount,i,kib):
 f=Native(str(mount));f.env['XDG_RUNTIME_DIR']=os.environ['TMPDIR'];COMMANDS['head']=HEAD[:]
 try:
  snap,old=f.seed_native();want=hash_files(f)
  if version not in ['r3','trace']:
   COMMANDS['head']=[os.environ['TEST_BIN']];f.env['SQUEAL_RUNNER_HOST']=os.environ['TEST_BUNDLE']
  assert hash_files(f)==want
  started=f.run('head','start',timeout=20);assert started['rc']==0,started
  hook=f.hook();f.await_rows('original');owned=owner(f);assert owned,('missing owner',version)
  if fs=='unfilled':
   d=f.db();checkpoint=d.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchall();d.close()
   before=header(f);filler=None;available=space(mount)
  else:
   checkpoint=json.loads(sp.check_output([sys.executable,'-c',"import sqlite3,json,sys;d=sqlite3.connect(sys.argv[1]);print(json.dumps(d.execute('PRAGMA wal_checkpoint(TRUNCATE)').fetchall()));d.close()", f.store/'store.sqlite'],timeout=10))
   assert os.getpid() not in holders(f)
   before=header(f);original=details(f);filler,available=fill(mount,kib)
  (f.root/'x.test.mjs').write_text("import t from 'node:test';t('pass-under-full',()=>{});t('fail-under-full',()=>{throw Error('E'.repeat(800000))});")
  time.sleep(2);pre=header(f);status=f.run('head','status',timeout=6);live=header(f)
  mark=f.store/'store.sqlite.check-failed';mark_value=mark.read_text() if mark.exists() else None
  if filler:filler.unlink()
  recovery=[]
  if kib==0:
   for attempt in range(2):
    start=f.run('head','start',timeout=15);recovery.append(start)
    if start['rc']==0:break
    time.sleep(.5)
   tag='free-again';f.edit(tag)
   try:recovery.append({'fresh':f.await_rows(tag,6)})
   except Exception as e:recovery.append({'error':str(e)})
  remaining=end_owner(f,owned)
  stopped=header(f);judge=oracle(f);kept=saved(f,old)
  final=details(f)
  row=dict(recovery=recovery,original=original,final=final,seed=list(old),version=version,fs=fs,i=i,kib=kib,available=available,before=before,pre=pre,live=live,stopped=stopped,oracle=judge,kept=kept,remaining=remaining,checkpoint=checkpoint,mark=mark_value,status=status,owner=owned,started=started,hook=hook)
  print('RESULT',i,version,fs,available,before['size'],pre['magic'],stopped['size'],judge,kept,flush=True)
  with (out/'results.jsonl').open('a') as h:print(json.dumps(row),file=h)
 finally:end_owner(f,owner(f));f.close();gc.collect()
if fs!='unfilled':os.environ['ISOLATE']='1'
for i,kib in enumerate([400]*int(n)+ (list(range(0,2049,64)) if fs=='tmpfs' else [])):
 if version=='trace':
  mount=Path(os.environ['TRACED_MOUNT']);assert mount.is_mount() and space(mount)<13000000;trial(mount,i,400)
 else:
  with device() as mount:trial(mount,i,kib)
