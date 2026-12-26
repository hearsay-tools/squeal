"""gone.py PRODUCT during|together|again|idle ROUNDS : stable's clean-up takes runs behind present results (row 764). Exit 1 if a result is wrong or stays stale, or a file runs without end.
Three worktrees of one clone at one state: a green, a red and a slow test for Vitest and node:test. main runs all by force, so the runs of w1 and w2 are nobody's.
during: the clean-up falls at a random moment of a run in w1. together: w1 and w2 lose their runs in one clean-up and run the same keys. again: forced run and clean-up again and again. idle: afterwards nothing may run for 12 s."""
from bed import *
prod,case,rounds=sys.argv[1],sys.argv[2],int(sys.argv[3]); R=__import__('random').Random(int(os.environ.get('SEED','1'))); b=Bed(f'{H}/r/gone-{prod}-{case}-{os.getpid()}',prod); a=b.make(1); c=b.add('w1'); d=b.add('w2'); W=(a,c,d)
F=[f'{r}/{n}.test.mjs' for r in('vt','nt') for n in('green','red','slow')]
def st(w,k,red=1):
    for f in F:
        n=f.split('/')[1].split('.')[0]; body={'green':'','red':"throw new Error('red')" if red else '','slow':'await new Promise(r=>setTimeout(r,900))'}[n]
        b.write(w,f,("import {test} from 'vitest';\n" if f[0]=='v' else "import test from 'node:test';\n")+f"// {k}\ntest('{f[0]} {n}',async()=>{{{body}}});\n")
PRUNE=lambda:sp.Popen([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{a}/.git'),'8'],cwd=f'{H}/src/ts',env=b.env,stdout=sp.PIPE,stderr=sp.PIPE,text=True)
out=dict(prod=prod,case=case,rounds=0,runs_dropped=0,reran=0,most_reruns_of_a_file=0,idle_runs=0,stale=0,wrong=0,compared=0,untold=0,twice=0,prune_errors=0)
def prune(p=None):
    p=p or PRUNE(); o,e=p.communicate()
    if p.returncode: out['prune_errors']+=1; b.log('PRUNE',e[-300:]); return
    out['runs_dropped']+=json.loads(o.strip().splitlines()[-1])['runsRemoved']
def runs(w): return dict(b.db("SELECT value->>'path',count(*) FROM runs,json_each(test_files) WHERE worktree_id=? GROUP BY 1",(b.wid(w),)))
def ids(w): return {(i,p) for i,p in b.db("SELECT runs.id,value->>'path' FROM runs,json_each(test_files) WHERE worktree_id=?",(b.wid(w),))}
def fresh(w,before):
    n={}
    for i,p in ids(w)-before: n[p]=n.get(p,0)+1
    out['reran']+=sum(n.values()); out['most_reruns_of_a_file']=max(out['most_reruns_of_a_file'],*n.values(),0); return n
def look(l,ws=W):
    for w in ws:
        b.cli(w,'status'); s=b.settle(w,30); bad,n=b.compare(w); out['compared']+=n; out['stale']+=bool(s.get('NOTSETTLED')); bad=[x for x in bad if not str(x[2]).endswith(('stale','pending'))]; out['wrong']+=len(bad)
        if bad or s.get('NOTSETTLED'): b.log(l,os.path.basename(w),'settled',not s.get('NOTSETTLED'),bad,b.cli(w,'status').stdout[:400])
def force(w): b.cli(w,'run','--all','--force','--wait','60000'); b.settle(w)
def idle(sec=12):
    B={w:ids(w) for w in W}; t=time.time()
    while time.time()-t<sec:
        for w in W: b.tool(w,sid[w]); b.cli(w,'status')
        time.sleep(1)
    out['idle_runs']+=sum(len(ids(w)-B[w]) for w in W)
for w in W: st(w,'s')
for w in W: b.cli(w,'start')
for w in W: b.settle(w)
exe0=b.exe(); sid={w:b.start_session(w)[0] for w in W}
for w in W: b.tool(w,sid[w])
for i in range(rounds):
    if case=='during':
        for w in W: st(w,f'k{i}')
        for w in W: b.settle(w)
        force(c); force(a); hear=[b.tool(c,sid[c]) for _ in range(2)]
        p=PRUNE(); time.sleep(R.random()*1.3); st(c,f'n{i}',i%2); time.sleep(R.random()*.4); q=PRUNE(); prune(p); prune(q)
        look(f'during {i}',(c,)); t='\n'.join(b.tool(c,sid[c]) for _ in range(3)); n=t.count('v red')+t.count('n red') if not i%2 else 0
        if not i%2:
            for x in('vt/red.test.mjs > v red','nt/red.test.mjs > n red'): m=len([1 for l in t.splitlines() if l.startswith('PASS') and l.endswith(x)]); out['untold']+=m==0; out['twice']+=m>1
        st(c,f'k{i}'); look(f'back {i}',(c,a)); b.tool(c,sid[c])
    else:
        if case!='again' or i==0:
            for w in W: st(w,f'k{i}')
            for w in W: b.settle(w)
            force(c); force(d)
        force(a); B={w:ids(w) for w in (c,d)}; prune(); look(f'{case} {i}'); n=[fresh(w,B[w]) for w in (c,d)]
        for w in (c,d):
            t='\n'.join(b.tool(w,sid[w]) for _ in range(2)); out['twice']+=len([1 for l in t.splitlines() if l.startswith('FAIL')]) if i else 0
        if i==0: b.log(case,'ran again per file',n)
    out['rounds']+=1
idle(); look('end'); out['integrity']=b.db('PRAGMA integrity_check')[0][0]; out['exe']=[[e[1] for e in exe0],[e[1] for e in b.exe()]]; print('RESULT',json.dumps(out)); b.close(); sys.exit(bool(out['stale']+out['wrong']+out['idle_runs']+out['untold']+out['twice']+(out['most_reruns_of_a_file']>1)))
