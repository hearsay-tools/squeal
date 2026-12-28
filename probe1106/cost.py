import go,statistics
from go import *
for side in ('squeal',):
 go.BIN=str(Path(BIN).with_name(side))
 x=Fixture('5.0.3',['a.test.mjs']);times=[];starts=[]
 try:
  for n in range(1992):put(x.r/f'src/p{n//100}/v{n}.mjs',f'export default {n};')
  x.commit('2k');x.start();assert x.result(x.status(12000))=={'a.test.mjs':'pass'}
  for n in range(9):
   x.cli('stop');put(Path('/tmp/sync-trace'),'');x.add(f'b{n}.test.mjs');x.commit('added');start=time.monotonic();x.start();status=time.monotonic();obs=x.result(x.status(12000));end=time.monotonic();assert set(obs.values())=={'pass'},obs
   a={k:int(t) for t,k in (l.split() for l in Path('/tmp/sync-trace').read_text().splitlines())};print('WINDOW',n,{k:t-a['begin'] for k,t in a.items()},flush=True)
   times.append(round((end-status)*1000,1));starts.append(round((end-start)*1000,1))
  print('COST',side,'statusMs',times,'median',statistics.median(times),'withStartMs',starts,'median',statistics.median(starts),flush=True)
 finally:x.close()
