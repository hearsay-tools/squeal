import go,threading,collections
from go import *
def recover(n):
 go.BIN=str(Path(BIN).with_name('old'))
 x=Fixture('5.0.3',['a.test.mjs']);db=x.r/'.git/squeal/store.sqlite'
 def read():
  with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
   return (c.execute("select count(*) from meta where key='dev.upgrade.032-1108'").fetchone()[0], c.execute("select count(*) from results").fetchone()[0], c.execute("select validity,count(*) from known_states group by 1").fetchall(),c.execute("select count(*) from transitions").fetchone()[0])
 try:
  x.start();assert x.result(x.status(12000))=={'a.test.mjs':'pass'};x.cli('stop')
  x.add('b.test.mjs');setup=x.r/'setup.mjs';put(setup,setup.read_text()+"globalThis.seenNames=names;");x.commit('reader');x.start()
  def change():
   time.sleep([.16,.32][n]);put(x.r/'data/bad.mjs','bad')
  worker=threading.Thread(target=change);worker.start();x.status(350,['b.test.mjs']);worker.join()
  old=x.result(x.status(12000));truth=x.plain();print('OLD',n,old,truth,read());assert old!=truth and set(old.values())=={'pass'}
  oldbin=go.BIN;go.BIN=BIN
  live=x.result(x.status());print('LIVE',n,live);assert 'pass' not in live.values()
  x.cmd(oldbin,'stop')
  prior=x.result(x.status());print('BEFORE',n,prior,read());assert 'pass' not in prior.values()
  stat=json.loads(x.cli('status','--json').stdout); print('PLAIN',n,stat.get('reason'));assert stat.get('reason')=='unsynced'
  out=x.cli('export','--out',str(x.h/'results.gz'));print('EXPORT',n,out.returncode);assert out.returncode!=0 and 'upgrade' in out.stderr
  if n==0 and CASE=='kill':
   hold=Path('/tmp/hold1108');entered=Path('/tmp/entered1108');put(hold,'wait')
   proc=sp.Popen([BIN,'start'],cwd=x.r,env=x.env,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
   end=time.monotonic()+15
   while time.monotonic()<end and not entered.exists():time.sleep(.02)
   assert entered.exists()
   initial=read();assert initial[0]==0
   mid=x.result(x.status());print('MID',n,mid,read());assert 'pass' not in mid.values()
   start=time.monotonic()
   hook=sp.run([BIN,'hook','claude-code','session-start'],cwd=x.r,env=x.env,input=json.dumps(dict(cwd=str(x.r),session_id='s',hook_event_name='SessionStart',source='startup')),capture_output=True,text=True,timeout=6)
   elapsed=time.monotonic()-start
   print('HOOK',n,elapsed,hook.returncode, 'starting' in hook.stdout, 'current' in hook.stdout);assert hook.returncode==0 and 'current' not in hook.stdout
   hold.unlink();proc.wait(timeout=15);print('KILL',n,read());assert initial==read()
  x.start();print('START',n,read());assert read()[0]==1
  snap=x.result(x.status());print('FIRST',n,snap,read());assert 'pass' not in snap.values()
  new=x.result(x.status(18000));print('NEW',n,new,read());assert new==truth
  time.sleep(2);x.cli('stop');after=read();count=len(x.records())
  if n==1:
   go.BIN='/tmp/stable-cli';x.start();x.cli('stop');print('STABLE',n,read());go.BIN=BIN
  x.start();again=x.result(x.status(12000));print('AGAIN',n,again,read(),len(x.records())-count);assert again==truth and read()[0]==1 and read()[3]==after[3]
 finally:x.close()
for n in [0,1]:recover(n)


def local(configured):
 go.BIN=str(Path(BIN).with_name('old'))
 x=Fixture('5.0.3',['a.test.mjs']);pool=x.h/'.config/squeal/pools.json';data=pool.read_text();pool.unlink()
 try:
  x.start();assert x.result(x.status(12000))=={'a.test.mjs':'pass'};x.cli('stop');before=x.db()['results'];count=len(x.records())
  if configured:put(pool,data)
  go.BIN=BIN
  x.start();assert x.result(x.status(12000))=={'a.test.mjs':'pass'};x.cli('stop');after=x.db()['results']
  print('LOCAL',configured,len(x.records())-count,before==after);assert (before!=after)==configured
  if not configured:
   put(pool,data);x.start();print('LATER',x.db()['results']==after);assert x.db()['results']==after
 finally:x.close()
for configured in [True,False]:local(configured)
