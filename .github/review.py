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
  out=x.stdout.decode(errors='replace');err=x.stderr.decode(errors='replace');msg=(out[:260],err[-300:]);
  try:
   d=json.loads(out);sel=d['selection'];msg=(sel.get('result'),sel.get('reason'),str(d.get('failedRunners'))[:140])
  except Exception:pass
  print('ROW',wh,self.k,label,x.returncode,msg,'ran',self.ran.read_text() if self.ran.exists() else '-',self.rows(),flush=True)
  return x.returncode
 def status(self,label,empty=False):return self.cli(label,'status','--wait','6500','--json',self.name,empty=empty)
 def start(self):return self.cli('start','start')
 def stop(self):return self.cli('stop','stop',empty=True)
 def run(self):return self.cli('run','run','--all','--wait','8000')
def options(k,p):return {'space':f'--require "{p}"','short':f'-r {p}','url':f'--import={p.as_uri()}'}.get(k,f'--require={p}')
def one(k):
 c=Case(k);d=c.repo.parent;p=d/({'space':'two words.cjs','url':'two words.mjs'}.get(k,'boot.cjs'));c.opts=options(k,p)
 if k=='link':
  put(d/'yes.cjs',1);put(d/'no.cjs',2);p.symlink_to('yes.cjs')
 elif k=='nested':
  p.write_text("require('./sub.cjs');");p=d/'sub.cjs';put(p,1)
 else:put(p,3 if k=='during' else 1)
 def edit():
  end=now()+14
  while now()<end and not c.ran.exists():time.sleep(.02)
  if c.ran.exists():print('EDIT_DURING',wh,c.ran.read_text());put(p,2)
 try:
  if k=='during':worker=threading.Thread(target=edit);worker.start()
  c.start();c.run()
  if k=='during':
   worker.join();c.status('after-during');c.stop();c.start();c.status('restart-after-during');return
  c.status('first')
  print('DESC',wh,k,descs(c))
  if wh=='base':return
  if k=='link':
   q=d/'swap';q.symlink_to('no.cjs');q.replace(p);c.status('changed-link');c.status('link-confirm');c.cli('forced-with-link','run','--force','--all','--wait','9000');c.status('after-force');c.stop();c.start();c.status('link-restart');put(d/'no.cjs',1);c.status('target-edited');return
  put(p,2);c.status('live-edit');
  if k=='nested':c.cli('nested-force','run','--force','--all','--wait','9000');c.status('after-force')
  put(p,1);c.status('back')
  if k not in ('equal','space'):return
  c.stop();c.start();c.status('same-env');c.stop();put(p,2);c.start();c.status('offline-edit');put(p,1);c.status('pre-remove');p.rename(d/'saved');c.status('removed',empty=True);put(p,2);c.status('returned-bad');put(p,1);c.status('returned-good');c.stop();c.opts='';c.start();c.status('without-env')
 finally:c.stop()
def descs(c):
 try:
  with sqlite3.connect(f'file:{c.db}?mode=ro',uri=True) as db:return [json.loads(d)['files'] for d, in db.execute('select descriptor from environments')]
 except Exception as x:return str(x)
for k in (['link','nested'] if wh!='stable' else ['link','nested','equal','space','url','short','during']):
 try:one(k)
 except Exception:traceback.print_exc()
