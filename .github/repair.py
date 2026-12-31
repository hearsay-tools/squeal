import os,sys,time,json,socket,struct,sqlite3,copy,traceback,subprocess as sp,threading,concurrent.futures as cf
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); os.umask(0o077)
N26=os.environ['SQUEAL_NODE']; N22=os.environ['SQUEAL_PEER_NODE']; HOST=W/'plugins/claude-code/dist/cli/squeal.mjs'
A='a.test.mjs'; B='b.test.mjs'; V='v.spec.mjs'; LIB='dep.mjs'; CFG='squeal.config.json'; J='a.test.js'
js=lambda d:json.dumps(d,separators=(',',':'))
def text(path):return path.read_text() if path.exists() else ''
lock=threading.Lock()
def say(*a):
 with lock:print(*a,flush=True)
class R:
 def __init__(s,i,side,k):
  s.side=side;s.k=k;s.id=side+'-'+k;s.h=h=T/('p'+str(i));s.root=h/'repo';(s.root/'node_modules').mkdir(parents=True);s.file=A;s.twin=None
  s.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=str(h)+':'+os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(HOST if side!='old' else T/'old.mjs'))
  s.git('init','-qb','main');s.git('config','user.name','Probe');s.git('config','user.email','probe@example.org');s.put('.gitignore','node_modules/\nignored/\n.env.local\n');s.put('package.json','{"name":"fixture","private":true,"engines":{"node":">=22.19.0"}}')
  s.cfg={'nodeTest':[{'name':'one','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'hostIdleMinutes':1},'stop':{'waitMs':0}}
  s.put(LIB,'export default true;');s.put(B,"import test from 'node:test';test('independent',()=>{});")
 def put(s,f,t):
  p=s.root/f;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(t);return p
 def cmd(s,*args,via=False):
  env=dict(s.env)
  if via:env['XDG_RUNTIME_DIR']=str(s.h/'z')
  return sp.run(args,env=env,cwd=s.root,capture_output=True,text=True,timeout=27)
 def git(s,*args):
  p=s.cmd('git',*args);assert not p.returncode,p.stderr;return p.stdout.strip()
 def sq(s,*args,via=False,cli=None):return s.cmd(T/(cli or s.side),*args,via=via)
 def commit(s):s.put(CFG,js(s.cfg));s.git('add','.');s.git('commit','-qm','seed')
 def start(s):
  p=s.sq('start');assert p.returncode==0,(p.stdout,p.stderr)
 def close(s):
  if s.twin:s.twin.sq('stop')
  s.sq('stop')
 def sql(s,q):
  with sqlite3.connect(s.h/'repo/.git/squeal/store.sqlite') as c:return c.execute(q).fetchall()
 def state(s):
  rows=s.sql("select c.test_path,substr(r.key,1,8),r.outcome,r.revision from results r join checks c on c.id=r.check_id where c.kind='test' order by r.recorded_at")
  machine=s.sql("select json_extract(value,'$.nodeVersion') from meta where key like 'remote-machine:%'")
  calls=text(s.h/'calls');return rows,machine,[calls.count('there testFiles'),calls.count('actual:'),text(s.h/'events').splitlines()]
 def ask(s,mode=2,path=None,ms=6500,via=False,cli=None):
  a=['status',path or s.file]+(['--json'] if mode else [])+(['--wait',str(ms)] if mode==2 else []);p=s.sq(*a,via=via,cli=cli)
  if mode==0:return [p.returncode,(p.stdout+p.stderr).strip().splitlines()[-1:]]
  try:
   obj=json.loads(p.stdout);sel=obj['selection'];assert sel['code']==p.returncode and sel['result']=={0:'pass',1:'fail',3:'none'}[p.returncode] and sel==obj.get('wait',obj.get('named'))
  except Exception:return [p.returncode,'INVALID',p.stdout[-500:],p.stderr[-350:]]
  return [p.returncode,sel.get('reason') or sel['result'],sel['complete'],[(t['path'],t['state']) for t in sel.get('testFiles',[])]]
 def vitest(s):
  (s.root/'node_modules/vitest').symlink_to(W/'node_modules/vitest');s.put('vitest.config.mjs',"export default {test:{include:['*.spec.mjs'],maxWorkers:1,cache:false}};")
  s.put(V,"import {it} from 'vitest';it('local',()=>{});")
 def hook(s,name='post-tool-use',session='probe'):
  obj=json.loads(text(W/f'test/fixtures/codex-hooks/exec/{name}.json'));obj.update(session_id=session,transcript_path=str(s.h/('rollout-'+session+'.jsonl')),cwd=str(s.root))
  p=sp.run([T/s.side,'hook','codex',name],env=s.env,cwd=s.root,input=js(obj),text=True,capture_output=True,timeout=12);assert p.returncode==0,p.stderr;return p.stdout
 def info(s):
  p=s.sq('status','--json');obj=json.loads(p.stdout);return [obj.get(k) for k in ('remote','testFilesListed','testFileCounts','daemon')]
 def logs(s,t=0,end=1e16):
  logs={}
  for line in text(s.h/'events').splitlines():
   at,k=line.split(' ',1);at=int(at)
   if t<=at<end:logs.setdefault(k,[]).append(round((at-t)/1000,2))
  return logs
 def down(s): (s.h/'down').touch()
 def up(s):
  if s.kind=='lock':
   remote=P(text(s.h/'where').splitlines()[0]);assert s.h in remote.parents
   (remote/MARK).write_text(text(s.root/MARK))
  (s.h/'down').unlink()
 def prep(s,kind,variant):
  s.kind=kind;s.cfg['baseline']['onStart']='lookup-then-run-missing';s.cfg['runner']['hostIdleMinutes']=20
  (s.root/B).unlink();s.put(A,TEST)
  if kind=='lock':
   s.put(MARK,'version: 1\n');s.cfg['remote']={'setup':'setup.sh'};s.put('setup.sh',SETUP).chmod(0o755)
  if variant=='beside':s.vitest()
  s.commit()
  if variant=='double':
   s.git('worktree','add','--detach','-q','../twin');s.twin=o=copy.copy(s);o.root=o.h/'twin';(o.root/'node_modules').mkdir()
   if kind=='lock':o.put(MARK,'version: 1\n');o.put('setup.sh',SETUP+'\n').chmod(0o755)
  s.put('../git','''#!/bin/sh
case " $* " in *" status "*) echo "$(date +%s%3N) git-${PWD##*/}" >> "'''+str(s.h)+'''/events";; esac
exec /usr/bin/git "$@"
''').chmod(0o700)
  s.put('../ssh','''#!/bin/sh
set -eu
for cmd; do :; done
case " $* " in *" -O exit "*) exit 0;; esac
case "$cmd" in *" runner-host "*) tag=host;; *) tag=other;; esac
echo "$(date +%s%3N) ssh-$tag" >> "$HOME/events"
if [ -e "$HOME/down" ]; then
 case '''+kind+''' in
 node) export PATH="'''+str(P(N22).parent)+''':$PATH";;
 lost|wake) echo 'Connection refused' >&2; exit 255;;
 esac
fi
export HOME="$HOME/there"
mkdir -p "$HOME"; cd "$HOME"; exec sh -c "$cmd"
''').chmod(0o700)
  lane=dict(target='fake',start='eager',runners=['node-test'],lanes='all',planning='remote',whenLost='not-run',diskCheck={'enabled':False})
  if kind=="node":lane["environmentMode"]="match-local"
  if kind=='wake':
   def arg(op):
    hook={"wake":'if [ -e "$HOME/down" ]; then echo refused-wake >&2; exit 1; fi',"acquire":'echo \'{"v":1,"id":"box\'$$\'","destination":"fake","sleepOnIdle":true}\'',"sleep":":"}
    return ["/bin/sh","-c",'echo "$(date +%s%3N) '+op+'" >> "$HOME/events"; '+hook[op]]
   lane.pop('target');lane.update(provider='command',providerConfig={op:arg(op) for op in ('acquire','wake','sleep')})
  s.put('../.config/squeal/pools.json',js({'repositories':{str(s.root):lane}}))
  s.down()
  s.t=ms();s.start()
  if s.twin:s.twin.start()
  if kind=='wake':
   time.sleep(2);say('FAILWAKE',s.id,s.sq('run','tests','--wait=3500',A).returncode)
   if s.twin:s.twin.ask(ms=1800)
TEST="import test from 'node:test';import dep from './dep.mjs';test('target',()=>{if(!dep)throw Error('BROKEN1282')});"
SETUP='''#!/bin/sh
mkdir -p node_modules
echo 'version: 2' > node_modules/.yarn-state.yml
pwd >> "$HOME/../where"
'''
MARK='node_modules/.yarn-state.yml'
def ms():return int(time.time()*1000)
phase,side=sys.argv[1:];kinds=['lock','node','lost','wake']
def idle(i,kind,v):
 r=R(i,side,kind+'-'+v)
 try:
  r.prep(kind,v);time.sleep(10);info=r.info();twin=r.twin.info() if r.twin else None
  say('BEFORE',r.id,info,twin,r.logs(r.t),text(r.h/'where'));start=ms();time.sleep(60);logs=r.logs(start,start+60000)
  say('IDLE',r.id,{k:len(v) for k,v in logs.items()}, {k:(v if len(v)<20 else v[:4]+v[-3:]) for k,v in logs.items()},r.info(),r.twin.info() if r.twin else '')
 except Exception as e:say('ERROR',r.id,traceback.format_exc(),text(r.h/'events')[-500:]);raise
 finally:r.close()
if phase=='idle':
 with cf.ThreadPoolExecutor(12) as pool:
  tasks=[pool.submit(idle,i,*case) for i,case in enumerate((k,v) for v in ['one','double','beside'] for k in kinds)]
  for x in tasks:x.result()
def recover(i,which,kind,action):
 r=R(i,which,kind+'-'+action)
 try:
  r.prep(kind,'one')
  if action=='tool':say('SESSION',r.id,'registered' in r.hook('session-start'))
  time.sleep(10);before=r.info();t=ms();r.up();answer='';cmd=None
  if action in ('test','tool'):r.put(A,TEST+'\n// after')
  if action=='source':r.put(LIB,'export default false;')
  if action=='install':
   if kind=='lock':r.put(MARK,'version: 2\n');r.up_install=True;remote=P(text(r.h/'where').splitlines()[0]);(remote/MARK).write_text(text(r.root/MARK))
   else:r.put('pnpm-lock.yaml',"lockfileVersion: '9.0'\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\nimporters:\n  .: {}\n")
  if action=='tool':answer=r.hook()[:90]
  if action=='session':answer=r.hook('session-start')[:90]
  if action=='run':
   p=r.sq('run','tests','--wait=12000',A);answer=[p.returncode,(p.stdout+p.stderr)[-135:]]
  if action=='wait':answer=r.ask(ms=12000)
  cmd=ms()-t;say('START',r.id,'outage',t-r.t,before[0][:105],cmd,repr(answer),r.logs(t))
  time.sleep(max(0,(38 if kind=="lock" else 24)-(ms()-r.t)/1000))
  records=r.sql("select c.test_path,r.outcome,r.recorded_at-? from results r join checks c on c.id=r.check_id where c.kind='test' order by r.recorded_at".replace('?',str(t)));after=r.info();logs=r.logs(t)
  say('RECOVER',r.id,'outage',t-r.t,'cmd',cmd,repr(answer),'rows',records,'after',after[:3],{k:v[:5] for k,v in logs.items()})
 except Exception as e:say('ERROR',r.id,traceback.format_exc(),text(r.h/'events')[-350:]);raise
 finally:r.close()
if phase=='time':
 with cf.ThreadPoolExecutor(8) as pool:
  tasks=[pool.submit(recover,i,which,kind,a) for i,(which,kind,a) in enumerate((w,k,a) for a in ('wait','run','idle','test','source','install','session','tool') for k in ('lost','wake','lock') for w in [side])]
  for x in tasks:x.result()
import random

def story(i,which,kind):
 r=R(i,which,kind+'-story');rng=random.Random(1282);ops=[]
 try:
  r.prep(kind,'one');r.git('switch','-qc','alternate');r.put('branch.mjs','export default 2;');r.git('add','branch.mjs');r.git('commit','-qm','add branch');r.git('switch','-q','main')
  time.sleep(8);info=r.info();hello=r.hook('session-start');say('BEGIN',r.id,info[:3],hello[:210]);branch='main';created=[]
  for n in range(30):
   op=rng.choice(['edit','create','branch','setting','test']+(['delete'] if created else [])) if n<29 else 'fail';ops.append(op)
   if op=='edit':r.put(LIB,'export default true; // '+str(n))
   if op=='test':r.put(A,TEST+' // '+str(n))
   if op=='fail':r.put(LIB,'export default false;')
   if op=='create':
    p=f'file{n}.test.mjs';created.append(p);r.put(p,f"import test from 'node:test';test('extra{n}',()=>{{}});")
   if op=='delete':(r.root/created.pop(rng.randrange(len(created)))).unlink()
   if op=='branch':branch='alternate' if branch=='main' else 'main';r.git('switch','-q',branch)
   if op=='setting':r.cfg['stop']['waitMs']=n*100;r.put(CFG,js(r.cfg))
   time.sleep(.17)
  say('EDITS',r.id,ops,created,r.info()[:3],r.state()[0]);r.up();time.sleep(37)
  def snapshot(stage):
   rows=r.sql("select c.test_path,r.key,r.outcome,r.fingerprint from results r join checks c on c.id=r.check_id join test_file_keys k on c.test_path=k.path and k.key=r.key where c.kind='test' order by c.test_path")
   statuses=[r.ask(1,p) for p in (A,*created)];p=r.sq('why','target','--json');why=json.loads(p.stdout) if p.stdout else {};say('SNAP',r.id,stage,r.info()[:3],rows,statuses,p.returncode,str(why)[:880]);return rows,statuses,why
  pre=snapshot('autonomous');calls=[r.hook() for _ in range(4)];say('NEWS',r.id,['BROKEN1282' in v for v in calls],[v[:530] for v in calls if v]);say('CONFIRM',r.id,r.ask(ms=12000));warm=snapshot('warm')
  r.close();time.sleep(1);(r.root/'.git/squeal').rename(r.h/'old-store');r.start();time.sleep(7);cold=snapshot('fresh');say('STORY',r.id,'before',pre[:2]==cold[:2],'warm',warm[:2]==cold[:2],'why diff',[k for k in cold[2] if warm[2].get(k)!=cold[2][k]])
 except Exception as e:say('ERROR',r.id,traceback.format_exc(),text(r.h/'events')[-350:]);raise
 finally:r.close()
if phase=='more':
 with cf.ThreadPoolExecutor(12) as pool:
  tasks=[pool.submit(recover,i,w,'wake',a) for i,(w,a) in enumerate((w,a) for a in ('idle','source','test','session','tool','wait') for w in ('base','head'))]
  for x in tasks:x.result()
if phase=='extra':
 with cf.ThreadPoolExecutor(8) as pool:
  tasks=[pool.submit(story,i,w,k) for i,(w,k) in enumerate((w,k) for w in ['base','head'] for k in ['lost','lock'])]
  tasks.extend(pool.submit(recover,i+25,w,k,a) for i,(w,k,a) in enumerate((w,k,a) for k in ("lost","lock") for a in ("session","tool") for w in ("base","head")))
  tasks.extend(pool.submit(recover,i+10,'mid',k,a) for i,(k,a) in enumerate((k,a) for k in ('lost','lock','wake') for a in ('wait','run')))
  for x in tasks:x.result()
def edge(i,w,case):
 r=R(i,w,'edge-'+case)
 try:
  if case=='install':r.put('package.json',js(dict(name='fixture',private=True,dependencies={'pkg':'1.0.0'})));r.put('node_modules/pkg/package.json','{"name":"pkg","version":"1.0.0"}')
  r.prep('lock' if case=='install' else 'lost','one');time.sleep(16);before=r.info();t=ms()
  ans='';
  if case!='install':ans=r.ask(ms=4000);time.sleep(1)
  middle=r.info();r.up();up=ms()
  if case=='install':r.put(MARK,'version: 2\n');remote=P(text(r.h/'where').splitlines()[0]);(remote/MARK).write_text(text(r.root/MARK))
  if case=='edit':r.put(LIB,'export default false;')
  if case=='session':ans=[ans,r.hook('session-start')[:200]]
  say('EDGE',r.id,before[0],ans,middle[0],r.logs(t));time.sleep(21);say('CHECK',r.id,r.info()[0],r.state()[0],r.logs(up))
  time.sleep(1);say("END",r.id,r.info()[0],r.sql(f'select outcome,recorded_at-{up} from results'),{k:v[:5] for k,v in r.logs(up).items()})
 finally:r.close()
if phase=='edge':
 with cf.ThreadPoolExecutor(12) as pool:
  tasks=[pool.submit(edge,i,w,k) for i,(w,k) in enumerate((w,k) for k in ['edit','session','idle'] for w in ['base','mid','head','fixed'])]
  for x in tasks:x.result()
if phase=='confirm':
 with cf.ThreadPoolExecutor(6) as pool:
  tasks=[pool.submit(recover,i+80,'fixed',k,a) for i,(k,a) in enumerate((k,a) for k in ('lost','wake','lock') for a in ('wait','run'))]
  for x in tasks:x.result()
def chain(i,w,case):
 r=R(i,w,'chain-'+case)
 try:
  r.prep('lost','beside' if case=='beside' else 'one');time.sleep(10);t=ms();history=[r.info()[0]]
  if case=='run':
   p=r.sq('run','tests','--wait=5000',A);history.append([p.returncode,(p.stdout+p.stderr)[-230:],r.info()[0]])
  else:
   for _ in range(4):history.append([r.ask(ms=4000),r.info()[0]]);time.sleep(.4)
  say('CHAIN',r.id,history,r.logs(t))
  if case=='count':
   time.sleep(24);say('NEXT',r.id,r.info()[0],r.logs(t));r.up();say('BACK',r.id,r.ask(ms=12000));return
  r.up();up=ms();r.put(LIB,'export default false;')
  if case=='run':
   p=r.sq('run','tests','--wait=12000',A);say('BACK',r.id,p.returncode,(p.stdout+p.stderr)[-180:],r.state()[0]);return
  time.sleep(26);say('BACK',r.id,r.info()[0],r.sql(f'select c.test_path,r.outcome,r.recorded_at-{up} from results r join checks c on c.id=r.check_id where c.kind=\'test\''),r.logs(up))
 finally:r.close()
if phase=='repeat':
 with cf.ThreadPoolExecutor(8) as pool:
  tasks=[pool.submit(chain,i+60,w,k) for i,(w,k) in enumerate((w,k) for k in ['four','beside','count','run'] for w in ['base','fixed'])]
  for x in tasks:x.result()
