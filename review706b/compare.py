import collections, os, pathlib
out=pathlib.Path(os.environ['TMPDIR'])/'raw'
def get(b):
 lines=(out/b).read_text().splitlines(); first={}; controls={}
 for l in lines:
  if 'SAID ' in l:
   k,_,v=l.split('SAID ',1)[1].partition(' '); assert k not in first,k; first[k]=v
  if 'CONTROL ' in l:
   k,_,v=l.split('CONTROL ',1)[1].partition(' '); assert k not in controls,k; controls[k]=v
 print(b,len(first),collections.Counter(k.split('/')[-1] for k in first), collections.Counter(v.split()[0] for v in first.values()))
 print('starts',collections.Counter(k.split('/')[3] for k in first if k.endswith('/start')))
 for word in ('PASS -> FAIL','FAIL -> PASS','r=true'):
  print(word,sum(v.count(word) for v in first.values()),collections.Counter(k.split('/')[3] for k,v in first.items() if word in v))
 print('peer',collections.Counter(l.split()[-1] for l in lines if 'PUBLISH ' in l))
 print('at stop',collections.Counter(l.split()[-1] for l in lines if 'ATSTOP ' in l))
 print('left',collections.Counter(l.split()[-2] for l in lines if 'LEFT ' in l))
 for k,v in controls.items(): print(k,v)
 return first,controls
base,a=get('base');head,b=get('head')
assert list(base)==list(head) and len({k.rsplit('/',2)[0].split('/')[0] for k in base})==24
assert len(a)==6 and a.keys()==b.keys()
for k,v in a.items():
 assert v.split('warm=')[1].split(' cold=')[0]==v.split(' cold=')[1],k
 assert b[k].split(' cold=')[1]==v.split(' cold=')[1],k
 assert (v!=b[k])==k.startswith('planted/'),k
print('CONTROL CAUGHT both directions')
diffs=[k for k in head if base[k]!=head[k]]
print('FULL DIFFS',len(diffs))
for k in diffs[:25]:
 x,z=base[k],head[k]; i=next((i for i in range(min(len(x),len(z))) if x[i]!=z[i]),min(len(x),len(z))); print(k,'@',i,x[max(0,i-35):i+100],'vs',z[max(0,i-35):i+100])
assert not diffs
