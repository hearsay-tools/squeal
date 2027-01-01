import re,sys,collections
for f in sys.argv[1:]:
    rows=[l.strip() for l in open(f,errors='replace') if l.startswith('ROW')]
    by=collections.OrderedDict()
    for l in rows:
        m=l.split()[1]; d=by.setdefault(m,collections.Counter()); d['n']+=1
        if 'PANIC' in l: d['panic']+=1; continue
        g=lambda k: re.search(k+r'=(\S*)',l).group(1)
        if g('asked')!='true': d['unasked']+=1; continue
        d['asked']+=1; d['first '+g('first')]+=1; n=int(g('looks')); d['looks']+=n; d['most']=max(d['most'],n)
        for k in('accept','end','last'):
            d['wrong '+k]+= '=[]' not in re.search(k+r'=\[.*?\]',l).group(0)
        d['errors']+= 'errors=[]' not in l
        for k in('none','some','stood','not'):
            x=re.search(' '+k+r'=(\d+)',l)
            if x: d[k]+=int(x.group(1))
    for m,d in by.items(): print('SUM',f.split('/')[-1],m,dict(d))
