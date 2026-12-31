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
def first():
 init('stable'); oc=home/'.config/opencode/opencode.json'; (home/'tools/opencode').symlink_to('/usr/bin/false'); write(oc,(json.dumps({'plugin':['file:'+str(data/'opencode/current')],'theme':'mine'})+'\n').encode());users[oc]=get(oc)
 run(['sh',T/'stable.sh']);check('stable OpenCode',S)
 edit(settings,b'{"theme":"mine","extra":[1,2]}\n');run(install+['--pi']);check('upgrade and add Pi',N)
 run(back);check('back to old stable',S);assert get(settings)==users[settings]
 run(up);check('second update',N)
 p=data/'opencode'/N/'entry.mjs';edit(p,b'// handwritten after update\n');run(uninstall,1);check('uninstall refuses tracked edit',N)
def second():
 init('beta');run(beta+['--pi']);check('beta Pi',B);run(beta+['--opencode']);check('add OpenCode',B)
 edit(settings,(json.dumps({'theme':'rust','packages':[str(data/'pi'/B)],'user':[1,2]},separators=(',',':'))+'\n').encode());
 pi=data/'pi'/N/'entry.mjs'; oc=data/'opencode'/N/'package.json'
 edit(pi,b'// exact user entry\r\n');edit(oc,b'{"user":"original"}\n')
 for n in [1,2]:
  run(up);check('forward '+str(n),N);assert get(pi)!=users[pi] and get(oc)!=users[oc]
  out=run(install+['--pi'],1);check('shell refuses '+str(n),N);assert 'update --rollback' in out
  try:run(back)
  except AssertionError:
   check('rollback failed',N);raise
  check('rollback '+str(n),B);assert get(pi)==users[pi] and get(oc)==users[oc]
 run(uninstall);check('uninstall')
if __name__=='__main__':
 first()
 second()
