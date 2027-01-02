from more import *
n=int(sys.argv[1].split('-')[1]); rows=collections.defaultdict(list)
for i in range(0,20,n):
 scenes=[Scene(v,n) for v in ['base','head']]
 for a in scenes:
  a.peers=[]
  for r in a.roots:
   s='session'+r.name;a.open(r,s);a.hook(r,s,'stop');a.peers.append(a.hook(r,s,'waiter','Stop'))
 for j in range(min(n,20-i)):
  for a in scenes:
   r=a.roots[j];s='session'+r.name;a.hook(r,s,'user-prompt-submit');assert a.peers[j].wait(4)==0
   t=manual(a,r,s,'retry'+str(i+j),'retry');rows[a.v].append(t);a.hook(r,s,'stop');a.peers[j]=a.hook(r,s,'waiter','Stop')
 for a in scenes:
  for r,p in zip(a.roots,a.peers):a.hook(r,'session'+r.name,'user-prompt-submit');p.wait(4)
  a.stop()
for v,items in rows.items():
 assert len(items)==20 and all(t is not None for t in items),items
 print('RETRIED',v,n,len(items),statistics.median(items),max(items),items)
