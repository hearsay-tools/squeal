import sys,re,collections,ast,json,glob
for d in sys.argv[1:]:
    for f in sorted(glob.glob(d+'/*.probe')):
        n=collections.Counter(); l=0
        for line in open(f):
            if m:=re.match(r'ROWS (\S+) (\{.*\})',line):
                l+=1
                for k,v in ast.literal_eval(m[2]).items(): n[k]+=v
        print('PROBE',f,'listings',l,json.dumps(dict(n.most_common())))
