import sys,os,time,json,subprocess as sp,threading
from pathlib import Path as P
d=P(sys.argv[1]); cmd=sys.argv[2]; log=(d/'wire').open('a',buffering=1)
def mark(x):log.write(f'{int(time.time()*1000)} {os.getpid()} {x}\n')
def gate(name):
 cfg=d/'gate'
 if not cfg.exists() or name!=cfg.read_text().strip():return
 try:(d/'held').touch(exist_ok=False)
 except FileExistsError:return
 expiry=time.monotonic()+(140 if (d/"longwait").exists() else 15)
 while not (d/'release').exists() and time.monotonic()<expiry:time.sleep(.01)
 if (d/'cut').exists():os._exit(1)
mark('open');gate('open');p=sp.Popen(['sh','-c',cmd],stdin=sp.PIPE,stdout=sp.PIPE)
requests={}
def pipe(src,dst,out):
 for b in src:
  try:
   m=json.loads(b.split(b' ',1)[1]);i=m.get('id');method=m.get('m','?')
   if out:requests[i]=method
   else:method='ans-'+requests.get(i,'?')
  except Exception:method='noise'
  mark(method);gate(method)
  if method=='write' and (d/'slow-send').exists() and (d/'wire').read_text().count(' delayed\n')<4:
   mark('delayed');time.sleep(10)
  dst.write(b);dst.flush()
 dst.close()
threading.Thread(target=pipe,args=(sys.stdin.buffer,p.stdin,True),daemon=True).start()
pipe(p.stdout,sys.stdout.buffer,False); os._exit(p.wait())
