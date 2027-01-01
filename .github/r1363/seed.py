from extra import *
import random,concurrent.futures as cf
seed=1363267
stages=['open','write','setup','install','testFiles','run','ans-run']
actions=['nothing','edit','undo','cut','freeze','hang','stop','second','edit','undo']
def peer(x):
 b=x.d/'b';x.git('worktree','add','-qb','peer',str(b));x.roots.append(b);return b
def fresh(x,w):
 z=sp.run(['node','--test','b.test.mjs'],env=x.env,cwd=w,capture_output=True,timeout=10);assert z.returncode in [0,1];return ['pass','fail'][z.returncode]
def verdict(x,w):
 r=sp.run([x.bin,'status','--wait','18000','--json','b.test.mjs'],env=x.env,cwd=w,capture_output=True,text=True,timeout=23)
 sel=json.loads(r.stdout)['selection'];v=sel['result']
 if r.returncode not in (0,1) or not sel['complete']:raise AssertionError((r.returncode,sel))
 return v

def run(case):
 i,target,action,seed2=case;r=random.Random(seed2);x=Trial('head',True);d=x.d;server=None;start=ms();ans=[];times=[];info='';ok=True;left=[]
 try:
  if action=='freeze':server=LocalServer(x)
  if action=='second':b=peer(x)
  (d/'gate').write_text(target)
  if r.choice([True,False]):put(x.a/'b.test.mjs',x.body('before',True))
  x.start();wait(lambda:(d/'held').exists(),10);at=ms()
  if action=='edit':put(x.a/'b.test.mjs',x.body('edit','before' not in (x.a/'b.test.mjs').read_text()))
  if action=='undo':
   orig=(x.a/'b.test.mjs').read_text();put(x.a/'b.test.mjs',x.body('intermediate','before' not in orig));sleep(r.uniform(.05,.4));put(x.a/'b.test.mjs',orig)
  if action=='cut':(d/'cut').touch()
  if action=='freeze':server.freeze();sleep(r.uniform(.5,1.7));server.thaw()
  if action=='hang':sleep(r.uniform(1,3))
  if action=='stop':
   rc,msg=x.cli('stop');times.append(('stop',ms()-at));assert not rc and ms()-at<9500,(rc,msg)
  if action=='second':
   rc,msg=x.cli('start',root=b);assert not rc,msg;put(b/'b.test.mjs',x.body('other',True))
  sleep(r.uniform(.04,.27));(d/'release').touch()
  if action=='stop':x.start()
  if action=='cut':
   sleep(.65);put(x.a/'b.test.mjs',x.body('after-cut',r.choice([True,False])))
  if action in ('cut','stop','second'):sleep(1.3)
  else:sleep(1)
  if action=='cut':
   try:wait(lambda:x.find('body:after-cut') and x.current(at),42)
   except TimeoutError:info='no automatic answer in 42 s'
  for w in x.roots:
   stamp=ms();v=verdict(x,w);times.append(('status',ms()-stamp));expected=fresh(x,w);ans.append((v,expected));assert expected==v,('wrong result',w.name,v,expected)
  assert all(q in x.wire() for q in stages),('not all stages',x.wire())
  if 'package install runs' in str(x.summary()):raise AssertionError('step not cleared')
 except Exception as e:
  ok=False;info+=repr(e)[:720];log('ERROR',i,target,action,info,x.events(),x.wire()[-42:],x.state(),x.summary(),x.cli('status')[1][:620]);traceback.print_exc()
 finally:
  if server:server.thaw()
  try:
   (d/'release').touch();t=ms();x.stop();times.append(('stop-final',ms()-t));sleep(.5)
   if server:server.end()
   left=x.processes()
   if left:sleep(1);left=x.processes()
   if left:ok=False
  except Exception:ok=False;traceback.print_exc()
 log('SEED',i,target,action,ok,ans,'ms',ms()-start,times,'left',left,info[:100]);return ok
if __name__=='__main__':
 rng=random.Random(seed);cases=[(n,t,a,rng.randrange(10000000)) for n,(t,a) in enumerate((t,a) for t in stages for a in actions)];rng.shuffle(cases)
 with cf.ThreadPoolExecutor(max_workers=3) as pool:out=list(pool.map(run,cases))
 log('TOTAL',seed,sum(out),len(out),'bad',[c for c,v in zip(cases,out) if not v]);assert all(out)
