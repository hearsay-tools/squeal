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
import traceback
def version(d): return '0.2.0-beta.'+dict(early='259',old='260',later='261')[d]
def start(d,hand=False):
 init('recheck'); (home/'tools/pi').symlink_to('/usr/bin/false');(home/'tools/opencode').symlink_to('/usr/bin/false')
 if not hand: edit(settings,b'{"theme":"mine","extra":[1,2]}\n')
 cli=['sh',T/d/'install.sh','--native','--version',version(d),'--yes','--release-source',T/d]
 run(cli+['--pi']);check('beta Pi',version(d));run(cli+['--opencode']);check('add OpenCode',version(d))
 if hand:edit(settings,(json.dumps({'theme':'rust','user':[1,2],'packages':[str(data/'pi'/'current')]},separators=(',',':'))+'\n').encode())
 pi=data/'pi'/N/'entry.mjs';oc=data/'opencode'/N/'package.json'
 edit(pi,b'// exact user entry\r\n');edit(oc,b'{"user":"original"}\n')
 return pi,oc
def forward(step):
 run(up);check('forward '+step,N)
 out=run(install+['--pi'],1);check('shell refuses '+step,N);assert 'update --rollback' in out

def circles():
 pi,oc=start('old',True)
 for i in range(1,4):
  forward(str(i)); assert get(settings)==users[settings] and get(pi)!=users[pi] and get(oc)!=users[oc]
  run(back); check('rollback '+str(i),B); assert all(get(p)==b for p,b in users.items())
 for p in (pi,oc):
  to=home/('saved-'+p.parent.parent.name); p.parent.rename(to); users[to/p.name]=users.pop(p)
 check('named directories moved',B);run(install+['--pi']);check('retry shell after move',N)
def newer(d):
 run(up+['--version',version(d),'--source',T/d]); check('different beta',version(d))
def advice(a,b,kept,hand):
 pi,oc=start(a,hand)
 if kept:
  forward('first'); run(back); check('rollback first',version(a));assert get(pi)==users[pi] and get(oc)==users[oc]
 newer(b);forward('second')
 out=run(back,1);check('ambiguity',N);assert 'cannot identify the previous beta' in out and '--uninstall' in out and '--prerelease --version' in out
 run(uninstall); print('UNINSTALLED',exe.exists(),get(settings),get(pi),get(oc)); check('uninstalled')
 assert not exe.exists() and get(pi)==users[pi] and get(oc)==users[oc]
 env['SQUEAL_RELEASE_SOURCE']=str(T/b)
 run(install+['--prerelease','--version',version(b),'--yes']);check('reinstalled selected beta',version(b));assert get(pi)==users[pi] and get(oc)==users[oc]
 print('SELECTED',version(b),get(settings),get(native/'rollback-target'))
def changed():
 pi,oc=start('old'); forward('first');run(back);check('rollback',B);forward('second')
 path=native/'versions'/B/'bin/squeal'; oldbytes=get(path);write(path,b'modified\n');run(back,1);check('changed beta refused',N);write(path,oldbytes);run(back);check('restored beta works',B)
def old():
 init('stable'); oc=home/'.config/opencode/opencode.json'; (home/'tools/opencode').symlink_to('/usr/bin/false'); write(oc,(json.dumps({'plugin':['file:'+str(data/'opencode/current')],'theme':'mine'})+'\n').encode());users[oc]=get(oc)
 run(['sh',T/'stable.sh']);check('stable OpenCode',S)
def shbeta(d):
 run(['sh',T/d/'install.sh','--native','--version',version(d),'--yes','--release-source',T/d,'--opencode']);check('shell '+d,version(d))
def state(s):print('BUNDLES at',s,sorted(x.name for x in (native/'versions').iterdir()))
def earlier(method):
 if method=='stable':
  old(); shbeta('old'); run(back);check('back TS',S);state('TS')
 elif method=='reinstall':
  init('replace');shbeta('old')
 elif method=='uninstall':
  init('uninst');shbeta('early');newer('old');run(uninstall);check('uninstall');state('uninstalled')
 shbeta('early');state('early')
 run(install+['--opencode']);check('shell 0.2.0',N);run(back);check('back .259',version('early'));state('back to .259')
 newer('old');state('back on .260');run(up);check('forward via 260',N);state('at stable');r=sp.run(back,env=env,cwd=home,capture_output=True,timeout=60); print('BACK FROM 260',method,r.returncode,r.stdout,r.stderr); check('activated'); now=run([exe,'--version']).strip();print('ACTUAL PREVIOUS',method,now,'expected',B,'or refusal');assert (r.returncode==1 and now==N) or (r.returncode==0 and now==B)
def multi():
 init('multi');edit(settings,b'{"theme":"mine","extra":[1,2]}\n');shbeta('early');shbeta('old');state('multi');run(up);check('via latest beta',N);out=run(back,1);print('MULTIPLE',out);check('refused',N);run(uninstall);check('uninstalled');env['SQUEAL_RELEASE_SOURCE']=str(T/'old');run(install+['--prerelease','--version',B,'--yes']);check('reinstalled selected beta',B)
bad=[]
for f,args in [(earlier,('stable',)),(earlier,('uninstall',)),(earlier,('reinstall',)),(multi,()),(circles,()),(advice,('old','later',True,True))]:
 print('CASE',f.__name__,args)
 try:f(*args);print('GOOD',f.__name__,args)
 except Exception:
  traceback.print_exc(); bad.append((f.__name__,args))
print('UNMET',bad);assert not bad
