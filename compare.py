import sys,json,collections
from pathlib import Path
for n in sys.argv[1:]:
 def rows(v):
  s=Path(f'{v}.{n}').read_text().splitlines();ks={};ran=collections.Counter();ok=False
  for l in s:
   if l.startswith('HUNT CLEAN'):ok=True
   if l.startswith('FINAL '):
    _,seed,t,f,k,out=l.split();ks[t,f]=(k,out)
   if l.startswith('RAN '):
    _,seed,t,files=l.split(maxsplit=3)
    for f in json.loads(files):ran[t,str(f)]+=1
  print(v,n,ok,'kept',s.count('HUNT KEPT'),'keys',len(ks),'ran',ran.total(),'pick',[(f,count)for f,count in ran.items()if 'pick' in f[1]],flush=True)
  assert ks and ran and ok
  return ks,ran
 a,r=rows('base');b,s=rows('head');print('DELTA',n,'keys/results',[(f,a.get(f),b.get(f))for f in set(a)|set(b) if a.get(f)!=b.get(f)],'runs base only',r-s,'head only',s-r,flush=True)
 def cold(v):return sorted(x for x in Path(f'{v}.{n}').read_text().splitlines() if x.startswith('COLD '))
 print('COLD DIFF',n,len(set(cold('head'))^set(cold('base'))))
