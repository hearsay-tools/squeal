import os,sys,shutil,json,subprocess as sp,time,tempfile,threading,traceback,sqlite3
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
prog=['node','--disable-warning=ExperimentalWarning',stable] if wh=='stable' else [native]
print('BUILD',wh,sp.check_output([*prog,'--version']).decode().strip())
TEST="""import test from 'node:test';import fs from 'node:fs';test('works',async()=>{const v=globalThis.v??0;fs.appendFileSync('../ran',String(v));if(v===3)await new Promise(r=>setTimeout(r,1500));if(v!==1&&v!==3)throw Error('wrong '+v)});"""
def put(f,n):
 tmp=f.with_suffix('.next');tmp.write_text(f'globalThis.v={n};');tmp.replace(f)
class Case:
 def __init__(self,k,body=TEST,settings=None):
  self.k=k;self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1'}
  for key,d in dict(TMPDIR='t',XDG_RUNTIME_DIR='r',XDG_CONFIG_HOME='cfg',XDG_CACHE_HOME='c',XDG_STATE_HOME='state',XDG_DATA_HOME='data').items():
   self.e[key]=str(h/d);(h/d).mkdir(mode=0o700)
  self.repo=p=h/'a/repo';p.mkdir(parents=True);self.db=p/'.git/squeal/store.sqlite';self.ran=h/'a/ran';self.name='a.test.mjs';self.opts=''
  (p/'node_modules').mkdir();(p/'.gitignore').write_text('node_modules/\n');(p/'squeal.config.json').write_text(json.dumps(settings or {'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False}}));(p/self.name).write_text(body)
  self.git('init','-q');self.commit()
 def git(self,*a):sp.run(['git',*a],cwd=self.repo,env=self.e,check=True)
 def commit(self):self.git('add','-A');self.git('-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','setup')
 def rows(self):
  if not self.db.exists():return 'no db'
  try:
   with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
    return [db.execute(q).fetchall() for q in ['select path,key,pending from test_file_keys','select substr(key,1,10),outcome from results']]
  except Exception as x:return str(x)
 def cli(self,label,*a,empty=False):
  env=self.e.copy();
  if self.opts and not empty:env['NODE_OPTIONS']=self.opts
  x=sp.run([*prog,*a],cwd=self.repo,env=env,capture_output=True,timeout=22)
  out=x.stdout.decode(errors='replace');err=x.stderr.decode(errors='replace');msg=(out[:780],err[-300:]);
  try:
   d=json.loads(out);sel=d['selection'];msg=(sel.get('result'),sel.get('reason'),str(d.get('failedRunners'))[:140])
  except Exception:pass
  print('ROW',wh,self.k,label,x.returncode,msg,'ran',self.ran.read_text() if self.ran.exists() else '-',self.rows(),flush=True)
  return x.returncode
 def status(self,label,empty=False):return self.cli(label,'status','--wait','4200','--json',self.name,empty=empty)
 def start(self):return self.cli('start','start')
 def stop(self):return self.cli('stop','stop',empty=True)
 def run(self):return self.cli('run','run','--all','--wait','8000')
def boundary(k):
 c=Case(k,("import '../boot.cjs';" if k=='imports' else '')+TEST);d=c.repo.parent;p=d/'boot.cjs';put(p,1)
 if k=='declared':
  config=c.repo/'squeal.config.json';v=json.loads(config.read_text());v['inputs']=['../boot.cjs'];config.write_text(json.dumps(v));c.commit();c.opts=''
 if k in ('second','second-same'):c.opts=f'--require={p}'
 try:
  c.start();c.run();c.status('A');print('DESC',wh,k,descs(c))
  if wh=='base' and k.startswith('second'):return
  if k.startswith('second'):
   c.stop();b=c.h/'b';b.mkdir();other=b/'repo';c.git('worktree','add','-q','--detach',other);(other/'node_modules').mkdir();p=b/'boot.cjs';put(p,1 if k=='second-same' else 2);c.opts=f'--require={p}';c.repo=other;c.ran=b/'ran';c.start();c.status('B');c.cli('forced','run','--force','--all','--wait','9000');c.status('Bforced')
  else:put(p,2);c.status('edit');c.cli('forced','run','--force','--all','--wait','9000');c.status('forced-end')
 finally:c.stop()
def remote(plan):
 c=Case('remote-'+plan);h=c.h;p=c.repo.parent/'boot.cjs';put(p,2);c.opts=f'--require={p}';c.e.pop('XDG_CONFIG_HOME');c.e.pop('XDG_CACHE_HOME');c.e['PATH']=str(h)+':'+c.e['PATH']
 cfg=h/'.config/squeal/pools.json';cfg.parent.mkdir(parents=True);cfg.write_text(json.dumps({'repositories':{str(c.repo):{'target':'fake','start':'on-demand','runners':['node-test'],'lanes':'all','planning':plan,'whenLost':'not-run','diskCheck':{'enabled':False}}}}))
 # Local test transport as in daemon/remote.rs, with the other shell's own preload.
 ssh=h/'ssh';ssh.write_text('''#!/usr/bin/env python3
import os,sys,shlex,pathlib
P=pathlib.Path;h=P(__file__).parent;there=h/'there';there.mkdir(exist_ok=True);os.environ['HOME']=str(there);os.environ.pop('NODE_OPTIONS',None);os.chdir(there)
cmd=sys.argv[-1];a=shlex.split(cmd)
if 'runner-host' in a:
 root=P(a[a.index('runner-host')+1]);assert root.is_relative_to(h),root
 boot=root.parent/'boot.cjs';boot.parent.mkdir(parents=True,exist_ok=True);boot.write_text('globalThis.v=1;');os.environ['NODE_OPTIONS']='--require='+str(boot)
 (h/'remote-seen').write_text(str(root.parent/'ran'))
os.execv('/bin/sh',['sh','-c',cmd])
''');ssh.chmod(0o700)
 try:
  c.start();c.run();c.status('remote-verdict');c.cli('full','status','--full');c.stop();f=h/'remote-seen';mark=P(f.read_text()) if f.exists() else None
  print('REMOTE',wh,plan,'ran-there',mark.read_text() if mark and mark.exists() else '-', 'launched',bool(mark),'descriptors',descs(c))
  cfg.rename(h/'pools-aside');c.start();c.status('local-again');c.cli('local-force','run','--all','--force','--wait','8000');c.status('forced-end')
 finally:c.stop()
def descs(c):
 try:
  with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:return [json.loads(d)['files'] for d, in db.execute('select descriptor from environments')]
 except Exception as x:return str(x)
for k in (['imports','declared','remote','local'] if wh=='base' else ['imports','declared','second','second-same','remote','local']):
 try:remote(k) if k in ('remote','local') else boundary(k)
 except Exception:traceback.print_exc()
