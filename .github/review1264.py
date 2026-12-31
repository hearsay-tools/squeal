import os,sys,subprocess as sp,threading as th,socket,struct,json,time,random,traceback,itertools
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path as P
T=P(os.environ['TMPDIR']); W=P.cwd(); os.umask(0o077)
HOST=W/'plugins/claude-code/dist/cli/squeal.mjs'; BINS={'base':[T/'base'],'head':[T/'head'],'stable':['node',T/'stable/plugins/claude-code/dist/cli/squeal.mjs']}
a,b,lib,new='a.test.mjs','b.test.mjs','lib.mjs','new.test.mjs'
config='squeal.config.json'; ignored='extra.mjs'; green='export default true;'; red='export default false;'
peer=(W/'rust/crates/squeal-engine/tests/assembly/remote/peer.cjs').read_text().replace('const fails = failing();','''
  const failed = new Set(files.filter(f => require('node:child_process').spawnSync(process.execPath,[f.path], {cwd:'repo'}).status!==0).map(f=>f.path));
  const fails = p=>failed.has(p);
  log(`actual=${[...failed].join()||'pass'}`);
  if(fs.existsSync('armed') && files.some(f=>f.path==='b.test.mjs')) fs.writeFileSync('hold-testFiles','');
''').replace('function listed() {', '''function listed() { return fs.readdirSync('repo').filter(p=>p.endsWith('.test.mjs')).sort();''')
ssh='''#!/bin/sh
cd "$HOME"
for cmd; do :; done
case "$cmd" in
 *" runner-host "*) exec node peer.cjs;;
 *) exec sh -c "$cmd";;
esac
'''
def js(o): return json.dumps(o,ensure_ascii=False,separators=(',',':'))
def read(f): return f.read_text() if f.exists() else ''
def out(p): return (p.returncode,p.stdout[-420:],p.stderr[-420:])
def parse(p):
 try:return json.loads(p.stdout)
 except:return {}
class Repo:
 def __init__(s,id,side):
  s.side=side;s.h=h=T/id;s.r=h/'repo';s.r.mkdir(parents=True);(s.r/'node_modules').mkdir();s.e=dict(HOME=str(h),PATH=str(h)+':'+os.environ['PATH'],TMPDIR=str(h),XDG_RUNTIME_DIR=str(h),SQUEAL_RUNNER_HOST=str(HOST),GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8')
  s.put('.gitignore','node_modules/\nextra.mjs\n'); s.git('init','-qb','main');s.git('config','user.name','Probe');s.git('config','user.email','probe@example.org')
 def do(s,*args,via=False,timeout=22):
  e=dict(s.e);e.update({'XDG_RUNTIME_DIR':str(s.h/'front')} if via else {})
  return sp.run(args,cwd=s.r,env=e,timeout=timeout,text=True,capture_output=True)
 def git(s,*args):
  p=s.do('git',*args);assert p.returncode==0,out(p)
 def put(s,f,t): (s.r/f).write_text(t)
 def commit(s): s.git('add','--','.');s.git('commit','-qm','fixture')
 def sq(s,*args,**kw): return s.do(*BINS[s.side],*args,**kw)
 def start(s):
  p=s.sq('start');assert p.returncode==0,out(p)
 def stop(s):
  (s.h/'armed').unlink(missing_ok=True);(s.h/'hold-testFiles').unlink(missing_ok=True)
  s.sq('stop',timeout=12)
 def config(s):return {'nodeTest':[{'name':'app','include':['**/*.test.mjs']}], 'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False},'complexity':{'enabled':False}}
 def lane(s,kind):
  h=s.h;cfg=s.config();graph={lib:[a,new]};s.put(lib,green)
  ext='';check='ok';s.put(ignored,green)
  if kind=='ignored':
   ext="import extra from './extra.mjs';";check+='&&extra';graph[ignored]=[a]
  if kind=='config':
   ext="import fs from 'node:fs';";check+="&&!JSON.parse(fs.readFileSync('squeal.config.json')).complexity.enabled";graph[config]=[a]
  s.put(config,js(cfg));s.put(a,"import test from 'node:test';import ok from './lib.mjs';"+ext+"test('works',()=>{if(!("+check+"))throw Error('bad')});")
  s.put(b,"import test from 'node:test';import fs from 'node:fs';test('works',()=>{if(fs.existsSync('../red'))throw Error('bad')});")
  s.commit()
  if kind=='branch':
   s.git('switch','-qc','other');s.put(lib,red);s.commit();s.git('switch','-q','main')
  (h/'ssh').write_text(ssh);(h/'ssh').chmod(0o700);(h/'peer.cjs').write_text(peer);(h/'peer.json').write_text(js(dict(files=[a,b],trace=True,imports=True,graph=graph)))
  d=h/'.config/squeal';d.mkdir(parents=True);(d/'pools.json').write_text(js({'repositories':{str(s.r):{'target':'fake','start':'eager','runners':'all','lanes':'all','planning':'remote','environmentMode':'remote-key','coverage':'off','whenLost':'not-run','diskCheck':{'enabled':False}}}}))
  s.start();p=s.sq('status',a,b,'--wait','12000','--json'); assert not p.returncode,('seed',out(p),read(h/'calls')[-500:]);s.seed=parse(p)['selection']
  if kind=='failure':(h/'red').touch()
  (h/'armed').touch()
  if kind=='failure' and int(h.name[1:])%36<18:
   p=s.sq('run','--fast','--force');assert not p.returncode,('force',out(p))
  else:s.put(b,read(s.r/b)+'\n// trigger a run\n')
  limit=time.monotonic()+5
  while 'held testFiles' not in read(h/'calls'):
   assert time.monotonic()<limit,('no gate',out(p),read(h/'calls')[-600:]);time.sleep(.006)
  assert kind!='failure' or 'actual='+b in read(h/'calls'),read(h/'calls')[-560:]
 def change(s,k):
  if k=='named':s.put(a,read(s.r/a)+"\nthrow Error('edit');")
  if k=='import':s.put(lib,red)
  if k=='config':s.put(config,read(s.r/config).replace('"complexity":{"enabled":false','"complexity":{"enabled":true'))
  if k=='new':s.put(new,"import './lib.mjs'; throw Error('new test');")
  if k=='delete':(s.r/lib).unlink()
  if k=='branch':s.git('switch','-q','other')
  if k=='ignored':s.put(ignored,red)

def frame(c):
 def get(n):
  data=b''
  while len(data)<n:
   v=c.recv(n-len(data))
   if not v:raise EOFError
   data+=v
  return data
 h=get(4);return h+get(struct.unpack('>I',h)[0])
class Relay:
 def __init__(s,r,kind,cut):
  s.r=r;s.k=kind;s.cut=cut;s.events=[];s.fired=None;s.info=[]
  s.up=next((r.h/'squeal').glob('*.sock'));p=r.h/'front/squeal';p.mkdir(parents=True)
  s.l=socket.socket(socket.AF_UNIX);s.l.bind(str(p/s.up.name));(p/s.up.name).chmod(0o600);s.l.listen();s.l.settimeout(.3);s.done=False
  th.Thread(target=s.main,daemon=True).start()
 def main(s):
  while not s.done:
   try:c=s.l.accept()[0]
   except TimeoutError:continue
   except OSError:return
   try:
    with c,socket.socket(socket.AF_UNIX) as u:
     u.settimeout(3);c.settimeout(3);u.connect(str(s.up));c.sendall(frame(u));q=frame(c);tag=q[4];s.event('>'+str(tag));u.sendall(q);v=frame(u);s.event('<'+str(tag));j=json.loads(v[4:]);s.info.append((tag,j[2:]))
     if isinstance(s.k,list) and tag in s.k:
      z=js(j[:2]+[False,0]).encode();v=struct.pack('>I',len(z))+z
     if s.k=='once' and tag==14 and sum(1 for t,_ in s.info if t==14)==1:
      assert j[2] and len(j[3]['tests'])==1;j[3]['tests']=[]
      z=js(j).encode();v=struct.pack('>I',len(z))+z
     c.sendall(v)
   except (OSError,EOFError):pass
 def event(s,name):
  s.events.append(name)
  if s.fired==None and len(s.events)==s.cut:s.fire(name)
 def fire(s,name):
  s.fired=name;s.r.change(s.k)
 def stop(s):s.done=True;s.l.close()
def shape(x):
 if isinstance(x,dict):return {k:shape(v) for k,v in x.items() if k!='waitsFor'}
 if isinstance(x,list):return [shape(t) for t in x]
 return type(x).__name__
def validate(s,p):
 v=parse(p);sel=v.get('selection',{});
 if sel:
  assert sel==v.get('wait',v.get('named')) and p.returncode==sel['code'] and sel['result']=={0:'pass',1:'fail',3:'none'}[p.returncode],out(p)
 return sel
def init(side,name):
 r=Repo(side[0]+name,side);r.put(config,js(r.config()));r.put(lib,green);r.put(a,"import test from 'node:test';test('works',async()=>{if(!(await import('./lib.mjs')).default)throw Error('bad')});");r.commit();r.start();p=r.sq('status',a,'--wait','12000','--json');assert not p.returncode,out(p);return r
texts={'comparison':'the daemon has not stored its pass over the latest edits; comparison with the files is pending','results':'the daemon has not confirmed the results during this look','listing':'the daemon has not confirmed its list of test files yet','readers':'the daemon has not told yet which test files read lib.mjs'}
def show(r,name,want,via=False,wait=False,source=False):
 args=['status',lib if source else a]+(['--wait','1000'] if wait else [])
 p=r.sq(*args,'--json',via=via);v=validate(r,p);t=r.sq(*args,via=via);what=v.get('waitsFor',{}).get('what');msg=t.stdout+t.stderr
 print('answer',r.side,name,args,p.returncode,v.get('reason'),v.get('result'),v.get('waitsFor'),[(f['state'],f.get('verdict')) for f in v.get('testFiles',[])],msg.strip()[-530:])
 assert p.returncode==3==t.returncode and v['result']=='none' and v['reason']=='unsynced',out(p)
 if r.side=='head':
  assert what==want and texts[want] in msg, (want,what,msg)
  if want=='comparison':assert all(f['state']!='current' for f in v['testFiles'])
def startup(side,kill,cut):
 name=('killed' if kill else 'stopped')+cut;r=init(side,name);gate=r.h/'hold';held=r.h/'held';start=None
 try:
  if kill:
   # Read the kernel peer identity from this fixture's private socket.
   with socket.socket(socket.AF_UNIX) as sock:
    sock.connect(str(next((r.h/'squeal').glob('*.sock'))));pid,uid,gid=struct.unpack('3i',sock.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12));assert uid==os.getuid() and pid>1
    proc=P('/proc')/str(pid)/'exe';assert proc.samefile(BINS[side][0]),proc.resolve().name
    os.kill(pid,9);limit=time.monotonic()+3
    while proc.exists():assert time.monotonic()<limit;time.sleep(.01)
   r.put(lib,red);assert r.do('node',a).returncode==1
  else:r.stop()
  gate.touch();d=r.h/'bin';d.mkdir();git=d/'git';git.write_text('''#!/bin/sh
case " $* " in *" '''+cut+''' "*) if test -e "$HOME/hold"; then touch "$HOME/held"; while test -e "$HOME/hold"; do sleep .01; done; fi;; esac
exec /usr/bin/git "$@"
''');git.chmod(0o700)
  start=sp.Popen([*BINS[side],'start'],env=dict(r.e,PATH=str(d)+':'+r.e['PATH']),cwd=r.r,stdout=sp.PIPE,stderr=sp.PIPE,text=True);limit=time.monotonic()+10
  while not held.exists():assert time.monotonic()<limit and start.poll()==None,('no gate',start.poll());time.sleep(.01)
  show(r,name,'comparison');gate.unlink(missing_ok=True);start.communicate(timeout=10);assert start.returncode==0
  p=r.sq('status',a,'--wait','12000','--json');print('settled',side,name,p.returncode,validate(r,p)['result']);assert p.returncode==int(kill)
 finally:
  gate.unlink(missing_ok=True)
  if start and start.poll()==None:start.communicate(timeout=8)
  r.stop()
def busy(tag):
 r=init('head','b'+str(tag));relay=Relay(r,'once' if tag=='once' else [tag],None)
 try:
  if tag=='once':
   p=r.sq('status',lib,'--json',via=True);v=validate(r,p);print('one incomplete',p.returncode,v.get('result'),v.get('complete'),relay.events);assert p.returncode==0 and v['complete'] and relay.events.count('>14')>=4
  else:
   for wait in [False,True]:show(r,'busy'+str(tag),'results' if tag==14 else 'listing',True,wait)
   if tag==14:show(r,'busyReader','readers',True,False,True)
 finally:relay.stop();r.stop()
errors=[]
for cut in ['rev-parse','ls-files']:
 try:startup('head',True,cut)
 except Exception:traceback.print_exc();errors.append(cut)
for tag in [7,4,14,'once']:
 try:busy(tag)
 except Exception:traceback.print_exc();errors.append(tag)
results={side:exits(side) for side in ['base','head','stable']}
print('exit deltas',[k for k in results['base'][0] if len(set(results[s][0][k][0] for s in results))!=1]);print('shape delta',[k for k in results['base'][1] if results['base'][1][k]!=results['head'][1].get(k)])
for seed in [132,1264]:
 base=readers('base',seed);head=readers('head',seed);print('reader delta',seed,[k for k in base if base[k]!=head[k]])
print('errors',errors);assert not errors
