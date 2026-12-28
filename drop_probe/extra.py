import json,os,shutil,sqlite3,subprocess as sp,sys,time,traceback
from pathlib import Path
# fixture import must not run the driver
sys.argv=['extra','library']
from run import F,HEAD,OLD,STABLE,emit,seed,put

def back(n,which):
 x=F()
 try:
  proven=seed(x);x.stop();x.bin=HEAD;x.start();x.await_values();x.stop();first=x.db()
  x.bin=STABLE if which=='stable' else OLD;x.start();s=x.await_values();x.stop();middle=x.db()
  x.bin=HEAD;x.start();final=x.await_values();end=x.db()
  emit(event='back-result',round=n,via=which,provenSeed=proven,first=first,middle=middle,final=end,values=x.values(final),plain=x.oracle(),noSecondDrop=middle['results']==end['results'])
 finally:x.stop()

def performance():
 x=F(False)
 try:
  x.start();x.run();x.await_values();x.stop();p=x.r/'.git/squeal/store.sqlite'
  with sqlite3.connect(p) as db:
   db.execute("delete from meta where key='dev.upgrade.032-1108'")
   # Valid local witnesses, with no remote hint, force a full witness scan.
   sample=db.execute("select value from meta where key glob 'dev.results.*' limit 1").fetchone()[0]
   db.executemany('insert or replace into meta(key,value) values (?,?)',[(f'dev.results.["orphan","app","file{i}"]',sample) for i in range(46000)])
   db.commit()
  x.bin=HEAD;times=[]
  for i in range(5):
   t=time.monotonic();s=x.status();times.append(round(1000*(time.monotonic()-t),2))
  start=time.monotonic();r=x.start();elapsed=1000*(time.monotonic()-start)
  emit(event='performance',witnesses=46000,statusMs=times,startMs=round(elapsed,2),startRc=r.returncode,db=x.db())
 finally:x.stop()

def lost():
 x=F()
 try:
  for name in ['red.test.mjs','test_red.py']:(x.r/name).unlink()
  x.paths=['a.test.mjs','right.test.mjs','test_right.py'];x.commit('all-pass remote fixture')
  pool=x.h/'.config/squeal/pools.json';settings=json.loads(pool.read_text());settings['pools']['box']['environmentMode']='match-local';put(pool,json.dumps(settings))
  proven=seed(x);x.stop();pool.unlink()
  config=x.r/'vitest.config.mjs';prior=config.read_text();put(config,prior+'\n// later local branch\n')
  x.start();x.run();local=x.await_values();x.stop();before=x.db()
  with sqlite3.connect(x.r/'.git/squeal/store.sqlite') as db:
   traces=db.execute("select key,value from meta where key glob 'remote-machine:*' or key='failed-run-remotes' or key glob 'dev.results.*'").fetchall()
  x.bin=HEAD;x.start();x.await_values();marked=x.db();put(config,prior);after=x.await_values();oracle=x.oracle()
  emit(event='lost-scope',provenSeed=proven,local=x.values(local),before=before,traces=traces,marked=marked,after=x.values(after),plain=oracle,db=x.db())
 finally:x.stop()

case=os.environ.get('DROP_EXTRA','C-stable')
if case.startswith('C-'):
 for n in range(10):
  try:back(n,case[2:])
  except Exception as e:emit(event='invalid',round=n,case=case,why=str(e));traceback.print_exc()
elif case=='P':performance()
elif case=='lost':lost()
elif case=='seed':
 x=F()
 try:seed(x)
 finally:x.stop()
