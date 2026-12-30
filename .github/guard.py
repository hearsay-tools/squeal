import os,sys,shutil,json,subprocess as sp,time,tempfile,pty,select,threading,traceback,hashlib,signal
from pathlib import Path as P
T=P(os.environ['TMPDIR']); src=P.cwd(); wh=os.environ['WH']; native=src/'rust/target/debug/squeal'; stable=src/'plugins/pi/dist/cli/squeal.mjs'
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
f=Case();f.e.pop('SQUEAL_RUNNER_HOST');f.run(*f.rs,'--yes');r=f.repo('guard');file=r/'a.test.mjs';orig=file.read_text();index=r/'.git/index';indexbytes=index.read_bytes();git=f.h/'bin/git';log=f.h/'gitlog';once=f.h/'once'
git.write_text('''#!/bin/sh
case " $* " in
 *' ls-files '*|*' status '*)
 if test -f %s; then mv %s %s; echo 'one review error' >&2; exit 1; fi;;
esac
exec %s "$@"
'''%(once,once,log,shutil.which('git')));git.chmod(0o755);f.e['PATH']=str(f.h/'bin')+':'+f.e['PATH']
def status(label,wait=0,name='a.test.mjs'):
 x=f.run(f.launch,'status','--json',*(['--wait',str(wait)] if wait else []),name,cwd=r,check=False);v=json.loads(x.stdout);print('STATUS',label,x.returncode,v.get('failedRunners'),v.get('selection'),x.stderr[:120]);
 y=f.run(f.launch,'status',cwd=r,check=False);print('TEXT',y.stdout.decode()[:600]);return x.returncode
def hook(sid,kind='session-start',source='startup'):
 data=dict(cwd=str(r),session_id=sid,source=source,hook_event_name=''.join(a.title() for a in kind.split('-')),tool_name='Read',tool_input={},tool_calls=[dict(tool_name='Read',tool_input={})]);x=f.run(f.launch,'hook','claude-code',kind,cwd=r,inp=json.dumps(data).encode(),check=False);print('HOOK',sid,kind,x.returncode,x.stdout.decode()[:1100],x.stderr[:90]);return x.stdout
try:
 print('START',f.run(f.launch,'start',cwd=r).stdout[:180]);assert status('pass',9000)==0;hook('early');once.touch();index.touch();file.write_text(orig+'\n');time.sleep(2);print('ONE FAILURE',log.exists());status('once',5000);hook('transient');index.write_bytes(b'no index');file.write_text("throw Error('guard');\n");time.sleep(3);status('broken');status('broken-wait',2500)
 with sqlite3.connect('file:'+str(r/'.git/squeal/store.sqlite')+'?mode=ro',uri=True) as db:
  print('RECORDS',db.execute("select key,substr(value,1,450) from meta where key like '%runner%'").fetchall())
 for sid in ['early','one','two']:
  if sid!='early':hook(sid)
  hook(sid,'post-tool-use');hook(sid,'post-tool-use');hook(sid,'session-start','reload')
 index.write_bytes(indexbytes);file.write_text("throw Error('guard2');\n");time.sleep(2);status('restored',8000);hook('recovered');hook('early','post-tool-use');file.write_text(orig);time.sleep(1);status('fixed',8000)
finally:f.run(f.launch,'stop',cwd=r,check=False)
