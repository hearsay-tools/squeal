from scene import *

def check(a,i,j,method):
 r=a.roots[i];s='session'+str(i);label=method+'_'+str(j)+'_unique'
 a.hook(r,s,'user-prompt-submit');prior=a.waiters[i];assert prior.wait(5)==0
 p=a.hook(r,s,'waiter','UserPromptSubmit',ms=20000)
 peer,sock=gate(a,r,label,method);time.sleep(.56)
 wchan=Path(f'/proc/{p.pid}/wchan').read_text(); t=now(); tool=''; stop=''
 if method=='interrupt':
  # User cuts off a turn, with no Stop. Next prompt should cancel the previous waiter.
  if j==0:time.sleep(6)
  t=now();a.hook(r,s,'user-prompt-submit');assert p.wait(4)==0 and not p.stderr.read()
  print('old waiter exited',a.v,round((now()-t)*1000))
  p=a.hook(r,s,'waiter','UserPromptSubmit',ms=20000);time.sleep(.52)
 if method=='replace':
  p.kill();assert p.wait(4)==-9
  p=a.hook(r,s,'waiter','Stop',ms=20000);time.sleep(.55)
 if method=='race':
  # Let the waiter and tool see the same saved result either side of Stop.
  stop=a.hook(r,s,'stop');t=now();peer.close();time.sleep([0,.05,.14,.21,.23,.24,.25,.26,.27,.39][j%10]);tool=a.hook(r,s,'post-tool-batch')
 elif method=='active':
  t=now();peer.close();time.sleep(.55 if j%5 else 1.15);tool=a.hook(r,s,'post-tool-batch');stop=a.hook(r,s,'stop')
 else:
  if method=='end':time.sleep([.01,.20,.43,4.49,4.68][j%5])
  stop=a.hook(r,s,'stop');t=now();peer.close()
 if label in tool+stop:time.sleep(.38)
 else:
  try:p.wait(4)
  except sp.TimeoutExpired:pass
 took=round((now()-t)*1000);running=p.poll() is None
 if running:
  extra=a.hook(r,s,'user-prompt-submit');p.wait(5)
 else:extra=''
 err=p.stderr.read();out=p.stdout.read();after=a.hook(r,s,'post-tool-batch');sock.close()
 told=[k for k,text in [('tool',tool),('stop',stop),('wait',err),('prompt',extra),('after',after)] if label in text]
 ok=len(told)==1 and told[0] in ('tool','stop','wait') and p.returncode==(2 if label in err else 0) and not out
 print('TURN',a.v,len(a.roots),label,wchan,p.returncode,took,told,'ok' if ok else 'MISS', '' if ok else (err[:240],tool[:200],stop[:200],after[:200]))
 a.hook(r,s,'stop');a.waiters[i]=a.hook(r,s,'waiter','Stop');return (took if ok else None,tuple(told))

def main(n):
 cases=[Scene(v,n) for v in ['base','head']]
 for a in cases:
  a.waiters=[]
  for i,r in enumerate(a.roots):
   s='session'+str(i);a.open(r,s);a.hook(r,s,'stop');a.waiters.append(a.hook(r,s,'waiter','Stop'))
 for method in ['active','race','end','interrupt','replace']:
  results=collections.defaultdict(list)
  for j in range(20):
   for a in cases:results[a.v].append(check(a,j%n,j,method))
  for version,rows in results.items():
   times=[t for t,k in rows if t];print('TURN_SUM',version,n,method,len(times),statistics.median(times) if times else None,max(times,default=None),collections.Counter(k for t,k in rows))
 for a in cases:
  for i,r in enumerate(a.roots):a.hook(r,'session'+str(i),'user-prompt-submit');assert a.waiters[i].wait(4)==0
  a.stop()
