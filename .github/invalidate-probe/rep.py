import json,sys,re
for D in sys.argv[1:]:
    ev=[json.loads(l) for l in open(D+'/events')]; fr=[json.loads(l) for l in open(D+'/wire')]; T=ev[0]['at']
    print('=====',D,ev[0]['x']); out=[(e['at'],e['k']+' '+str(e['x'])[:330]) for e in ev]
    op={}
    for f in fr:
        if f['d'] in('open','closed'): out.append((f['at'],'HOST '+f['d']+' '+str(f['pid'])+' '+f['head'][:60])); continue
        m=re.search(r'"(?:id|i)":\s*(\d+)',f['head']); i=(f['pid'],m and m[1])
        if f['d']=='>':
            k=re.search(r'"(?:method|m)":\s*"(\w+)"',f['head']); op[i]=(f['at'],k and k[1],f['n'])
        elif i in op and re.search(r'"(?:result|r|error|e)":',f['head']):
            a,k,n=op.pop(i)
            if k not in('closure','affected') or f['end']-a>3: out.append((a,f"  {k} {f['end']-a:.2f} s, {n} bytes there, {f['n']} back {'ERR '+f['head'][:160] if re.search('"(e|error)":',f['head'][:45]) else ''}"))
    for (p,i),(a,k,n) in op.items(): out.append((a,f'  {k} NEVER ANSWERED {n} bytes'))
    for a,x in sorted(out,key=lambda z:z[0]): print(f'{a-T:7.1f} {x}')
    import os
    if os.path.exists(D+'/daemon.log'): print('\n'.join(l[:260] for l in open(D+'/daemon.log') if 'dropped' in l or 'did not' in l or 'invalidate' in l)[:3000])
