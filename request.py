import os,sys,subprocess as sp, json, sqlite3, time, signal, traceback, select, tempfile, shutil
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); DIST=W/'plugins/claude-code/dist'
FILES=['read.test.mjs','stat.test.mjs','plain.test.mjs']
SSH='''#!/bin/sh
set -eu
home=${0%/*}
[ ! -f "$home/gone" ] || exit 255
prev=''
cmd=''
for a; do prev=$cmd; cmd=$a; done
case "$prev" in alpha|beta|gamma) ;; *) exit 255;; esac
export HOME="$home/$prev"
mkdir -p "$HOME"
cd "$HOME"
case "$cmd" in *" runner-host "*)
  tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \\([^ ]*\\) .*/\\1/p')
  mkdir -p "$tree"
  if ! test -d "$tree/.git"; then
    git -C "$tree" init -q -b "$(cat "$home/branch")"
    if test "$prev" = beta; then git -C "$tree" config user.x red; fi
  fi
  echo "$tree" > "$home/$prev.tree"
  echo "start $prev $(wc -c < "$tree/.git/config")" >> "$home/sshlog"
  ;;
esac
exec sh -c "$cmd"
'''
def text(p):return p.read_text() if p.exists() else ''
class F:
 def __init__(self,tag,linked=False,localread=False,log=True):
  self.t=P(tempfile.mkdtemp(dir=T)); self.m=self.t/'m'; self.w=self.t/'w'; self.m.mkdir(); self.r=self.m
  self.env=dict(HOME=str(self.t),TMPDIR=str(self.t),XDG_RUNTIME_DIR=str(self.t),PATH=str(self.t)+':'+os.environ['PATH'],GIT_NO_REPLACE_OBJECTS='1',GIT_CONFIG_NOSYSTEM='1',SQUEAL_RUNNER_HOST=str(DIST/'cli/squeal.mjs'),SQUEAL_CI_DIST=str(DIST))
  self.bin=T/tag; self.db=self.m/'.git/squeal/store.sqlite'; self.cfg=self.t/'.config/squeal/pools.json'; self.cfg.parent.mkdir(parents=True)
  s=self.t/'ssh'; s.write_text(SSH); s.chmod(0o700)
  self.git('init','-q','-b','main'); size=(self.m/'.git/config').stat().st_size
  (self.m/'.gitignore').write_text('node_modules/\n'); (self.m/'package.json').write_text('{"type":"module"}')
  (self.m/'vitest.config.mjs').write_text("export default {test:{include:['*.test.mjs'],cache:false}};")
  (self.m/'squeal.config.json').write_text(json.dumps({'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'}}))
  for i,name in enumerate(FILES):
   code='''import fs from 'node:fs'; import {it} from 'vitest'; import path from 'node:path';
it('settings', async()=>{ let ok=true; let got='control'; let c='.git/config';\n'''
   if i<2 and localread: code+="if(fs.statSync('.git').isFile()){const d=fs.readFileSync('.git','utf8').trim().slice(8);c=path.resolve(d,'../../config')}\n"
   if i==0:code+="try{ok=!fs.readFileSync(c,'utf8').includes('red');got='read'+ok}catch{ok=false;got='missing'}\n"
   if i==1:code+="try{got='size'+fs.statSync(c).size;ok=got=='size"+str(size)+"'}catch{ok=false;got='missing'}\n"
   if log:code+=f"fs.appendFileSync('{self.t}/attempt',JSON.stringify(['{name}',process.cwd(),process.ppid,got])+'\\n');\n"
   code+="if(!ok)throw Error('wrong settings '+got);},15000);\n"
   (self.m/name).write_text(code)
  self.git('add','-A'); self.git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','fixture'); self.modules(self.m); self.modules(self.t)
  if linked: self.link()
 def modules(self,r):
  (r/'node_modules').mkdir(exist_ok=True); (r/'node_modules/vitest').symlink_to(W/'node_modules/vitest',target_is_directory=True)
 def link(self):
  self.git('worktree','add','-qb','side',str(self.w)); self.modules(self.w); self.r=self.w
 def git(self,*a,root=None):
  return sp.check_output(['git',*a],cwd=root or self.r,env=self.env,text=True).strip()
 def lane(self,target,mode='match-local',lost='not-run'):
  return dict(target=target,runners=['vitest'],planning='remote',lanes='all',start='eager',environmentMode=mode,whenLost=lost,diskCheck={'enabled':False})
 def pool(self,target='alpha',**kw):self.cfg.write_text(json.dumps(dict(repositories={str(self.m):self.lane(target,**kw)})))
 def cmd(self,*args):
  o=sp.run([self.bin,*args],cwd=self.r,env=self.env,capture_output=True,text=True,timeout=32)
  if args[0]!='status':print('CMD',self.bin.name,self.r.name,*args,'=>',o.returncode,(o.stdout+o.stderr)[:510].strip().replace('\n',' '))
  return o
 def start(self):
  (self.t/'branch').write_text(self.git('branch','--show-current')); self.cmd('start')
 def attempts(self):
  return [json.loads(l) for l in text(self.t/'attempt').splitlines()]
 def state(self,label,wait=False,files=FILES):
  o=self.cmd('status','--json',*(['--wait=12000'] if wait else []),*files)
  try:
   v=json.loads(o.stdout); sel=v['selection']; rows=sel['testFiles']; desc=[(r['path'][0],r['state'],r.get('verdict'),r.get('reason','')[:140]) for r in rows]
  except Exception:
   print('STATUS ERROR',o.returncode,o.stdout[:800],o.stderr[:600]);return -1
  keys=[]
  if self.db.exists():
   with sqlite3.connect(f'file:{self.db}?mode=ro',uri=True) as db:
    keys=db.execute('select substr(worktree_id,1,3),substr(path,1,1),substr(key,1,8),revision,pending from test_file_keys order by worktree_id,path').fetchall()
  attempts=[(n[0],('A' if '/alpha/' in cwd else 'B' if '/beta/' in cwd else 'L'),got) for n,cwd,pid,got in self.attempts()]
  print('STATE',self.bin.name,self.r.name,label,o.returncode,sel.get('reason'),desc,keys,'runs',attempts,'guest',text(self.t/'sshlog').splitlines()[-3:]);
  if not rows or (o.returncode==3 and wait): print('DETAIL',str(v.get('remote'))[:350],o.stderr[:680],str(v.get('notes'))[:430])
  return o.returncode
 def stop(self):
  self.cmd('stop');time.sleep(.35)
  for p in P('/proc').glob('[0-9]*/exe'):
   try:
    if os.readlink(p)!=str(self.bin):continue
    pid=int(p.parent.name); fd=os.pidfd_open(pid); print('end test daemon',pid,self.bin.name);signal.pidfd_send_signal(fd,signal.SIGTERM);select.select([fd],[],[],5);
   except (FileNotFoundError,PermissionError,ProcessLookupError):pass
 def oracle(self,where=None):
  r=where or self.r
  o=sp.run(['node',str(W/'node_modules/vitest/vitest.mjs'),'run'],cwd=r,env=self.env,text=True,capture_output=True,timeout=18)
  print('ORACLE',r.name,o.returncode,[line.strip()[:130] for line in (o.stdout+o.stderr).splitlines() if 'wrong settings' in line or 'Test Files' in line][:6])
 def guest(self,target):
  return self.t/target/text(self.t/(target+'.tree')).strip()
 def enter(self):
  self.start(); return self.state('initial',True)==0

def report(f):
 f.git('init','--bare','-q',str(f.t/'origin.git'));f.git('remote','add','origin',str(f.t/'origin.git'));f.pool(mode='remote-key')
 if not f.enter():return
 def other(*a):
  cfg=f.m/'.git/config'; old=cfg.read_bytes(); f.git(*a,root=f.m);print('OTHER',a,len(old),cfg.stat().st_size,old!=cfg.read_bytes())
 other('push','-qu','origin','main');time.sleep(1.0);f.state('push');f.state('push-demand',True)
 other('branch','-q','--track','spare','origin/main');f.state('add'); f.state('after-add',True)
 other('branch','-qD','spare');time.sleep(.8);f.state('delete');f.state('after-delete',True)
 other('config','user.x','red');time.sleep(.8);f.state('config');f.state('after-config',True)
 for i in [0,1]:
  p=f.r/FILES[i]; gate=f.t/f'gate{i}'; os.mkfifo(gate);fd=os.open(gate,os.O_RDONLY|os.O_NONBLOCK)
  p.write_text(p.read_text().replace('if(!ok)',f"fs.writeFileSync('{gate}','x');await new Promise(r=>setTimeout(r,1500));if(!ok)"))
  ok=select.select([fd],[],[],9)[0];print('HELD',i,bool(ok));
  if ok:other('config','user.x',f'mid{i}')
  f.state('held'+str(i),True);f.state('settled');

def local(f):
 if not f.enter():return
 f.stop();f.link();f.enter();f.git('config','user.x','red',root=f.m);time.sleep(1);f.state('linked-edit');f.state('linked-after',True);f.oracle();f.stop();f.r=f.m;f.start();f.state('main-after',True);f.git('config','user.x','blue');time.sleep(.9);f.state('main-edit');f.state('main-settle',True)

def off(f):
 f.git('config','user.x','red');f.pool()
 if not f.enter():return
 f.cfg.write_text('{}');time.sleep(1);f.state('disabled-live');f.stop();f.cfg.unlink();f.start();f.state('removed-restart',True);f.oracle()

def sibling(f):
 f.git('config','user.x','red');f.pool()
 if not f.enter():return
 f.stop();f.cfg.unlink();f.r=f.m;f.start();f.state('local-sibling',True);f.oracle()

def lost(f):
 f.git('config','user.x','red'); f.pool(lost='local',mode='remote-key')
 if not f.enter():return
 (f.t/'gone').touch();pid=f.attempts()[-1][2];p=P('/proc')/str(pid)/'cmdline';args=p.read_bytes();print('GUEST HOST',b'runner-host' in args,os.readlink(p.parent/"cwd"));assert b'runner-host' in args and str(pid) != "1"
 os.kill(pid,signal.SIGKILL);time.sleep(.35);f.state('lost-no-edit')
 for n in FILES[:2]:
  p=f.r/n;p.write_text(p.read_text()+'//edit\n')
 f.state('lost-edit',True);f.oracle()

def dirty(f):
 f.pool('beta');f.enter();f.oracle(f.guest('beta'))

def switch(f):
 a='https://example.invalid/a'; b='https://example.invalid/b';f.git('remote','add','origin',a)
 f.cfg.write_text(json.dumps(dict(repositories={a:f.lane('alpha'),b:f.lane('beta')})))
 if not f.enter():return
 f.stop();f.git('remote','set-url','origin',b); f.start();f.state('routed-to-beta',True);f.state('routed-again');
 if (f.t/'beta.tree').exists():f.oracle(f.guest('beta'))

def update(f):
 f.pool(mode='remote-key');f.git('config','user.x','red')
 if not f.enter():return
 for tag in ['head','base','head']:
  f.stop();f.bin=T/tag; f.start();time.sleep(.9);f.state('changed-before');f.state('changed',True)
 f.stop();f.cfg.unlink();f.bin=T/'base';f.start();f.state('back-local',True);f.oracle()

def export(f):
 f.pool();
 if not f.enter():return
 bundle=f.t/'bundle.gz'; f.cmd('export','--out',str(bundle));f.stop()
 dest=f.t/'import';f.git('clone','-q',str(f.m),str(dest));f.modules(dest);f.r=dest;f.db=dest/'.git/squeal/store.sqlite';f.git('config','user.x','red');f.cmd('import',str(bundle));f.start();f.state('import',True);f.oracle()

def ci(f):
 parts=f.t/'parts';bundle=f.t/'ci.gz';f.env['CI']='true';time.sleep(2.2)
 f.cmd('ci','record','--out',str(parts),'--','node','node_modules/vitest/vitest.mjs','run');f.cmd('ci','export','--parts',str(parts),'--out',str(bundle));f.git('config','user.x','red');f.cmd('import',str(bundle));f.start();f.state('ci-import',True);f.oracle()

def placed(f,red=False,repo=False):
 c=f.r/'squeal.config.json';cfg=json.loads(c.read_text());cfg['remote']={'needsRepository' if repo else 'alwaysLocal':['**/read.test.mjs','**/stat.test.mjs']};c.write_text(json.dumps(cfg));f.git('add','squeal.config.json');f.git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','place')
 if red:f.git('config','user.x','red')
 f.pool()
 f.enter(); f.state('placed-before');
 if not red:
  f.git('config','user.x','red');time.sleep(1.3);f.state('placed-now');f.state('placed-demand',True);f.state('placed-again');
 f.oracle()
def placedred(f):placed(f,red=True)
def needsrepo(f):placed(f,repo=True)

def dump(f,when):
 with sqlite3.connect(f'file:{f.db}?mode=ro',uri=True) as db:
  print('DB',when, 'at',round(time.time(),2),'runs',[(n[0],('A' if '/alpha/' in cwd else 'L'),got) for n,cwd,pid,got in f.attempts()])
  for query in ["select substr(worktree_id,1,6),test_path,outcome,validity,pending_phase from known_states k join checks c on c.id=k.check_id where c.kind='test'", "select substr(worktree_id,1,6),test_path,substr(key,1,8),outcome,revision from results k join checks c on c.id=k.check_id where c.kind='test'", "select test_path,kind,from_outcome,to_outcome,revision from transitions k join (select id,test_path from checks) c on c.id=k.check_id", "select key, value from meta where key like 'remote-git:%'"]:
   print('TABLE',query.split(' from ')[1].split()[0],db.execute(query).fetchall())

def twins(f):
 f.pool(mode='remote-key');assert f.enter();dump(f,'one');f.stop()
 # Same branch text and commit, same host, same clone, two unmodified linked trees.
 twin=f.t/'twin'; f.git('worktree','add','-q','--force',str(twin),'side',root=f.m);f.modules(twin);f.r=twin
 print('POINTERS',text(f.w/'.git').strip(),text(f.r/'.git').strip());f.start();time.sleep(2);f.state('twin-snapshot');f.state('twin-demand',True);dump(f,'two')

def hook(f,name='post-tool-use'):
 v=dict(session_id='review',cwd=str(f.r),hook_event_name='SessionStart' if name=='session-start' else 'PostToolUse',source='startup',tool_name='Bash',tool_input={'command':'true'},tool_response={'stdout':'','stderr':''})
 o=sp.run([f.bin,'hook','codex',name],input=json.dumps(v),text=True,capture_output=True,env={**f.env,'SQUEAL_HOOK_DEBUG':'1'},cwd=f.r,timeout=12)
 print('HOOK',name,o.returncode,o.stdout.strip()[:3600],o.stderr[:600])

def drop(f):
 (f.t/'gone').touch();pid=f.attempts()[-1][2];p=P('/proc')/str(pid)/'cmdline';args=p.read_bytes();print('DROP',time.time(),b'runner-host' in args,os.readlink(p.parent/'cwd'));assert b'runner-host' in args and pid>1
 os.kill(pid,signal.SIGKILL);time.sleep(.4)

def edit(f,names):
 for n in names:
  p=f.r/n;p.write_text(p.read_text()+'//edit\n')

def fallback(f):
 f.git('config','user.x','red'); f.pool(lost='local',mode='remote-key')
 # Size passes locally and fails remotely. A content read does the reverse.
 p=f.r/FILES[1];p.write_text(p.read_text().replace("got=='size92'","got=='size108'"));f.git('add',FILES[1]);f.git('-c','user.name=T','-c','user.email=t@example.org','commit','-qm','remote fail')
 f.start();hook(f,'session-start');f.state('initial',True);time.sleep(4);f.state('rested');dump(f,'original');hook(f);hook(f)
 drop(f);f.state('lost-no-edit'); edit(f,FILES); time.sleep(6); dump(f,'fallback-before-status');f.state('lost-after-edit');hook(f);hook(f);dump(f,'before-return')
 (f.t/'gone').unlink();print('RETURN',time.time());f.state('immediate-demand',True);time.sleep(4);dump(f,'after-4s');f.state('recovered-snapshot');hook(f);hook(f); f.state('after-demand',True);dump(f,'after-demand')

def timer(f):
 f.git('config','user.x','red');lane=f.lane('alpha',lost='local',mode='remote-key');del lane['target']; provider=f.t/'provider';provider.write_text('''#!/bin/sh
echo "$(date +%s.%N) $1" >> "$HOME/operations"
if [ "$1" = acquire ]; then echo '{"v":1,"id":"one","destination":"alpha","sleepOnIdle":true}'; fi
''');provider.chmod(0o755)
 lane.update(provider='command',providerConfig={op:[str(provider),op] for op in ('acquire','sleep','wake','release')},idleSleepMinutes=0.7)
 f.cfg.write_text(json.dumps(dict(repositories={str(f.m):lane})))
 ssh=f.t/'ssh';ssh.write_text(SSH.replace('[ ! -f "$home/gone" ] || exit 255','[ ! -f "$home/gone" ] || { echo "$(date +%s.%N) ssh-refused" >> "$home/operations"; exit 255; }'))
 assert f.enter(); drop(f);edit(f,FILES);time.sleep(7); dump(f,'timer-start')
 print('OPS',time.time(),repr(text(f.t/'operations')));time.sleep(46);print('OPS',time.time(),repr(text(f.t/'operations')));dump(f,'timer-idle');time.sleep(26);print('OPS',time.time(),repr(text(f.t/'operations')));dump(f,'timer-end')

def compare(run,tag):
 global DIST
 DIST=(W if tag=='head' else T)/'plugins/claude-code/dist'
 print('CASE',run.__name__,tag);f=F(tag,linked=run in [report,twins,moved,midgit]);
 try:run(f)
 finally:f.stop()

def moved(f):
 f.pool(mode='remote-key'); assert f.enter(); dump(f,'first');f.stop()
 pointer=text(f.w/'.git'); dest=f.t/'twin';f.git('worktree','move',str(f.w),str(dest),root=f.m);f.r=dest
 print('POINTER-EQUAL',pointer==text(f.r/'.git'));f.start();time.sleep(2);f.state('moved-snapshot');f.state('moved-demand',True);dump(f,'second')

def midgit(f):
 f.git('init','--bare','-q',str(f.t/'origin.git'));f.git('remote','add','origin',str(f.t/'origin.git'));f.pool(mode='remote-key');assert f.enter()
 for i in [0,1]:
  p=f.r/FILES[i]; gate=f.t/f'gate{i}'; os.mkfifo(gate);fd=os.open(gate,os.O_RDONLY|os.O_NONBLOCK)
  p.write_text(p.read_text().replace('if(!ok)',f"fs.writeFileSync('{gate}','x');await new Promise(r=>setTimeout(r,1500));if(!ok)"))
  ok=select.select([fd],[],9)[0];print('HELD',i,bool(ok));assert ok
  cfg=f.m/'.git/config'; old=cfg.read_bytes()
  if i==0:f.git('push','-qu','origin','main',root=f.m)
  else:f.git('branch','-qD','spare',root=f.m)
  print('MIDGIT',i,len(old),cfg.stat().st_size,old!=cfg.read_bytes());f.state('held'+str(i),True);f.state('settled');
  if i==0:f.git('branch','-q','--track','spare','origin/main',root=f.m);time.sleep(1);f.state('tracked',True)

for run in [midgit,moved,fallback]:
 for tag in ['base','head']:
  try:compare(run,tag)
  except Exception:traceback.print_exc()
