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
  obj=json.loads(text(W/f'test/fixtures/codex-hooks/exec/{name}.json'));obj.update(session_id=session,transcript_path=str(s.h/'rollout.jsonl'),cwd=str(s.root))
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
  if kind=='wake':
   arg=lambda op:['/bin/sh','-c','echo "$(date +%s%3N) '+op+'" >> "$HOME/events"; '+('if [ -e "$HOME/down" ]; then echo refused-wake >&2; exit 1; fi; ' if op=='wake' else '')+('echo \'{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}\'' if op!='sleep' else ':')]
   lane.pop('target');lane.update(provider='command',providerConfig={op:arg(op) for op in ('acquire','wake','sleep')})
  s.put('../.config/squeal/pools.json',js({'repositories':{str(s.root):lane}}))
  if kind!='wake':s.down()
  s.t=ms();s.start()
  if s.twin:s.twin.start()
  if kind=='wake':
   ans=s.ask(ms=12000);assert ans[0]==0,ans
   if s.twin:assert s.twin.ask(ms=12000)[0]==0
   p=s.sq('pools','sleep');assert p.returncode==0,p.stderr
   s.down();s.put(A,TEST+'\n//w');s.t=ms()
   if s.twin:s.twin.put(A,TEST+'\n//w2')
   say('FAILWAKE',s.id,s.ask(ms=3500))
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
  r.prep(kind,v);time.sleep(2.5);info=r.info();twin=r.twin.info() if r.twin else None
  say('BEFORE',r.id,info,twin,r.logs(r.t),text(r.h/'where'));start=ms();time.sleep(60);logs=r.logs(start,start+60000)
  say('IDLE',r.id,{k:len(v) for k,v in logs.items()}, {k:(v if len(v)<20 else v[:4]+v[-3:]) for k,v in logs.items()},r.info(),r.twin.info() if r.twin else '')
 except Exception as e:say('ERROR',r.id,traceback.format_exc(),text(r.h/'events')[-500:]);raise
 finally:r.close()
if phase=='idle':
 with cf.ThreadPoolExecutor(12) as pool:
  tasks=[pool.submit(idle,i,*case) for i,case in enumerate((k,v) for v in ['one','double','beside'] for k in kinds)]
  for x in tasks:x.result()
