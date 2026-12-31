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
   # Only this fixture's binary and private HOME.
   matches=[]
   for e in P('/proc').glob('[0-9]*/exe'):
    try:
     if e.resolve()==BINS[side][0] and b'HOME='+bytes(r.h) in (e.parent/'environ').read_bytes().split(b'\x00'):matches.append(e)
    except OSError:pass
   assert len(matches)==1,len(matches);os.kill(int(matches[0].parent.name),9);limit=time.monotonic()+3
   while matches[0].exists():assert time.monotonic()<limit;time.sleep(.01)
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
counts=Counter();examples={};lock=th.Lock()
def trial(params):
 side,k,mode,cut,i=params;r=Repo('r'+str(i),side);relay=None
 try:
  r.lane(k);target=b if k=='failure' else a;paths=[target] if k=='failure' else [lib] if mode==1 else [a,lib];relay=Relay(r,k,cut)
  gate=r.h/'hold-testFiles';(r.h/'armed').unlink();release=th.Timer(1.15 if k=='clean' else .22 if k!='failure' else .48,lambda:gate.unlink(missing_ok=True));release.start()
  if cut==0:relay.fire('before')
  cmds=[['status',*paths],['status',*paths,'--json'],['status',*paths,'--json','--wait','1000'],['why','[app] '+target+' > works','--json']]
  order=[mode]+[n for n in [3,1,0,2] if n!=mode];answers=[]
  for n in order:
   p=r.sq(*cmds[n],via=(n==mode));held=gate.exists();sel=validate(r,p) if n in [1,2] else {};why=parse(p) if n==3 else {}
   if n==mode:
    relay.stop()
    if relay.fired is None:relay.fire('after' if cut==11 else 'miss')
   answers.append((n,p,sel,held,why))
  assert relay.events,('relay empty',out(answers[0][1]),str(relay.up))
  release.join();bad=set();want={target}
  if k=='new':want.add(new)
  for name in sorted(want):
   if r.do('node',name).returncode:bad.add(name)
  assert (k=='clean')==(not bad),('oracle',k,bad)
  if k=='named':assert r.seed['result']=='pass' and a in bad
  local=Counter();samples={};trace=' '.join(relay.events[:14]);cutname=str(cut)+':'+relay.fired
  local[('trial',side,k)]+=1;local[('cut',side,cutname)]+=1
  if k=='named':local[('planted-caught',side)]+=int(r.seed['result']=='pass' and bool(bad))
  for m,p,sel,held,why in answers:
   phase='after-return' if m==mode and relay.fired in ['miss','after'] and k not in ['failure','clean'] else 'overlap' if m==mode and cut>0 and relay.fired not in ['>7','<7','>4'] and k not in ['failure','clean'] else 'fixed'
   if m==3:
    local[('whyByKind',side,k,(why.get('knownState') or {}).get('validity'),(why.get('knownState') or {}).get('outcome'),held)]+=1
    local[('why',side,p.returncode,(why.get('knownState') or {}).get('validity'),(why.get('knownState') or {}).get('outcome'),bool(bad))]+=1
    if k=='failure':samples[('whyFailure',side,held)]=js(why.get('knownState'))[:530]
    continue
   if m in [1,2]:assert sel,('json',out(p))
   if sel.get('waitsFor'):local[('waitsFor',side,sel['waitsFor']['what'])]+=1
   local[('code',side,m,p.returncode)]+=1
   if held:local[('gated',side,k,p.returncode)]+=1
   if sel.get('complete'):local[('complete',side,k,p.returncode)]+=1
   if k=='failure':local[('failure',side,held,m,p.returncode)]+=1
   if k=='failure' and held and m in [1,2]:samples[('failure',side,m)]=js(sel)[:710]
   wrong=(p.returncode==0 and bad) or (sel.get('complete') and {f['path'] for f in sel['testFiles']}!=want)
   old=[f['path'] for f in sel.get('testFiles',[]) if f['state']=='current' and f.get('verdict')=='pass' and f['path'] in bad]
   for what,yes in [('bad-verdict-or-set',wrong),('old-stored',old)]:
    if yes:
     key=(what,side,k,phase,m);local[key]+=1;samples[key]=[cutname,trace,held,p.returncode,js(sel)[:680] if sel else p.stdout[-410:]]
   if m==mode:local[('primary',side,k,cutname,p.returncode,held)]+=1
   if k=='clean':samples[('clean',side,m)]=[held,trace,out(p)]
   if m!=mode and p.returncode==0 and bad:print('after-change pass!',side,k,m,cutname,trace,out(p),flush=True)
   if m==mode and k!='clean' and cut<4 and p.returncode==0 and bad:print('before-refresh pass!',side,k,m,cutname,trace,out(p),flush=True)
  with lock:
   counts.update(local)
   for key,msg in samples.items():
    if key not in examples:print('sample',key,msg,flush=True);examples[key]=msg
 except Exception as x:
  with lock:
   key=('EXCEPTION',side,k);counts[key]+=1
   if counts[key]<2:print(key,str(x)[:1300],traceback.format_exc()[-800:],flush=True)
 finally:
  if relay:relay.stop()
  try:r.stop()
  except Exception as x:print('stop',str(x)[:200])
def exits(side):
 r=Repo('exit-'+side,side);r.put(config,js(r.config()));r.put(lib,green);r.put(a,"import test from 'node:test';import './lib.mjs';test('works',()=>{});");r.put(b,"import test from 'node:test';test('broken',()=>{throw Error('oops')});");r.commit();results={};shapes={}
 def check(name,*args):
  p=r.sq('status',*args,'--json');s=validate(r,p);results[name]=(p.returncode,s.get('result'),s.get('reason'),s.get('complete'))
  if s:shapes[name]=shape(s)
  if p.returncode==2:print('usage',side,out(p))
 try:
  print('version',side,out(r.sq('--version')));check('absent',a);r.start();check('start',a,'--wait','15000');check('failwait',b,'--wait','15000');check('okwait',a,'--wait','1000');check('file',a);check('source',lib);check('missing','absent.mjs');check('fail',b);check('mixed',a,b);check('partial',a,'absent.mjs');check('folder','.');check('usage','--check','x',lib);check('nothing');r.stop();check('stopped',a)
 finally:print('exits',side,results,flush=True)
 return results,shapes

def readers(side,seed):
 rng=random.Random(seed);r=Repo('reader-'+side+str(seed),side);r.put('package.json','{"type":"module"}');r.put(config,js({'coverage':{'enabled':False},'complexity':{'enabled':False}}));(r.r/'node_modules/vitest').symlink_to(W/'node_modules/vitest',target_is_directory=True)
 r.put('vitest.config.mjs',"""import {fileURLToPath} from 'node:url'; const at=(name)=>fileURLToPath(new URL(`./${name}.mjs`,import.meta.url)); export default {test:{cache:false,projects:['left','right'].map(name=>({resolve:{alias:{'#who':at(name)}},test:{name,include:['*.test.mjs'],isolate:false,maxWorkers:1}}))}};""")
 names=['left.mjs','right.mjs','Foo.mjs','foo.mjs','é.mjs','日本.mjs','link.mjs','observed.txt']+[f's{n}.mjs' for n in range(32)]
 for n in names:
  if n=='link.mjs':(r.r/n).symlink_to('s0.mjs')
  else:r.put(n,'ok' if n.endswith('txt') else green)
 pool=names[2:7]+names[8:];rng.shuffle(pool)
 for i in range(9):
  files=pool[i::9]+rng.sample(pool,3);r.put(f'{i}.test.mjs',"import {test} from 'vitest';import fs from 'node:fs';import '#who';"+''.join(f'import "./{p}";' for p in files[::2])+"test('works',async()=>{"+''.join(f'await import("./{p}");' for p in files[1::2])+("fs.readFileSync('observed.txt')" if i in (0,3) else '')+'});')
 r.commit();allsets={}
 try:
  p=r.sq('warmup',timeout=90);print('readers warmup',side,seed,out(p),flush=True)
  for n in names+['all']:
   args=names if n=='all' else [n];p=r.sq('status','--json',*args);s=validate(r,p);assert s,out(p)
   allsets[n]=[s['complete'],s.get('result'),[(f['project'],f['path']) for f in s['testFiles']]]
 finally:r.stop()
 print('readers',side,seed,Counter((v[0],v[1]) for v in allsets.values()),'sizes',[(n,len(v[2])) for n,v in allsets.items()],'alias',allsets['left.mjs'][2][:2],allsets['right.mjs'][2][:2],flush=True);return allsets

def main():
 good=True
 kinds=['clean','named','import','config','new','delete','branch','ignored','failure']
 jobs=[(*p,i) for i,p in enumerate(itertools.product(['head','base'],kinds,[1],[0]))]
 jobs+=[(*p,i+len(jobs)) for i,p in enumerate(itertools.product(range(12),range(3),kinds,['head','base'])) for p in [(p[3],p[2],p[1],p[0])] if p[1]!='clean' and not(p[3]==0 and p[2]==1)]
 with ThreadPoolExecutor(5) as pool:
  for j in range(0,len(jobs),36):
   list(pool.map(trial,jobs[j:j+36]));print('done',j+len(jobs[j:j+36]),'successful',sum(v for k,v in counts.items() if k[0]=='trial'),flush=True)
   if j==0 and not any(k[0]=='trial' for k in counts):break
 for k,v in sorted(counts.items(),key=str):print('count',k,v)
 assert good and not any(k[0]=='EXCEPTION' for k in counts)
if __name__=='__main__':
 failed=[]
 for tag in [7,4,14,'once']:
  try:busy(tag)
  except Exception:traceback.print_exc();failed.append(str(tag))
 print('Busy issues',failed)
 main()
 assert not failed
