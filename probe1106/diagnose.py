import go,threading
from go import *
def diag(n):
 if CASE=='stable':go.BIN='/tmp/stable-cli'
 if CASE=='upgrade':go.BIN=str(Path(BIN).with_name('old'))
 x=Fixture('5.0.3',['a.test.mjs']);action=['add','edit','delete'][n%3];delay=[160,320][n//3];warm={}
 try:
  if action=='delete':put(x.r/'data/bad.mjs','bad');x.commit('bad')
  setup=x.r/'setup.mjs'; setupcode=setup.read_text()+"globalThis.seenNames=names;globalThis.observedAt=Date.now();"
  def reader():
   x.add('b.test.mjs');put(setup,setupcode)
   body=x.r/'b.test.mjs';put(body,body.read_text().replace(json.dumps('b.test.mjs')+','+json.dumps(str(x.mark)),"JSON.stringify({file:'b.test.mjs',observedAt:globalThis.observedAt,names:globalThis.seenNames,bad:globalThis.bad}),"+json.dumps(str(x.mark))))
   x.commit('reader')
  if CASE in ('restart','fresh','upgrade'):reader()
  if CASE!='fresh':
   x.start();warm=x.result(x.status(12000,['a.test.mjs']));x.cli('stop')
  if CASE=='upgrade':go.BIN=BIN
  if CASE in ('original','stable'):reader()
  x.start();target=x.r/('data/seed.mjs' if action=='edit' else 'data/bad.mjs');marks=[]
  def change():
   time.sleep(delay/1000);marks.append(time.time_ns()//1000000)
   if action=='delete':target.unlink()
   else:put(target,'bad')
  w=threading.Thread(target=change);w.start();x.status(350,['b.test.mjs']);w.join();obs=x.result(x.status(12000));records=x.records();oracle=x.plain();db=x.db();extra={}
  def guest():return [(p.name,p.read_text()) for p in (x.h/'there').rglob('data/*.mjs') if 'node_modules' not in p.parts]
  extra['guest']=guest()
  if obs!=oracle:
   x.cli('run','--fast','--force','--wait=5000');extra['force']=x.result(x.status());extra['guestForced']=guest()
   if n<3:
    put(target,'bad again');extra['edit']=x.result(x.status(12000));extra['guestEdited']=guest();x.cli('run','--fast','--force','--wait=5000');extra['editForced']=x.result(x.status())
   else:
    x.cli('stop');x.start();extra['restart']=x.result(x.status(12000));extra['sameKeys']=db['keys']==x.db()['keys'];x.cli('run','--fast','--force','--wait=5000');extra['restartForced']=x.result(x.status());extra['guestRestart']=guest()
  emit(round=n,action=action,marks=marks,records=records,delay=delay,warm=warm,obs=obs,oracle=oracle,extra=extra)
 finally:x.close()
for n in [0,1,2,3]:run(n,diag)
