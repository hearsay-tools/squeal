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
def frame(sock):
 def n(count):
  b=b''
  while len(b)<count:
   part=sock.recv(count-len(b))
   if not part:raise EOFError
   b+=part
  return b
 return n(struct.unpack('!I',n(4))[0])
def send(sock,data):sock.sendall(struct.pack('!I',len(data))+data)
class Trace:
 def __init__(s,r,cut=None,delay=0):
  s.r=r;s.cut=cut;s.delay=delay;s.log=[];s.marks=[];s.fired=False;s.fail=[];s.n=0;s.done=False
  d=r.h/getattr(r,'relay','z')/'squeal';d.mkdir(parents=True,exist_ok=True);name=d/r.sock().name;name.unlink(missing_ok=True)
  s.l=socket.socket(socket.AF_UNIX);s.l.bind(str(name));name.chmod(0o600);s.l.listen();s.l.settimeout(.3)
  threading.Thread(target=s.work,daemon=True).start()
 def event(s,key):
  s.log.append(key)
  if s.cut and s.cut[:2]==(key,s.log.count(key)):s.fired=True;s.cut[2]()
 def work(s):
  while not s.done:
   try:c=s.l.accept()[0]
   except TimeoutError:continue
   except OSError:return
   try:
    with c,socket.socket(socket.AF_UNIX) as u:
     u.settimeout(12);u.connect(str(s.r.sock()));send(c,frame(u));q=frame(c);tag=q[0];req=json.loads(q[1:]);s.event('>'+str(tag))
     if tag in (2,4):s.r.req=req;s.n+=1
     send(u,q);b=frame(u);resp=json.loads(b);s.event('<'+str(tag))
     if tag==4:s.marks.append((resp[3].get('observation',{}).get('rest') if resp[2] else 'busy'))
     if tag==14 and s.n<=s.delay:b=js(resp[:2]+[False,0]).encode()
     send(c,b)
   except (EOFError,ConnectionError):pass
   except Exception as e:s.fail.append(repr(e))
 def stop(s):s.done=True;s.l.close()
class R:
 def __init__(s,i,side,k):
  s.side=side;s.k=k;s.id=side+'-'+k;s.h=h=T/('p'+str(i));s.root=h/'repo';(s.root/'node_modules').mkdir(parents=True);s.file=A;s.twin=None
  s.env=dict(HOME=str(h),TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),PATH=str(h)+':'+os.environ['PATH'],LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',SQUEAL_RUNNER_HOST=str(HOST if side!='old' else T/'oldhost/plugins/claude-code/dist/cli/squeal.mjs'))
  s.git('init','-qb','main');s.git('config','user.name','Probe');s.git('config','user.email','probe@example.org');s.put('.gitignore','node_modules/\nignored/\n.env.local\n');s.put('package.json','{"name":"fixture","private":true,"engines":{"node":">=22.19.0"}}')
  s.cfg={'nodeTest':[{'name':'one','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False},'runner':{'hostIdleMinutes':1},'stop':{'waitMs':0}}
  s.put(LIB,'export default true;');s.put(B,"import test from 'node:test';test('independent',()=>{});")
 def put(s,f,t):
  p=s.root/f;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(t);return p
 def cmd(s,*args,via=False):
  env=dict(s.env)
  if via:env['XDG_RUNTIME_DIR']=str(s.h/getattr(s,'relay','z'))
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
 def sock(s):return next((s.h/'squeal').glob('*.sock'))
 def obs(s,wake=False):
  q=copy.deepcopy(s.req);q[4]=int(1000*time.time())+9000;q[5]=q[5][:2]+(([True,False] if s.side in ('head','prev') else [True]) if wake else [])
  with socket.socket(socket.AF_UNIX) as u:
   u.settimeout(11);u.connect(str(s.sock()));frame(u);send(u,bytes([4 if wake else 2])+js(q).encode());j=json.loads(frame(u))
  if not j[2]:return ['busy',j[3]]
  o=j[3]['observation'];return [o['quiet'],o['ready'],o['hosts'],o['revision'],o.get('missed')]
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
 def trio(s,path=None):return [s.ask(m,path) for m in range(3)]
 def swap(s,name):
  p=s.h/'switched';p.symlink_to(N22);p.replace(s.h/name)
 def sibling(s):
  s.swap('machine');o=s.twin;o.start();v=o.ask(path=B,ms=14000);say('SIBLING',s.id,v,s.state());assert v[0]==0
 def vitest(s):
  (s.root/'node_modules/vitest').symlink_to(W/'node_modules/vitest');s.put('vitest.config.mjs',"export default {test:{include:['*.spec.mjs'],maxWorkers:1,cache:false}};")
 def ssh(s,reporter=False):
  # The stock deterministic peer supplies listing and walk frames. Execute the test on the Node that actually connected.
  peer=(W/'rust/crates/squeal-engine/tests/assembly/remote/peer.cjs').read_text().replace('const fails = failing();','''const fails = path=>{const p=require('node:child_process').spawnSync(process.execPath,[path],{cwd:'repo'});log('actual:'+process.version+':'+path+':'+p.status);return p.status!==0};''')
  (s.h/'machine').symlink_to(N26);s.put('../peer.cjs',peer);s.put('../peer.json',js(dict(files=[A,B],trace=True,imports=True,graph={LIB:[A]})))
  script='''#!/bin/sh
set -eu
cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*) exec ./machine peer.cjs;; esac
exec sh -c "$cmd"
'''
  lane=dict(target='fake',start='eager',runners='all',lanes='all',planning='remote',environmentMode='remote-key',coverage='off',whenLost='not-run',diskCheck={'enabled':False})
  if reporter:
   script='''#!/bin/sh
set -eu
for cmd; do :; done
export HOME="$HOME/there"
mkdir -p "$HOME"; cd "$HOME"
case "$cmd" in *" runner-host "*) echo open >> ../events;; esac
exec sh -c "$cmd"
'''
   wake='echo wake >> "$HOME/events"; echo \'{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}\''
   lane.pop('target');lane.pop('environmentMode');arg=lambda x:['/bin/sh','-c',x];lane.update(provider='command',providerConfig={'acquire':arg(wake),'wake':arg(wake),'sleep':arg('echo sleep >> "$HOME/events"')},start='on-demand',runners=['node-test'])
  s.put('../ssh',script).chmod(0o700);s.put('../.config/squeal/pools.json',js({'repositories':{str(s.root):lane}}))
check26="if(!process.version.startsWith('v26.'))throw Error('wrong Node')"
node="import test from 'node:test';import dep from './dep.mjs';import fs from 'node:fs';"
vit="import {it as test} from 'vitest';import dep from './dep.mjs';import fs from 'node:fs';"
def first(r):
 k=r.k;r.put(A,node+"test('Node',()=>{"+check26+"});")
 if k in ['vitest','jest','node']:(r.h/'node').symlink_to(N26)
 if k in ('vitest','jest'):
  del r.cfg['nodeTest'];(r.root/A).unlink();(r.root/B).unlink()
 if k=='vitest':r.vitest();r.file=V;r.put(V,vit+"test('Node',()=>{"+check26+"});")
 if k=='jest':
  r.file=J;(r.root/'node_modules/jest').symlink_to((P(os.environ['JEST'])/'node_modules/jest').resolve());r.cfg['jest']=[dict(name='js',config='jest.config.js')];r.put('jest.config.js',"module.exports={testEnvironment:'node',testMatch:['<rootDir>/*.test.js']};");r.put(J,"test('Node',()=>{"+check26+"});")
 if k in ('early','late'):r.ssh()
 if k=='reporter':
  r.vitest();r.put(V,vit+"test('local',()=>{});");r.cfg['nodeTest']=[dict(name='g1',include=[A]),dict(name='g2',include=[B])];r.cfg['remote']=dict(needsRepository=[B],setup='prepare.sh');r.put('prepare.sh','#!/bin/sh\necho prepared >> "$HOME/../events"\n').chmod(0o755);r.ssh(True)
 r.commit()
 if k in ('early','late'):
  r.git('worktree','add','--detach','-q','../twin');r.twin=copy.copy(r);r.twin.root=r.h/'twin';(r.twin.root/'node_modules').mkdir()
def seed(r):
 r.start()
 if r.side=='old':
  p=r.sq('warmup');say('SEED WARM',r.id,p.returncode,p.stdout[-300:],p.stderr[-300:])
 t=Trace(r)
 try:r.initial=r.ask(ms=16000,via=True)
 finally:t.stop()
 say('SEED',r.id,r.initial,t.fail,t.log[:12],r.state(),text(r.h/'calls')[-180:]);assert r.initial[0]==int(r.k=='fail') and hasattr(r,'req')
 if r.k=='early':
  r.sibling();r.put(B,text(r.root/B)+'\n// independent edit');say('RELIST',r.id,r.ask(path=B,ms=12000),r.obs(True),r.state())
 if r.k=='reporter':
  for path in (B,V):say('OTHER',r.id,path,r.ask(path=path,ms=16000))
  p=r.sq('pools','sleep');say('SLEEP',r.id,p.returncode,p.stdout[-120:],p.stderr[-120:],r.state())
def compare(r):
 pre=r.obs();state=r.state();say('BEFORE',r.id,pre,state)
 if r.k in ('vitest','jest','node'):r.swap('node')
 if r.k=='late':r.sibling()
 if phase==2:change(r)
 if phase==3:return timing(r)
 paths=[r.file] if r.k!='reporter' else [A,B,V]
 t=Trace(r)
 try:
  first=r.ask(0,paths[0],via=True);trios=[[first,r.ask(1,paths[0]),r.ask(2,paths[0])]]+[r.trio(path) for path in paths[1:]]
 finally:t.stop()
 mid=r.obs();between=r.state();forced=r.obs(True);after=[r.trio(path) for path in paths]
 say('RESULT',r.id,'before',pre,'marks',t.marks,t.fail,'asked',trios,'mid',mid,between,'forced',forced,after,r.state())
 if r.k=='test':say('PLANT',r.id,'seed',r.initial,'wake',after[0][-1],'caught',r.initial[0]!=after[0][-1][0],'direct',r.cmd('node',A).returncode)
 return [[x[0] for x in tri] for tri in trios],[[x[0] for x in tri] for tri in after]
errors=[]
def run(cases,setup,workers=3):
 def guard(fn,r):
  try:return fn(r)
  except Exception as e:errors.append((fn.__name__,r.id));say('ERROR',fn.__name__,r.id,repr(e)[:380],traceback.format_exc()[-550:],text(r.h/'calls')[-300:]);return None
 def start(r):setup(r);seed(r);return r
 def end(r):
  try:return guard(compare,r)
  finally:guard(R.close,r)
 repos=[R(i,side,k) for i,(side,k) in enumerate(cases)]
 with cf.ThreadPoolExecutor(workers) as pool:
  ready=list(pool.map(lambda r:guard(start,r),repos));active=[r for r in ready if r];say('REST for 65s',len(active),errors)
  if active:time.sleep(65)
  out=list(pool.map(end,active));say('TOTAL',[(r.id,z) for r,z in zip(active,out)],'ERRORS',errors)
phase=int(sys.argv[1])
if phase==1:run([(side,k) for k in ('vitest','jest','node','early','late','reporter') for side in ['head','base']],first)
# Inputs: one new repository per mutation. Use the actual adapters for discovery and observation.
def keys(r):
 k=r.k;v=k.startswith('v-');n=k.removeprefix('v-');test=vit if v else node
 if v:r.vitest();r.file=V;del r.cfg['nodeTest'];(r.root/B).unlink()
 if n=='shim':
  (r.h/'selected').symlink_to(N26);r.put('../node','#!/bin/sh\nexec "$HOME/selected" "$@"\n').chmod(0o755)
 r.put('data.txt','green');r.put('dynamic.mjs','export default true;');r.put('wrong.mjs','export default false;');(r.root/'sym.mjs').symlink_to('dep.mjs');r.put('../outside','green');r.put('parts/a.mjs','export default true;');r.put('ignored/a.mjs','export default true;');r.put('.env.local','VITE_READY=green\n');r.put('../ignore','');r.git('config','core.excludesFile',str(r.h/'ignore'));r.env['READY']='green'
 val='dep';more="const read=p=>fs.readFileSync(p,'utf8');";d='ignored' if 'ignored' in n else 'parts'
 if n=='shim':val="process.version.startsWith('v26.')"
 if n=='dynamic':more+="const loaded=(await import('./dynamic.mjs')).default;";val='loaded'
 if n=='missing':more+="let miss;try{miss=await import('./'+'new.mjs')}catch(e){};";val='!miss'
 if n=='fs':val="read('data.txt')==='green'"
 if n=='mode':val="!(fs.statSync('data.txt').mode&64)"
 if n=='link':more+="import linked from './sym.mjs';";val='linked'
 if n=='outside':val="read('../outside')==='green'"
 if n=='gitconfig':val="!read('.git/config').includes('purple')"
 if n=='branch':val="read('.git/HEAD').includes('main')"
 if n=='head':val="read('.git/refs/heads/main').trim()===read('../before')"
 if n=='package':val="!read('package.json').includes('purple')"
 if n=='env':val="import.meta.env.VITE_READY==='green'"
 if n=='cli-env':val="process.env.READY==='green'"
 if n=='vitcfg':r.put('vitest.config.mjs',"export default {test:{include:['*.spec.mjs'],env:{READY:'green'}}};");val="process.env.READY==='green'"
 if n.startswith('dir'):val=f"fs.readdirSync('{d}').join()==='a.mjs'"
 if n.startswith('glob'):more+=f"const files=import.meta.glob('./{d}/*.mjs');";val='Object.keys(files).length===1'
 if n=='lock':r.put('package-lock.json','{"lockfileVersion":3,"packages":{}}')
 r.put(r.file,test+more+"test('real',()=>{if(!("+val+"))throw Error('now-broken')});");r.commit();r.put('../before',r.git('rev-parse','HEAD'))
 if n=='new':r.file_for_edit=r.file

def change(r):
 n=r.k.removeprefix('v-');d='ignored' if 'ignored' in n else 'parts';edit=lambda f,old,new:r.put(f,text(r.root/f).replace(old,new))
 if n=='test':r.put(A,text(r.root/A)+"\nthrow Error('broken');")
 if n=='import':r.put(LIB,'export default false;')
 if n=='dynamic':r.put('dynamic.mjs','export default false;')
 if n=='missing':r.put('new.mjs','export default true;')
 if n=='fs':r.put('data.txt','red')
 if n.startswith(('dir','glob')):
  if n.endswith('add'):r.put(d+'/b.mjs','export default true;')
  else:(r.root/d/'a.mjs').unlink()
 if n=='new':r.file=LIB;r.put('new.test.mjs',node+"test('new',()=>{if(dep)throw Error('new')});")
 if n=='delete':(r.root/A).unlink()
 if n=='ignore':r.put('.gitignore',text(r.root/'.gitignore')+'other\n')
 if n=='exclude':r.put('.git/info/exclude','other\n')
 if n=='global':r.put('../ignore','other\n')
 if n=='gitconfig':r.git('config','test.hue','purple')
 if n=='head':r.git('commit','--allow-empty','-qm','same tree')
 if n=='branch':r.git('switch','-qc','other')
 if n=='install':r.put('node_modules/.package-lock.json','{"lockfileVersion":3,"packages":{"node_modules/x":{"version":"1.0.0"}}}')
 if n=='lock':r.put('package-lock.json','{"lockfileVersion":3,"packages":{"node_modules/y":{"version":"1.0.0"}}}')
 if n=='settings':edit(CFG,'**/*.test.mjs','**/[ab].test.mjs')
 if n=='vitcfg':edit('vitest.config.mjs','green','red')
 if n=='package':edit('package.json','fixture','purple')
 if n=='outside':r.put('../outside','red')
 if n=='env':r.put('.env.local','VITE_READY=red\n')
 if n=='cli-env':r.env['READY']='red'
 if n=='mode':(r.root/'data.txt').chmod(0o700)
 if n=='link':(r.h/'link').symlink_to('wrong.mjs');(r.h/'link').replace(r.root/'sym.mjs')
 if n=='same':r.put(LIB,text(r.root/LIB))
 if n=='shim':r.swap('selected');say('NODE NOW',r.id,r.cmd('node','--version').stdout)
def clockseed(r):
 r.put(A,node+"test('real',()=>{if(!dep)throw Error('now-broken')});");r.commit()
def timing(r):
 k=r.k;side=r.side
 if k in ['old-cli','old-daemon']:
  cli='old' if k=='old-cli' else 'head'
  def ask():
   p=r.sq('status',A,'--json','--wait','5700',cli=cli)
   try:v=json.loads(p.stdout)['selection'];return (p.returncode,v.get('reason') or v.get('result'),v.get('complete'))
   except Exception:return (p.returncode,p.stdout[-100:],p.stderr[-140:])
  now=ask();mid=r.obs();r.put(LIB,'export default false;');changed=ask();follow=r.ask();say('VERSIONS',r.id,cli,now,mid,changed,follow);return now,changed,follow
 if k.startswith('crowd'):
  n=int(k[5:]);gate=threading.Barrier(n)
  def together(i):
   x=copy.copy(r);x.relay='z'+str(i);t=Trace(x)
   try:gate.wait(timeout=15);a=x.ask(ms=8200,via=True);return a[0:2],t.marks,t.fail
   finally:t.stop()
  with cf.ThreadPoolExecutor(n) as pool:out=list(pool.map(together,range(n)))
  marks=[m for _,nums,_ in out for m in nums if type(m)==int];say('CROWD',r.id,n,len(marks),len(set(marks)),out,r.obs());return len(marks),len(set(marks))
 cuts=[('>7',1,0),('>4',1,0),('<4',1,0),('>14',1,0),('<14',1,0),('>14',2,0),('<14',2,0),('>4',2,1),('>4',3,2),('<4',2,1),('<4',3,2)]
 if k.startswith('cut'):key,num,hold=cuts[int(k[3:])]
 else:key,num,hold='<14',1,1
 def fire():
  if k not in ('wake','restart','look3'):r.put(LIB,'export default false;')
  if k.startswith('wake'):say('WAKE',r.id,r.obs(True))
  if k.startswith('restart'):r.close();r.start();say('RESTART',r.id)
 if k=='look3':hold=2
 tag='2' if side=='base' and num!=1 and key in ('>4','<4') else None
 if tag:key=key[0]+tag;num-=1
 t=Trace(r,(key,num,fire),hold)
 try:during=r.ask(via=True)
 finally:t.stop()
 say('FIRST',r.id,t.fired,during,t.marks,t.log[:36],t.fail)
 t2=Trace(r)
 try:follow=r.ask(via=True)
 finally:t2.stop()
 say('FOLLOW',r.id,follow);forced=r.obs(True);after=r.ask();say('CUT',r.id,key,num,t.fired,during,t.marks,t.log[:38],t.fail,'next',follow,'forced',forced,after);return t.fired,[during[0],follow[0],after[0]]
if phase==3:
 names='cut5 cut6 restart restart-edit'.split()
 run([(side,k) for k in names for side in ['head','base']]+[('head','old-cli'),('old','old-daemon'),('base','old-cli')],clockseed,3)
