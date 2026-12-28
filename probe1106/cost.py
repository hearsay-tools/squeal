import go,statistics
from go import *
for side in ('base','head'):
 go.BIN=str(Path(BIN).with_name(side))
 x=Fixture('5.0.3',['a.test.mjs']);times=[];starts=[]
 try:
  for n in range(1992):put(x.r/f'src/p{n//100}/v{n}.mjs',f'export default {n};')
  x.commit('2k');x.start();assert x.result(x.status(12000))=={'a.test.mjs':'pass'}
  def guests():return (x.h/'ssh.log').read_text().count(' runner-host ')
  processes=[guests()]
  for n in range(9):
   x.cli('stop');start=time.monotonic();x.start();status=time.monotonic();obs=x.result(x.status(12000));end=time.monotonic();assert obs=={'a.test.mjs':'pass'},obs
   processes.append(guests()-sum(processes))
   times.append(round((end-status)*1000,1));starts.append(round((end-start)*1000,1))
  print('GUESTS',side,processes,flush=True)
  print('COST',side,'statusMs',times,'median',statistics.median(times),'withStartMs',starts,'median',statistics.median(starts),flush=True)
 finally:x.close()
