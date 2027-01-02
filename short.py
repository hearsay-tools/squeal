from scene import *
def seen(a,s):
 with sqlite3.connect(a.db) as c:return c.execute('SELECT last_seen_at FROM consumers WHERE session_id=?',(s,)).fetchone()[0]
scenes=[Scene(v,1) for v in ['base','head']];waiters=[]
for i,(kind,timeout) in enumerate([('idle',1800),('turn',1800),('turn',5600),('idle',12000)]):
 for a in scenes:
  r=a.roots[0];s='session'+str(i);a.open(r,s);a.hook(r,s,'user-prompt-submit')
  if kind=='idle':a.hook(r,s,'stop')
  start=seen(a,s);phase=turn(a,r,s);began=now();child=a.hook(r,s,'waiter','Stop' if kind=='idle' else 'UserPromptSubmit',ms=timeout)
  def until(proc,t):
   code=proc.wait(75);return code,round((now()-t)*1000),proc.stdout.read()[:180],proc.stderr.read()[:180]
  pool=concurrent.futures.ThreadPoolExecutor(1);f=pool.submit(until,child,began);waiters.append((a,s,kind,timeout,phase,start,began,f,pool))
for a,s,kind,timeout,phase,start,began,f,pool in waiters:
 time.sleep(max(0,began+timeout/1000+2.35-now()))
 print('CHECK',a.v,kind,timeout,'at',round(1000*(now()-began)),'finished',f.done(),'seen_delta',seen(a,s)-start,phase)
for a,s,kind,timeout,phase,start,began,f,pool in waiters:
 output=f.result();print('SHORT',a.v,kind,timeout,'seen_delta',seen(a,s)-start,'reply',output);pool.shutdown()
for a in scenes:a.stop()
