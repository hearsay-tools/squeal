import os,sys,shutil,json,subprocess as sp,time,tempfile,pty,select,threading,traceback,hashlib,signal
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=T/'stable/plugins/pi/dist/cli/squeal.mjs'
now=time.monotonic
class Case:
 def __init__(self):
  self.h=h=P(tempfile.mkdtemp(dir=T,prefix='s'))
  self.e={'HOME':str(h),'PATH':os.environ['PATH'],'GIT_NO_REPLACE_OBJECTS':'1','SQUEAL_RELEASE_SOURCE':str(T/'assets'),'SQUEAL_RUNNER_HOST':str(src/'plugins/claude-code/dist/cli/squeal.mjs')}
  for key,d in dict(TMPDIR='t',XDG_RUNTIME_DIR='r',XDG_CONFIG_HOME='cfg',XDG_CACHE_HOME='c',XDG_STATE_HOME='state',XDG_DATA_HOME='data',SQUEAL_NATIVE_HOME='native',SQUEAL_BIN_DIR='bin',CLAUDE_CONFIG_DIR='claude',CODEX_HOME='codex').items():
   self.e[key]=str(h/d)
   if d in ('r','t','bin'): (h/d).mkdir(mode=0o700)
  assert len(str(h/'r/squeal/squeal-1234567890123456.sock'))<104
  self.launch=h/'bin/squeal';self.link=h/'native/current';shutil.copy2(src/'plugins/claude-code/bin/squeal-launcher',self.launch)
  self.ver=['--version','0.1.812'];self.sh=['sh',src/'install.sh','--native',*self.ver,'--antigravity'];self.rs=[native,'update',*self.ver]
 def run(self,*a,cwd=None,inp=b'',check=True,timeout=30):
  x=sp.run(a,cwd=cwd or self.h,env=self.e,input=inp,capture_output=True,timeout=timeout)
  if check and x.returncode:raise Exception(a,x.returncode,x.stdout[-500:],x.stderr[-1000:])
  return x
 def repo(self,name):
  p=self.h/name;p.mkdir();(p/'node_modules').mkdir();(p/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False},'interrupt':{'onRegression':True}}));(p/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{});")
  self.run('git','init','-q',cwd=p);self.run('git','add','.',cwd=p);self.run('git','-c','user.name=Review','-c','user.email=test@example.org','commit','-qm','setup',cwd=p);return p

import sqlite3
f=Case();repo=f.repo('test');db=repo/'.git/squeal/store.sqlite';old=T/'old/target/debug/squeal';f.e['PATH']=str(f.h/'bin')+':'+f.e['PATH'];print('BIN',old.is_file(),stable.is_file(),native.is_file());
def report(phase):
 if not db.exists():print('MISSING',phase);return
 with sqlite3.connect('file:'+str(db)+'?mode=ro',uri=True) as c:
  rows=c.execute("SELECT key,value from meta where key glob 'dev.consumer-replace*'").fetchall();print('STORE',phase,[(k.split(':')[0],len(json.loads(v)),str(json.loads(v)[-1])[-20:]) for k,v in rows],c.execute('select session_id from consumers').fetchall(),c.execute('pragma quick_check').fetchall())
for i,(side,cmd) in enumerate([('head',[native]),('260',[old]),('head',[native]),('stable',['node','--disable-warning=ExperimentalWarning',stable]),('head',[native])]):
 def call(*args,inp=b''):
  x=f.run(*cmd,*args,cwd=repo,inp=inp,check=False);print('EXEC',i,side,*args,x.returncode,x.stdout[:165],x.stderr[:250]);return x
 def hook(what):
  payload=dict(cwd=str(repo),session_id='returning',hook_event_name='SessionEnd' if what=='session-end' else 'SessionStart',source='resume')
  if side=='stable':
   x=f.run('node','--disable-warning=ExperimentalWarning',T/'stable/plugins/claude-code/dist'/(what+'.mjs'),cwd=repo,inp=json.dumps(payload).encode(),check=False);print('REALHOOK',what,x.returncode,x.stdout[:250],x.stderr[:250]);return
  call('hook','claude-code',what,inp=json.dumps(payload).encode())
 try:
  call('start');time.sleep(1.3);report('open');hook('session-start');report('start');red=i in (1,3);(repo/'a.test.mjs').write_text("import test from 'node:test';test('transition',()=>{"+("throw Error('REDPLANT');" if red else 'return 0;')+f'}}); //{i}\n');time.sleep(.8);x=call('status','--wait','9000','--json','a.test.mjs');print('RESULT',i,side,red,x.returncode,json.loads(x.stdout)['selection']['result'] if x.stdout.lstrip().startswith(b'{') else '-');hook('session-end');report('end')
 except Exception:traceback.print_exc()
 finally:call('stop');time.sleep(1.1);report('stopped')
