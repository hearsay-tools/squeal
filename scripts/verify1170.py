import os, json, subprocess as sp, tempfile, base64, shutil, hashlib
from pathlib import Path as P
T=P(os.environ['TMPDIR']); B='0.2.0-beta.260'; S='0.1.812'; N='0.2.0'
def write(p,b):
 p.parent.mkdir(parents=True,exist_ok=True); p.write_bytes(b)
def get(p):return p.read_bytes() if p.is_file() else None
def init(name):
 global home,env,data,native,exe,settings,users,cmd,up,back,install,uninstall,beta
 home=P(tempfile.mkdtemp(dir=T,prefix=name)); data=home/'.local/share/squeal'; native=data/'native'; exe=home/'.local/bin/squeal'; settings=home/'.pi/agent/settings.json'; users={}
 (home/'tmp').mkdir(); (home/'tools').mkdir(); (home/'run').mkdir(mode=0o700)
 env=dict(PATH=f"{home}/tools:{P(shutil.which('node')).parent}:/usr/bin:/bin",HOME=str(home),TMPDIR=str(home/'tmp'),XDG_RUNTIME_DIR=str(home/'run'),SQUEAL_SOURCE=T.as_uri(),GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RELEASE_SOURCE=str(T/'stage'))
 up=[exe,'update','--yes']; back=[exe,'update','--rollback','--yes']; install=['sh',T/'stage/install.sh']; uninstall=install+['--uninstall']; beta=['sh',T/'old/install.sh','--native','--version',B,'--yes','--release-source',T/'old']
def run(cmd,rc=0):
 r=sp.run(cmd,env=env,cwd=home,capture_output=True,timeout=60); output=(r.stdout+r.stderr).decode(); print('RUN',*[str(x).replace(str(home),'H') for x in cmd],r.returncode,output[-1200:]); assert r.returncode==rc,(r.returncode,rc,output[-1500:]); return output
def check(step,version=None):
 rec=native/'previous.json'; entries=json.loads(rec.read_bytes())['originals'] if rec.exists() else []; print('STEP',step,'target',get(native/'rollback-target'),'pin',get(native/'rollback-pin'),'current',os.readlink(native/'current') if (native/'current').is_symlink() else None)
 for p,b in users.items():
  old=next((x['original'] for x in entries if x['path']==str(p)),None); saved=base64.b64decode(old['file']) if old and 'file' in old else None
  live=get(p); place='LIVE' if live==b else 'previous.json' if saved==b else 'LOST'
  if p==settings and live and place=='LOST':
   doc=json.loads(live); orig=json.loads(b); doc['packages']=orig['packages'] if 'packages' in orig else []
   if 'packages' not in orig:doc.pop('packages')
   if json.dumps(doc,ensure_ascii=False,separators=(',',':')).encode()+b'\n'==b: place='user bytes live minus registration'
  print('CMP',p.relative_to(home),place,len(b),hashlib.sha256(b).hexdigest()[:12]); assert place!='LOST',(p,b[:200],live and live[:200],saved and saved[:200])
 if settings.exists(): print('settings',settings.read_text()[:350])
 if version: assert run([exe,'--version']).strip()==version
 assert not (native/'pending.json').exists()
def edit(p,b):
 write(p,b);users[p]=b;check('hand edit '+str(p.relative_to(home)))
def old():
 init('stable'); oc=home/'.config/opencode/opencode.json'; (home/'tools/opencode').symlink_to('/usr/bin/false'); write(oc,(json.dumps({'plugin':['file:'+str(data/'opencode/current')],'theme':'mine'})+'\n').encode());users[oc]=get(oc)
 run(['sh',T/'stable.sh']);check('stable OpenCode',S)
def circle():
 old()
 edit(settings,b'{"theme":"mine","extra":[1,2]}\n'); run(install+['--pi']);check('upgrade and add Pi',N)
 run(back);check('first rollback',S);assert get(settings)==users[settings]
 run(up);check('second update',N);run(back);check('second rollback',S)
 run(install+['--pi']);check('reinstall and retain',N)
 run(uninstall);check('uninstall from old stable');print('launcher',exe.exists())
def joined():
 init('joined');edit(settings,b'{"theme":"mine","extra":[1,2]}\n')
 run(beta+['--opencode']);check('beta OpenCode',B)
 run(install+['--pi']);check('add Pi and switch',N)
 pi=data/'pi'/N/'entry.mjs';oc=data/'opencode'/N/'package.json'
 edit(pi,b'// handwritten after shell install\n');edit(oc,b'{"private":true}\n')
 run(up);check('update',N);run(back);check('beta rollback',B)
 assert get(pi)==users[pi] and get(oc)==users[oc]
 run(uninstall);check('uninstall after rollback');assert get(pi)==users[pi] and get(oc)==users[oc]
 print('launcher',exe.exists())
def uninst():
 init('uninst');edit(settings,b'{"editor":"mine"}\n');run(beta+['--pi']);check('beta',B)
 pi=data/'pi'/N/'entry.mjs';edit(pi,b'// my earlier entry\n'); run(up);check('beta updater',N)
 run(uninstall);check('uninstall direct');assert get(pi)==users[pi];print('launcher',exe.exists())
import time,signal,traceback
def killed(phase,has_old=False):
 if has_old:old()
 else:init('cut')
 run(beta+['--pi','--opencode']);check('beta',B)
 pi=data/'pi'/N/'entry.mjs';edit(pi,b'// mine in pi\n');run(up);check('forward',N)
 pend=native/'pending.json'; current=native/'current'; log=home/'trace'
 calls='rename,renameat,renameat2'
 proc=sp.Popen(['strace','-o',log,'-e','trace='+calls,'-e','inject='+calls+':delay_exit=80ms',*back],env=env,cwd=home,stdout=sp.PIPE,stderr=sp.STDOUT)
 limit=time.monotonic()+25; hit=False
 while time.monotonic()<limit and proc.poll() is None:
  if pend.exists():
   if {'journal':True,'user':get(pi)==users[pi],'history':json.loads(get(native/'previous.json'))['version']==B,'link':os.readlink(current)=='versions/'+B}[phase]:
    owner=json.loads(pend.read_bytes())['pid'];assert int(P('/proc/'+str(owner)+'/status').read_text().split('PPid:')[1].split()[0])==proc.pid
    os.kill(owner,signal.SIGKILL);hit=True;break
  time.sleep(.002)
 out=proc.communicate(timeout=10)[0];print('SIGKILL',phase,'old',has_old,'hit',hit,'status',proc.returncode,out[-400:],log.read_text()[-460:]); assert hit and pend.exists() and 'killed by SIGKILL' in log.read_text()
 print('LEFT',os.readlink(current),get(native/'rollback-pin'),get(native/'rollback-target'),'history',json.loads(get(native/'previous.json'))['version'],'user',get(pi)==users[pi]);
 r=sp.run(back,env=env,cwd=home,capture_output=True,timeout=45);print('REPEAT',phase,'old',has_old,'rc',r.returncode,r.stdout[-500:],r.stderr[-450:]); check('after repeat'); version=run([exe,'--version']).strip()
 for h in ('pi','opencode'):
  link=data/h/'current';print('SHIM',h,link.resolve(),(link/'entry.mjs').exists())
 assert version==B and get(pi)==users[pi] and not pend.exists() and get(native/'rollback-pin')==B.encode() and json.loads(get(native/'previous.json'))['version']==B and all((data/h/'current').resolve()==data/h/B for h in ('pi','opencode'))
 assert r.returncode==0
bad=[]
for f,args in [(circle,()),(joined,()),(uninst,())]+[(killed,(p,False)) for p in ['journal','user','history','link']]+[(killed,('link',True))]:
 print('CASE',f.__name__,args)
 try:f(*args);print('GOOD',f.__name__,args)
 except Exception:
  traceback.print_exc();bad.append((f.__name__,args))
print('UNMET',bad);assert not bad
