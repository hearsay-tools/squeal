from review1272 import *
def setup(p):
 for name in ['out','other']:
  d=p.root/name; d.mkdir();(d/'one').touch()
def kill(p):
 procs=[]
 for proc in Path('/proc').glob('[0-9]*'):
  try:
   if proc.joinpath('exe').readlink()!=T/'bin'/p.tag:continue
   args=proc.joinpath('cmdline').read_bytes().split(b'\0');log(p.case,'daemon',proc.name,str(args))
   if str(p.home/'p/.git').encode() in args:procs.append(proc)
  except OSError:pass
 assert len(procs)==1
 os.kill(int(procs[0].name),signal.SIGKILL);sleep(.3);log(p.case,'killed',procs[0].name,not (procs[0]/'exe').exists())
def show_export(p):
 dest=p.home/'after.gz';p.run('export','--out',str(dest))
 if dest.exists():
  bundle=json.loads(gzip.open(dest,'rt').read());log(p.case,p.tag,'actual export',bundle['testFiles'][:1],bundle['results'][:2])
def moved(p,which='out'):
 (p.root/which/'late').touch();log(p.case,p.tag,'names',os.listdir(p.root/which),p.git('status','--porcelain'))
 try:
  p.gated(); show_export(p);p.run('status',file);p.run('why','names');p.wait(160);p.snap('held')
 finally:p.finish()

p=Project('base','without note');setup(p);p.seed();p.tag='head';(p.root/'out/late').touch();p.gated();show_export(p);p.snap('held');dest=p.home/'after.gz';data=json.loads(gzip.open(dest,'rt').read());assert data['testFiles'][0]['key']=='5d5b16ad89cdc26560c317fbf412f44b287186ece4b830184601542df722bca7';p.finish()
for tag in ['base','head']:
 for extra in [True,False]:
  q=Project(tag,'mismatch' if extra else 'match');q.git('clone','-q','--no-local',str(p.root),'../copy');q.root=q.home/'copy';q.db=q.root/'.git/squeal/store.sqlite';q.deps();setup(q)
  if extra:(q.root/'out/late').touch()
  log(q.case,tag,'truth',os.listdir(q.root/'out'),q.git('rev-parse','HEAD'),q.git('status','--porcelain'))
  q.run('ci','select','--base','HEAD','--export',str(dest),'--format','json');q.run('ci','select','--base','HEAD','--export',str(dest),'--format','json','--match-runner-env')
  q.run('start');sleep(1.3);q.snap('before import');q.run('import',str(dest));q.snap('at import');q.run('status');q.run('status',file);q.run('why','names');sleep(1);q.snap('before wait');q.run('status',file);q.run('why','names');q.wait();q.snap('after wait');q.run('why','names');q.run('stop')
