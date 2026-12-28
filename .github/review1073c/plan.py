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
elif mode in('re','repilot'):
    # the re-review. base: before the change; old: 5b2c63ae83 with the wrong pass (the control: the window must show there); head: the commit in new-sha
    k=mode=='re';add('A','a.py 2 base head',PAR=4)
    for i in range(4 if k else 1):
        for x in('base','old','head'): add(f'Blip-{x}-{i}',f'b.py {20 if k else 2} {x} '+','.join(f'{f}/blip/guest/both' for f in('top','file','ignored','inignored')),PAR=4,VITEST_V='5.0.3')
    for i in range(8 if k else 1):
        add(f'Y-guest-{i}',f'y.py {4 if k else 1} guest base,old,head '+('126,131,136,141,146' if i%2 else '100,115,155,170,190'),PAR=4)
    for i,ms in enumerate(('60,100,150','220,400,600')): add(f'Y-here-{i}',f'y.py {3 if k else 1} here base,old,head {ms}',PAR=4,NAMES='x.mjs,src/x.mjs,g/deep/x.mjs')
    add('Y-known',f'y.py {4 if k else 1} guest,here base,old,head 125,140,155',PAR=4,KNOWN='old')
    for w in('here','guest'):
        add(f'P-{w}',f'p.py {4 if k else 1} {w} base,old,head 60,100,140,300',PAR=4);add(f'N-{w}',f'n.py {3 if k else 1} {w} base,old,head',PAR=4)
    if k:
        for i in range(20): add(f'B-{i}','b.py 20 head all',PART=f'{i}/20',PAR=4,VITEST_V='5.0.3')
        for i in range(7): add(f'W-{i}','w.py 20 head all',PART=f'{i}/7',PAR=4,VITEST_V='5.0.3')
elif mode=='race':
    # the name comes HERE between the edit and the guest's look, and stays (seen once: B-7 of run 52201877410)
    for side,forms in(('base','shadow foldernew new known'),('head','shadow shadowown foldernew new known'),('old','shadowown')):
        for fm in forms.split():
            for i in range(3): add(f'R-{side}-{fm}-{i}',f'rr.py {i} 480 guest {side} {fm}',LO='.15',HI='.6',GAP='.02')
    for side in('base','head'):
        for fm in('new','shadow'): add(f'R-here-{side}-{fm}',f'rr.py 9 300 here {side} {fm}',LO='.15',HI='.6',GAP='.02')
elif mode=='last':
    add('A','a.py 2 base head',PAR=4)
    for w in('here','guest'):
        for i in(1,2,3): add(f'Q-{w}-{i}',f'q.py 1 {w} base,head',PAR=4)
        add(f'Q4-{w}',f'q.py 1 {w} base,head',PAR=4,VITEST_V='4.1.10')
    add('Q-old','q.py 2 guest old same,src,readdir,readdirrec,glob,childcat,tmpown,tmpownls',PAR=4)
    for i in(1,2,3): add(f'O-{i}','q.py 2 guest base,old,head same,readdir,tmptop,inls',PAR=4,MS='1,20,60,100,131,141,160')
    for i in(1,2): add(f'Y-{i}','y.py 5 guest base,old,head 126,131,136,141,146',PAR=4)
    add('Y-here','y.py 2 here base,old,head 60,100,150,220',PAR=4,NAMES='x.mjs,src/x.mjs')
    for i in(1,2): add(f'E-{i}','e.py 1 base,old,head',PAR=4)
    for w in('here','guest'): add(f'N-{w}',f'n.py 2 {w} base,old,head',PAR=4)
else: raise SystemExit(f'no mode {mode}')
print(json.dumps(dict(include=J)))
