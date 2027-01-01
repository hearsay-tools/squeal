import sys, pathlib, re,collections,os
out=pathlib.Path(os.environ['TMPDIR'])/'raw'
def get(b):
 lines=(out/b).read_text().splitlines(); first={}
 for l in lines:
  if 'LINE ' in l:
   k,_,v=l.split('LINE ',1)[1].partition(' '); first[k]=v
 print(b,len(first),collections.Counter(k.split('/')[-1] for k in first), 'fail',sum('PASS -> FAIL' in v for v in first.values()),'pass',sum('FAIL -> PASS' in v for v in first.values()), 'not confirmed',sum('not confirmed' in v for v in first.values()))
 print('seam reached',collections.Counter(l.split()[-2] for l in lines if 'TRACE ' in l and l.endswith('true')))
 return first
base,head,fault=map(get,['base','head','fault']); assert len(base)==432 and base.keys()==head.keys() and len(fault)==4
for b,o in [('fault',fault), ('head',head)]:
 diffs=[k for k in o if base[k]!=o[k]]
 print(b,'RAW DIFFERENCES',len(diffs));
 for k in diffs[:25]:
  a,z=base[k],o[k];i=next((i for i in range(min(len(a),len(z))) if a[i]!=z[i]),min(len(a),len(z))); print(k,'@',i,a[max(0,i-35):i+85],'vs',z[max(0,i-35):i+85])
 if b=='fault': assert any('not confirmed' in base[k] and 'is current' in o[k] for k in diffs)
