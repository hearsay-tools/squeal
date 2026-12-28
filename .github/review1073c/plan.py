"""The jobs of one mode, as a GitHub matrix. pilot: 2 rounds. full: 20 rounds for each cell of B and W."""
import json,sys
mode=sys.argv[1];J=[]
def add(name,cmd,**env): J.append(dict(name=name,cmd=cmd,env=' '.join(f'-e {k}={v}' for k,v in env.items())))
if mode=='pilot':
    add('A','a.py 2',PAR=4)
    for i in range(6): add(f'B-head-{i}','b.py 2 head all',PART=f'{i}/6',PAR=4)
    add('B-base','b.py 2 base file/held/here/look,ignored/later/here/look,file/restart/here/look',PAR=3)
    for i in range(2): add(f'W-head-{i}','w.py 2 head all',PART=f'{i}/2',PAR=4)
    add('W-base','w.py 1 base second/nothing/before,l2r/nothing,r2l/nothing,second/ignored/before',PAR=4)
    for c in('plain','new','fixed'): add(f'C-{c}',f'c.py 1 2000 {c}')
    add('D','d.py 2',PAR=3)
elif mode=='full':
    for i in range(5): add(f'A-{i}','a.py 2',PAR=4)
    for v in('4.1.10','5.0.3'):
        for i in range(20): add(f'B-{v}-{i}','b.py 20 head all',PART=f'{i}/20',PAR=4,VITEST_V=v)
        for i in range(7): add(f'W-{v}-{i}','w.py 20 head all',PART=f'{i}/7',PAR=4,VITEST_V=v)
    for i in range(3):
        for c in('plain','new','fixed'): add(f'C-{c}-{i}',f'c.py 2 2000 {c}')
    for i in range(2): add(f'D-{i}','d.py 5',PAR=3)
elif mode=='stop':
    # "run cancelled: squeal stop" came on 4-core machines only: base and head in turn in one job
    for i in range(12): add(f'S-{i}','s.py 12 base,head '+('parentlink' if i%2 else 'parentlink,link'),PAR=4)
elif mode=='stop2':
    # the cell in which it was seen, base and head on machines of the same kind, four rows side by side as then
    for i in range(10):
        for x in ('head','base'): add(f'T-{x}-{i}',f'b.py 20 {x} parentlink/held/here/look,link/held/here/look,parentlink/later/here/look,moved/held/here/look',PAR=4)
else: raise SystemExit(f'no mode {mode}')
print(json.dumps(dict(include=J)))
