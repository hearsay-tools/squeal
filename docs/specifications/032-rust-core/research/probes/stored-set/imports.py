"""imports.py PRODUCT SEED STEPS [ONSTART] : results of another clone (row 719) amid changes of state, clean-ups, forced runs and restarts.
Another clone runs 10 states and exports each. Here two worktrees go through these and other states; an export comes in before, right after or long after the change, or in the middle of a run.
After each step: does each result agree with a direct run, and is each failure and fix told once? At the end: nothing may run for 12 s. Exit 1 if not."""
from bed import *
import random
prod,seed,steps=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); mode=(sys.argv[4:] or ['lookup-then-run-missing'])[0]; R=random.Random(seed); N=3; root=f'{H}/r/imp-{prod}-{seed}-{os.getpid()}'
V=(-1,0,1,2); st=lambda:tuple(R.choice(V) for _ in range(N))
def put(b,w,s):
    for i,v in enumerate(s):  # the state is in each test too, so that no other state has its keys
        b.src(w,i,v); b.vt(w,i,f'// {s}\n'); b.nt(w,i,f'// {s}\n')
D=Bed(root+'-d',prod); d=D.make(N); D.cli(d,'start'); S=[]
while len(S)<10:
    s=st()
    if s in S: continue
    put(D,d,s); D.settle(d); f=f'{root}-e{len(S)}.gz'; r=D.cli(d,'export','--out',f)
    if r.returncode or not os.path.exists(f): D.log('EXPORT',s,r.returncode,(r.stdout+r.stderr)[:200]); continue
    S.append(s)
D.close(); left=list(range(10)); b=Bed(root,prod,mode); a=b.make(N); c=b.add('w1'); W=(a,c)
out=dict(prod=prod,seed=seed,steps=0,compared=0,wrong=0,unsettled=0,moved=0,imported=0,own=0,other=0,ran=0,missing=0,twice=0,told_wrong=0,imports=0,cleanups=0,pruned_runs=0,forced=0,restarts=0,idle_runs=0)
for w in W: b.cli(w,'start')
for w in W: b.settle(w)
exe0=b.exe(); sid={w:b.start_session(w)[0] for w in W}
for w in W: b.tool(w,sid[w])
def imp():
    j=left.pop(0) if left else R.randrange(10); r=b.cli(R.choice(W),'import',f'{root}-e{j}.gz'); out['imports']+=1
    if r.returncode: b.log('IMPORT',r.returncode,(r.stdout+r.stderr)[:300])
    return j
def clean():
    r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{a}/.git'),'8'],cwd=f'{H}/src/ts',env=b.env,capture_output=True,text=True); assert r.returncode==0,r.stderr
    out['cleanups']+=1; out['pruned_runs']+=json.loads(r.stdout.strip().splitlines()[-1])['runsRemoved']
bad_=lambda w:{(p,n) for p,k,n,o,v,*_ in b.told(w) if k=='test' and o=='fail' and v=='current'}
runs=lambda:{r for r, in b.db('SELECT id FROM runs')}
red={w:bad_(w) for w in W}; F={w:b.files(w) for w in W}; t0=time.time()
for n in range(steps):
    w=R.choice(W); now=int(time.time()*1000); note=[]; when=R.choice(['no','before','soon','late','only','no']); how=[os.path.basename(w),when]
    if when=='before': imp()
    if when!='only':
        s=S[R.randrange(10)] if R.random()<.85 else st(); put(b,w,s); how.append(s)
    if when=='soon': time.sleep(R.random()*1.5); imp()
    x=R.random()
    if x<.15: b.cli(w,'run','--all','--force','--wait','60000'); out['forced']+=1; how.append('forced')
    elif x<.3: clean(); how.append('clean-up')
    elif x<.38:
        for y in W: b.cli(y,'stop')
        if R.random()<.5: imp()
        for y in W: b.cli(y,'start')
        out['restarts']+=1; how.append('restart')
    if when in('late','only'): b.settle(w); imp()
    out['steps']+=1
    for w in W:
        z=b.settle(w,30)
        if z.get('NOTSETTLED'): out['unsettled']+=1; note.append(('NOT SETTLED',os.path.basename(w),z['last'][:300]))
        bad,k=b.compare(w); out['compared']+=k
        if bad: time.sleep(1.5); b.settle(w,20); bad,_=b.compare(w); out['wrong']+=len(bad)
        if bad: note.append(('WRONG',os.path.basename(w),bad))
        f=b.files(w); me=b.wid(w)
        for p,v in f.items():
            q=F[w].get(p)
            if q and (q['key'],q.get('run'))==(v['key'],v.get('run')): continue
            out['moved']+=1; out['imported' if str(v.get('run')).startswith('import:') else 'other' if v.get('by')!=me else 'own' if v.get('at',0)<now else 'ran']+=1
        F[w]=f; o,z=red[w],bad_(w); red[w]=z; text='\n'.join(b.tool(w,sid[w]) for _ in range(3)); L=[]; group=dict(FAIL=0,PASS=0)
        for l in text.splitlines():
            m=re.match(r'(FAIL|PASS|RESOLVED|FIXED|GONE)\b\s+(.*)',l)
            if not m: continue
            k='FAIL' if m[1]=='FAIL' else 'PASS'; g=re.match(r'(\d+) (checks?|tests?)\b',m[2])  # many at once come as one line with their number
            if g: group[k]+=int(g[1])
            else: L.append((k,m[2]))
        for news,kind in ((z-o,'FAIL'),(o-z,'PASS')):
            for p,x in sorted(news):
                m=sum(k==kind and l.endswith(f'{p} > {x}') for k,l in L)
                if not m and group[kind]: group[kind]-=1; m=1
                if m!=1: out['twice' if m else 'missing']+=1; note.append((kind,'told',m,p,x))
        for k,l in L:
            m=re.match(r'(?:\[\w+\] )?(\S+) > (.*)',l)
            if m and (k=='FAIL')!=((m[1],m[2]) in z): out['told_wrong']+=1; note.append(('told',k,l))
        if sum(group.values()): out['twice']+=sum(group.values()); note.append(('too many in a group',group))
        if note: note.append(text[:800])
    if note: b.log(n,how,*map(str,note))
B=runs(); t=time.time()
while time.time()-t<12:
    for w in W: b.tool(w,sid[w]); b.cli(w,'status')
    time.sleep(1)
out['idle_runs']=len(runs()-B); out['integrity']=b.db('PRAGMA integrity_check')[0][0]; out['s']=round(time.time()-t0); out['exe']=[[e[1] for e in exe0],[e[1] for e in b.exe()]]; print('RESULT',json.dumps(out)); b.close(); sys.exit(any(out[k] for k in('wrong','unsettled','missing','twice','told_wrong','idle_runs')))
