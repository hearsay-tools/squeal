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
  x.cli('stop');go.BIN=BIN
  prior=x.result(x.status());print('BEFORE',n,prior,read());assert 'pass' not in prior.values()
  x.start();print('START',n,read());assert read()[0]==1
  snap=x.result(x.status());print('FIRST',n,snap,read());assert 'pass' not in snap.values()
  new=x.result(x.status(18000));print('NEW',n,new,read());assert new==truth
  time.sleep(2);x.cli('stop');after=read();count=len(x.records())
  if n==1:
   go.BIN='/tmp/stable-cli';x.start();x.cli('stop');print('STABLE',n,read());go.BIN=BIN
  x.start();again=x.result(x.status(12000));print('AGAIN',n,again,read(),len(x.records())-count);assert again==truth and read()[0]==1 and read()[3]==after[3]
 finally:x.close()
for n in [0,1]:recover(n)
