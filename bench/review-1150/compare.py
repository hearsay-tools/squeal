import json,pathlib,re
base=pathlib.Path('results/base');head=pathlib.Path('results/head')
a=lambda p:dict(re.findall(r'FINAL A seed=(\d+) sha=(\w+)',(p/'A.log').read_text()))
b,h=a(base),a(head)
assert len(b)==len(h)==1024,(len(b),len(h))
assert b==h,'final row sets differ'
print(json.dumps({'A_series':len(b),'A_final_sets':'identical'}))
for p in [base,head]:
 assert len(re.findall(r'FINAL C .+', (p/'C.log').read_text()))==3
 assert len(re.findall(r'FINAL DAY .+', (p/'C.log').read_text()))==1
 assert len(re.findall(r'FINAL B .+', (p/'B.log').read_text()))==1
 print(json.dumps({'side':p.name,'cost':re.findall(r'FINAL C .+', (p/'C.log').read_text()),'day':re.findall(r'FINAL DAY .+', (p/'C.log').read_text()),'B':re.findall(r'FINAL B .+', (p/'B.log').read_text())}))
