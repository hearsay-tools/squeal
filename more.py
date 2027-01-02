from scene import *
def fresh(n):
 stats=collections.defaultdict(list)
 for i in range(0,20,n):
  scenes=[Scene(v,n) for v in ['base','head']]
  for a in scenes:
   a.peers=[]
   for r in a.roots:
    s='s'+r.name;a.open(r,s);a.hook(r,s,'stop');a.peers.append(a.hook(r,s,'waiter','Stop'))
  for j in range(min(n,20-i)):
   for a in scenes:
    r=a.roots[j];s='s'+r.name;a.hook(r,s,'user-prompt-submit');assert a.peers[j].wait(4)==0
    t=triggered(a,r,s,'turn'+str(i+j),'stable');stats[a.v].append(t);a.hook(r,s,'stop');a.peers[j]=a.hook(r,s,'waiter','Stop')
  for a in scenes:
   for r,p in zip(a.roots,a.peers):a.hook(r,'s'+r.name,'user-prompt-submit');p.wait(4)
   a.stop()
 for v,rows in stats.items():
  good=[x for x in rows if x];print('FRESH',v,n,len(good),statistics.median(good) if good else None,rows)

def manual(a,r,s,label,method):
 a.hook(r,s,'user-prompt-submit')
 path=a.d/label;sock=socket.socket(socket.AF_UNIX);sock.bind(str(path));sock.listen(8);sock.settimeout(12)
 body=f"""import test from 'node:test';import net from 'node:net';
test('manual',async()=>{{let msg='';await new Promise((ok,fail)=>net.connect('{path}').on('data',b=>msg+=b).on('end',ok).on('error',fail));if(msg)throw Error(msg)}});"""
 (a.d/'next').write_text(body);(a.d/'next').replace(r/'x.test.mjs')
 first=sock.accept()[0];old='prior'+label
 if method=='retry':
  first.sendall(old.encode());first.close();second=sock.accept()[0];second.sendall(old.encode());second.close();time.sleep(.45)
  msg=a.hook(r,s,'post-tool-batch');print('PRIOR',a.v,label,old in msg,msg[:120]);assert old in msg
  print('RETRY',a.cli(r,'retry','x.test.mjs','--reason','environment').stdout[:110])
 else:
  first.close();time.sleep(.45);a.hook(r,s,'post-tool-batch');print('FORCED',a.cli(r,'run','--fast','--force').stdout[:110])
 peer=sock.accept()[0];a.hook(r,s,'post-tool-batch');st=a.hook(r,s,'stop');p=a.hook(r,s,'waiter','Stop',ms=9000);time.sleep(.60);state=turn(a,r,s);new='new'+label
 t=now();peer.sendall(new.encode());peer.close();rc=p.wait(12);ms=round(1000*(now()-t));err=p.stderr.read();out=p.stdout.read();after=a.hook(r,s,'post-tool-batch');sock.close();ok=rc==2 and new in err and not out and new not in after
 print('MANUAL',a.v,len(a.roots),method,label,rc,ms,'ok' if ok else 'MISS', '' if ok else (state,err[:280],st[:120],after[:200]));return ms if ok else None

def methods(n):
 scenes=[Scene(v,n) for v in ['base','head']]
 for a in scenes:
  a.peers=[]
  for r in a.roots:
   s='s'+r.name;a.open(r,s);a.hook(r,s,'stop');a.peers.append(a.hook(r,s,'waiter','Stop'))
 for method in ['retry','force']:
  counts=collections.defaultdict(list)
  for j in range(20):
   for a in scenes:
    i=j%n;r=a.roots[i];s='s'+r.name;a.hook(r,s,'user-prompt-submit');assert a.peers[i].wait(4)==0
    try:val=manual(a,r,s,method+str(j),method)
    except Exception:
     import traceback;traceback.print_exc();val=None
    counts[a.v].append(val);a.hook(r,s,'stop');a.peers[i]=a.hook(r,s,'waiter','Stop')
   if j>=1 and not any(any(vals) for vals in counts.values()):break
  for v,sample in counts.items():
   good=[x for x in sample if x];print('SUMMARY',v,n,method,len(good),statistics.median(good) if good else None,max(good,default=None),sample)
 for a in scenes:
  for r,p in zip(a.roots,a.peers):a.hook(r,'s'+r.name,'user-prompt-submit');p.wait(4)
  a.stop()
