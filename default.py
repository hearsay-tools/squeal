from scene import *
def seen(a,s):
 with sqlite3.connect(a.db) as c:return c.execute('SELECT last_seen_at,last_delivered_at FROM consumers WHERE session_id=?',(s,)).fetchone()
def report(a,s,child,began):
 code=child.wait(3650);ms=round(1000*(now()-began));print('EXIT',a.v,s,ms,code,child.stdout.read()[:110],child.stderr.read()[:160],seen(a,s));return ms
scenes=[Scene(v,1) for v in ['base','head']];waiters=[];pool=concurrent.futures.ThreadPoolExecutor(4)
for a in scenes:
 a.env.pop('SQUEAL_WAITER_TIMEOUT_MS');r=a.roots[0]
 for s in ['idle','turn']:
  a.open(r,s);a.hook(r,s,'user-prompt-submit')
  if s=='idle':a.hook(r,s,'stop')
  initial=seen(a,s);phase=turn(a,r,s);began=now();child=a.hook(r,s,'waiter','Stop' if s=='idle' else 'UserPromptSubmit');print('INITIAL',a.v,s,initial,phase)
  future=pool.submit(report,a,s,child,began);waiters.append((a,s,initial,began,future))
for interval in [2,60,600,1800,3500,3545,3570,3620]:
 time.sleep(max(0,began+interval-now()))
 for a,s,initial,t,future in waiters:
  print('AT',interval,a.v,s,'exited',future.done(),'initial',initial,'stored',seen(a,s))
for a,s,initial,t,future in waiters:print('DEFAULT',a.v,s,future.result(),initial,seen(a,s))
pool.shutdown()
for a in scenes:call([exe[a.v],'stop'],a.roots[0],a.env,check=False)
