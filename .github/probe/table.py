import json,sys,statistics as st,collections
d=collections.defaultdict(list);o=collections.defaultdict(list)
for f in sys.argv[1:]:
  for l in open(f):
    r=json.loads(l)
    if 'ask' not in r: continue
    k=(r['project'],r['scene'],r['ask']); d[k,r['arm']].append(r)
arms=['stable','base','repair','repair-hold','m1413','m1413-hold']
print('project | scene | ask | '+' | '.join(f'{a}: answer after start s (exits, claims)' for a in arms)+' | lists open s: '+' || '.join(arms[1:]))
for k in sorted({k for k,_ in d}):
  row=[]
  for a in arms:
    v=d.get((k,a),[])
    if not v: row.append('-');continue
    t=[x['answer']/1000 for x in v]
    row.append(f"{st.median(t):.2f} ({min(t):.2f}-{max(t):.2f}, n={len(t)}) exit {sorted(set(x['exit'] for x in v if x['exit'] is not None))} claims {sum(bool(x.get('claims')) for x in v)}")
  op=['/'.join(f"{x['open']['sec']:.1f} ({', '.join(x['lists'])})" for x in d.get((k,a),[]) if x.get('open')) for a in arms[1:]]
  print(' | '.join([*k,*row,' || '.join(op)]))
