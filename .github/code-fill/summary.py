import re,collections,os
from pathlib import Path as P
from bisect import bisect_left
C=collections.Counter

def report(temp,cut,log):
    groups=C();calls=C();rows=C();keys=[];ticks=[];wc=0
    for line in (temp/'tx').read_text().splitlines():
        at,w,kind,*sql=line.split();at=int(at)/1e6
        if at>cut:break
        assert kind=='COMMIT',kind
        tags=[]
        for statement in sql:
            op,inv,n=statement.split(':');calls[op]+=int(inv);rows[op]+=int(n)
            if int(n):tags.append(op)
        group='+'.join(sorted(x for x in tags if 'meta' not in x)) or 'meta';groups[group]+=1;keys.append(group);ticks.append(at);wc=int(w)
    print('SQL',dict(sorted(rows.items())),'calls',dict(sorted(calls.items())),'commits',sum(groups.values()),'wchar',wc)
    wal=C();main=C();sync=C();db=False;ck=0;bad=0;walresets=0
    for line in log.open():
        if 'code.sqlite' not in line:continue
        m=re.search(r'(\d+\.\d+) (\w+)\(\d+<[^>]+/code.sqlite(-wal)?>,? *(.*)',line)
        if not m:continue
        at,op,walfile,rest=m.groups();at=float(at)
        if at>cut:continue
        if op in ('fdatasync','fsync'):sync[walfile or 'main']+=1
        if op!='pwrite64':continue
        match=re.search(r', (\d+), (\d+)\)\s+= (\d+)',rest)
        if not match:bad+=1;continue
        n,off,sz=map(int,match.groups());assert n==sz
        idx=bisect_left(ticks,at);group=keys[idx] if idx<len(keys) else 'after'
        if walfile:
            wal[group]+=n;db=False;walresets+=int(off==0)
        else:
            main[group]+=n;ck+=int(not db);db=True
    print('BYTES',sum(wal.values())+sum(main.values()),'WAL',sum(wal.values()),'main',sum(main.values()),'checkpoint batches',ck,'wal resets',walresets,'sync',dict(sync),'unparsed',bad)
    for key in sorted(set(groups)|set(wal)|set(main)):print('PHASE',key,'tx',groups[key],'wal',wal[key],'db',main[key])
    assert wal and rows['INSERT_INTO_files']>0 and not bad
