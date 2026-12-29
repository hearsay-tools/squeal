import sys, pathlib, collections
p=pathlib.Path(sys.argv[1]); a=p.joinpath('base.tsv').read_text().splitlines(); b=p.joinpath('head.tsv').read_text().splitlines()
assert len(a)==len(b)==60000,(len(a),len(b))
counts=collections.Counter(); examples={}
for x,y in zip(a,b):
    xx,yy=x.split('\t'),y.split('\t'); assert xx[:4]==yy[:4]
    for i,name in [(4,'normalized'),(5,'keys'),(6,'trust'),(7,'binding')]:
        if xx[i]!=yy[i]:
            counts[name]+=1
            if name not in examples:
                examples[name]=(x,y)
print('SERIES=1000 STEPS=60000',dict(counts))
for name,(x,y) in examples.items():
    print('FIRST',name,'BASE',x,'HEAD',y,sep='\n')
for side in ('base','head'):
    lines=p.joinpath(side+'.tsv').read_text().splitlines()
    # counts in each series are cumulative trigger counts.
    sums=collections.Counter()
    import re
    for line in lines[59::60]:
        for name,n in re.findall(r'Text\("(\w+)"\), Integer\((\d+)\)',line.split('\t')[8]): sums[name]+=int(n)
    print('ROWS',side,dict(sums))
