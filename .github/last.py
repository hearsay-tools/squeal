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
def works(f):
 x=run(f,'native-version',f.launch,'--version');print('NATIVE',f.link.is_symlink(),ver.encode() in x.stdout)
 for name in both:
  d=folder(f,name);a=run(f,'shim-'+name,d/'bin/squeal','--version');b=run(f,'load-'+name,'node','--input-type=module','-e',f"import plug from '{d}/entry.mjs';console.log(typeof plug,typeof plug.server);");print('SHIM',name,a.returncode,b.returncode)
 repo=f.repo('project');start=f.run(f.launch,'start',cwd=repo,check=False);print('START',start.returncode,start.stderr[:200]);x=f.run(f.launch,'status','--wait','12000','--json','a.test.mjs',cwd=repo,check=False);print('PROJECT',x.returncode,json.loads(x.stdout).get('selection',{}).get('result'),x.stderr[:120],x.stdout[:160]);f.run(f.launch,'stop',cwd=repo,check=False)
def check(name,route):
 f=init();v='0.1.811' if route=='two-versions' else ver;entry=folder(f,name,v)/'entry.mjs';entry.parent.mkdir();orig=b'// before native switch\n';entry.write_bytes(orig);entry.chmod(0o644)
 assert rs(f,v).returncode==0
 print('ORIGINAL BEFORE',backup(f,entry))
 if route in ['repeat','two-versions']:
  assert rs(f).returncode==0;print('ORIGINAL TWICE',backup(f,entry))
 a=snap(f);x=sh(f,v);b=snap(f);print('ADOPT',name,route,'code',x.returncode,'advice',b'squeal update --rollback' in x.stderr,'names',bytes(entry) in x.stderr,'diff',diff(a,b),'original',backup(f,entry))
 if route=='exact':z=run(f,'restore-sh','sh',src/'install.sh','--rollback','--yes')
 else:z=run(f,'restore-rs','squeal','update','--rollback','--yes')
 restored=entry.exists() and entry.read_bytes()==orig and entry.stat().st_mode & 0o777==0o644
 print('RESTORED',name,route,z.returncode,restored,'launcher',f.launch.exists() and f.launch.read_bytes()==f.launcher,'remaining',sorted(str(p.relative_to(entry.parent)) for p in entry.parent.rglob('*'))[:20]);
 if route=='advice' and restored:
  saved=f.h/'kept.mjs';entry.rename(saved);y=sh(f);print('RETRY',name,y.returncode,'user-safe',saved.read_bytes()==orig,'folder',entry.parent.exists());
  if y.returncode==0:works(f);print('AFTER WORK',name,saved.read_bytes()==orig)
  else:
   print('LEFTOVER',[(n,[str(p.relative_to(folder(f,n))) for p in folder(f,n).rglob('*')]) for n in both]);
   for n in both:
    d=folder(f,n)
    if d.exists():d.rename(f.h/('moved-'+n))
   y=sh(f);print('RETRY FOLDER',name,y.returncode,'user-safe',saved.read_bytes()==orig)
   if y.returncode==0:works(f)
def ordinary(how):
 f=init(True);run(f,'stable-before',f.launch,'--version');assert rs(f).returncode==0;a=snap(f);x=sh(f);b=snap(f);print('CLEAN',how,x.returncode,'shim-delta',[k for k in diff(a,b) if '/'+ver+'/' in k and k.startswith('data/')]);
 if x.returncode:return
 if how=='uninstall':works(f);z=run(f,how,'sh',src/'install.sh','--uninstall')
 else:z=run(f,how,'squeal','update','--rollback','--yes')
 print('STABLE',how,z.returncode,'folders',[folder(f,n).exists() for n in both],'launcher',f.launch.exists() and f.launch.read_bytes()==f.launcher,'current',f.link.is_symlink());run(f,'stable-after',f.launch,'--version')
def mixed(order,change,finish):
 f=init(True);one,two=(rs,sh) if order=='rs-sh' else (sh,rs);assert one(f).returncode==0
 paths=[]
 for name in both:
  p=folder(f,name)/('entry.mjs' if change=='edit' else 'my-added.mjs');p.write_bytes(b'// personal\n');p.chmod(0o640);paths.append(p)
 def kept():return [(p.exists(),p.exists() and p.read_bytes()==b'// personal\n',p.exists() and oct(p.stat().st_mode&0o777)) for p in paths]
 a=snap(f);x=two(f);b=snap(f);print('INTEROP',order,change,x.returncode,kept(),diff(a,b)[:17]);
 if x.returncode:return
 if finish=='uninstall':z=run(f,finish,'sh',src/'install.sh','--uninstall')
 elif finish=='shell':z=run(f,finish,'sh',src/'install.sh','--rollback','--yes')
 else:z=run(f,finish,'squeal','update','--rollback','--yes')
 print('KEPT',order,change,finish,z.returncode,kept(),f.launch.exists() and f.launch.read_bytes()==f.launcher);run(f,'back',f.launch,'--version')
def double():
 f=init(True);entries=[folder(f,name)/'entry.mjs' for name in both]
 for p in entries:p.parent.mkdir();p.write_bytes(b'// personal\n')
 assert rs(f).returncode==0;x=sh(f);print('ADVICE',x.stderr[-500:]);
 if b'squeal update --rollback' not in x.stderr:return
 assert run(f,'restore','squeal','update','--rollback','--yes').returncode==0
 for p in entries:
  if bytes(p) in x.stderr:p.rename(f.h/'saved.mjs');break
 x=sh(f);print('TWO ORIGINALS RETRY',x.returncode,x.stderr[-500:],[(p.exists(),p.exists() and p.read_bytes()[:20]) for p in entries]);
def tree(f):
 return {name+'/'+str(p.relative_to(folder(f,name))):(oct(p.stat().st_mode&0o777),hashlib.sha256(p.read_bytes().replace(bytes(f.h),b'PLACE')).hexdigest()) for name in both for p in folder(f,name).rglob('*') if p.is_file()}
def reverse():
 f=init(True);g=init(True);assert sh(f).returncode==0;assert rs(g).returncode==0
 a=tree(f);b=tree(g);print('WRITERS',len(a),len(b),diff(a,b));p=folder(g,'pi')/'entry.mjs';p.write_bytes(p.read_bytes()+b'\n// planted\n');changed=diff(b,tree(g));print('PLANTED',changed);assert changed==['pi/entry.mjs'];assert sh(g).returncode==1
 assert rs(f).returncode==0;print('SECOND WRITER',diff(a,tree(f)));works(f);x=sh(f);print('THIRD WRITER',x.returncode,diff(a,tree(f)),x.stderr[-400:]);run(f,'uninstall','sh',src/'install.sh','--uninstall');print('REMAINING',list(tree(f)));run(f,'stable-back',f.launch,'--version')
def late(how):
 f=init(True);assert rs(f).returncode==0
 if sh(f).returncode:return
 paths=[]
 for name in both:
  for leaf in ['entry.mjs','added.txt']:
   p=folder(f,name)/leaf;p.write_bytes(b'//mine\n');p.chmod(0o640);paths.append(p)
 a=snap(f);x=sh(f);print('EDITED ADOPTION',how,x.returncode,diff(a,snap(f)))
 if how=='uninstall':z=run(f,how,'sh',src/'install.sh','--uninstall')
 elif how=='shell':z=run(f,how,'sh',src/'install.sh','--rollback','--yes')
 else:z=run(f,how,'squeal','update','--rollback','--yes')
 print('AFTER',how,z.returncode,[(p.exists(),p.exists() and p.read_bytes()==b'//mine\n',p.exists() and oct(p.stat().st_mode&0o777)) for p in paths],f.launch.read_bytes()==f.launcher);run(f,'stable',f.launch,'--version')
def tty(name):
 f=init(True);p=folder(f,name)/'entry.mjs';p.parent.mkdir();p.write_bytes(b'//mine\n');assert rs(f).returncode==0;x=sh(f)
 if b'squeal update --rollback' not in x.stderr:return
 master,slave=pty.openpty();x=sp.Popen(['squeal','update','--rollback'],env=f.e,cwd=f.h,stdin=slave,stdout=sp.PIPE,stderr=sp.STDOUT);os.close(slave);os.write(master,b'y\n');out=x.communicate(timeout=18)[0];os.close(master);print('LITERAL',name,x.returncode,out[-420:]);assert p.read_bytes()==b'//mine\n';p.rename(f.h/'saved');x=sh(f);print('RETRY',name,x.returncode,(f.h/'saved').read_bytes());run(f,'uninstall','sh',src/'install.sh','--uninstall');run(f,'stable',f.launch,'--version')

def third(mode):
 f=init(True);assert sh(f).returncode==0;before=tree(f);assert rs(f).returncode==0;a=snap(f);x=sh(f);print('THIRD',mode,x.returncode,diff(a,snap(f)),x.stderr[-500:]);
 if b'squeal update --rollback' not in x.stderr:return
 master,slave=pty.openpty();x=sp.Popen(['squeal','update','--rollback'],env=f.e,cwd=f.h,stdin=slave,stdout=sp.PIPE,stderr=sp.STDOUT);os.close(slave);os.write(master,b'y\n');out=x.communicate(timeout=18)[0];os.close(master);print('ROLLBACK',mode,x.returncode,out[-360:],diff(before,tree(f)));run(f,'stable',f.launch,'--version');
 if mode=='one':(folder(f,'pi')/'shims/client/index.mjs').rename(f.h/'saved')
 elif mode=='folders':
  for n in both:folder(f,n).rename(f.h/('saved-'+n))
 x=sh(f);print('AFTER ROLLBACK',mode,x.returncode,diff(before,tree(f)),x.stderr[-500:]);
 if not x.returncode:run(f,'uninstall','sh',src/'install.sh','--uninstall');run(f,'back',f.launch,'--version')
for m in ('one','none','folders'):trial(third,m)
for m in ('shell','rollback'):trial(mixed,'sh-rs','edit',m)
print('ERRORS',errors);sys.exit(bool(errors))
