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

import base64,stat
ver='0.1.812';both=['pi','opencode'];errors=[]
def trial(fn,*args):
 print('CASE',fn.__name__,*args,flush=True)
 try:fn(*args)
 except Exception:traceback.print_exc();errors.append((fn.__name__,args))
def init(real=False):
 f=Case();data=f.h/'data/squeal';f.e.pop('SQUEAL_RUNNER_HOST');f.e['PATH']=str(f.h/'bin')+':'+f.e['PATH']
 if real:shutil.copytree(src/'plugins/antigravity',f.h/'.gemini/config/plugins/squeal')
 for name in both:(data/name).mkdir(parents=True,exist_ok=True)
 f.launcher=f.launch.read_bytes();return f
def run(f,tag,*cmd):
 x=f.run(*cmd,check=False);print('STEP',tag,x.returncode,x.stdout.decode()[-150:].strip().replace('\n',' '),x.stderr.decode()[-410:].strip().replace('\n',' '));return x
def source(f,v):f.e['SQUEAL_RELEASE_SOURCE']=str(T/('assets' if v==ver else 'old-assets'))
def rs(f,v=ver):source(f,v);return run(f,'update-'+v,native,'update','--version',v,'--yes')
def sh(f,v=ver):source(f,v);return run(f,'adopt-'+v,'sh',src/'install.sh','--native','--version',v,'--pi','--opencode','--yes')
def folder(f,name,v=ver):return f.h/'data/squeal'/name/v
def snap(f):
 def item(p):
  mode=p.lstat().st_mode
  return (mode,os.readlink(p) if p.is_symlink() else hashlib.sha256(p.read_bytes()).hexdigest() if p.is_file() else '-')
 return {str(p.relative_to(f.h)):item(p) for p in f.h.rglob('*')}
def diff(a,b):return sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
def backup(f,entry):
 hist=f.h/'native/previous.json';return next((r['original'] for r in json.loads(hist.read_text())['originals'] if r['path']==str(entry)),None)
def tree(f):return {n+'/'+str(p.relative_to(folder(f,n))):value(p) for n in both for p in folder(f,n).rglob('*') if p.is_file()}
def value(p):return (p.read_bytes(),p.stat().st_mode&0o7777) if p.is_file() else None
def install(f):return run(f,'install','sh',src/'install.sh','--native','--version',ver,*['--'+n for n in both],'--yes')
def leave(f,route):
 if route=='uninstall':x=run(f,route,'sh',src/'install.sh','--uninstall')
 elif route=='shell':x=run(f,route,'sh',src/'install.sh','--rollback','--yes')
 else:
  m,s=pty.openpty();x=sp.Popen(['squeal','update','--rollback'],env=f.e,cwd=f.h,stdin=s,stdout=sp.PIPE,stderr=sp.STDOUT);os.close(s);os.write(m,b'y\n');out=x.communicate(timeout=18)[0];os.close(m);print('LITERAL',x.returncode,out[-130:])
 print('STABLE',route,x.returncode,not f.link.is_symlink(),f.launch.read_bytes()==f.launcher,f.run(f.launch,'--version',check=False).stdout[:22]);return x.returncode
def check(kind,which='both',route='uninstall'):
 global both
 both=['pi','opencode'] if which=='both' else [which];f=init(True); owned=f.h/'state/squeal/installed'; hist=f.h/'native/previous.json';pending=f.h/'native/pending.json';mine={};extra={}
 if kind not in ['no-own','same']:
  assert install(f).returncode==0
 elif kind=='same':
  g=init(True);assert install(g).returncode==0
 a=tree(f)
 for n in both:
  p=folder(f,n)/('package.json' if kind=='same' else 'entry.mjs');p.parent.mkdir(parents=True,exist_ok=True)
  if kind=='same':shutil.copy2(folder(g,n)/p.name,p)
  elif kind in ['mine','no-own']:p.write_text('// mine-'+n+'\n');p.chmod(0o640)
  elif kind=='mode':p.chmod(0o600)
  elif kind=='kill':
   z=p.parent/'personal.txt';z.write_text('leave me alone');z.chmod(0o640);extra[z]=value(z)
  if kind in ['same','mine','no-own','mode']:mine[p]=value(p)
 if kind=='mode':print('PLANTED',diff(a,tree(f)))
 assert rs(f).returncode==0
 def saved(p):
  o=backup(f,p);return (base64.b64decode(o['file']),o['mode']) if o and 'file' in o else None
 print('UPDATED',kind,which,diff(a,tree(f)),[(value(p)==v,saved(p)==v) for p,v in mine.items()]);assert all(saved(p)==v for p,v in mine.items())
 if kind in ['hash','record-mode']:
  rows=[];hit=0
  for l in owned.read_text().splitlines():
   if l.startswith('native '):
    obj=json.loads(l[7:]);
    if obj['path']==str(folder(f,'pi')):
     hit+=1
     if kind=='hash':obj['hashes']['entry.mjs']='f'*64
     else:obj['modes']['entry.mjs']=0o640
     l='native '+json.dumps(obj,separators=(',',':'))
   rows.append(l)
  assert hit==1;owned.write_text('\n'.join(rows)+'\n')
 if kind=='kill':
  h=f.h/'crash.cjs';h.write_text('''const fs=require('node:fs');const orig=fs.renameSync;fs.renameSync=function(a,b,...rest){const r=orig(a,b,...rest);if(b===process.env.SQUEAL_NATIVE_HOME+'/previous.json'&&fs.existsSync(process.env.SQUEAL_NATIVE_HOME+'/pending.json'))process.kill(process.pid,'SIGKILL');return r};''');f.e['NODE_OPTIONS']='--require='+str(h)
 before=snap(f);x=install(f);named=[n for n in both if bytes(folder(f,n)) in x.stderr];print('THIRD',kind,which,x.returncode,named,diff(before,snap(f))[:9],diff(a,tree(f)),pending.exists());
 if kind=='kill':
  del f.e['NODE_OPTIONS'];assert pending.exists() and x.returncode; x=install(f);print('RECOVER',route,x.returncode,pending.exists(),all(value(p)==v for p,v in extra.items()));assert x.returncode==0
 if x.returncode:
  if wh=='base':return
  assert snap(f)==before;assert all(saved(p)==v for p,v in mine.items());assert leave(f,'literal')==0;print('RESTORE',kind,[value(p)==v for p,v in mine.items()]);assert all(value(p)==v for p,v in mine.items())
  if b'squeal update --rollback' not in x.stderr:return
  for n in named:folder(f,n).rename(f.h/('moved-'+n))
  x=install(f);print('RETRY',kind,x.returncode,named);assert x.returncode==0
  mine={f.h/('moved-'+p.parent.parent.name)/p.name:v for p,v in mine.items()}
 elif mine:print('OWNERSHIP',kind,[(value(p)==v,saved(p)==v) for p,v in mine.items()])
 assert leave(f,route)==0;print('END',kind,which,route,len(tree(f)),[value(p)==v for p,v in {**mine,**extra}.items()]);assert all(value(p)==v for p,v in {**mine,**extra}.items())
if __name__=='__main__':
 if wh=='base':trial(check,'clean');trial(check,'no-own')
 else:
  for n in ['pi','opencode','both']:trial(check,'clean',n)
  for k in ['no-own','mine','hash','record-mode','mode','same']:trial(check,k)
  for route in ['uninstall','literal','shell']:trial(check,'kill','both',route)
 print('ERRORS',errors);sys.exit(bool(errors))
