"""twice.py PRODUCT OTHERS ROUNDS [WAIT] : clean-up after clean-up at one state (row 764). main runs all by force, then stable's clean-up takes the runs of the OTHERS (1 or 2 worktrees).
After each: does every worktree get current again (30 s, with status and hooks)? If one does not: is a new failure told there, and its fix, and does a restart help? Exit 1 if one stays stale or a failure is silent."""
from bed import *
prod,k,rounds=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); wait=float((sys.argv[4:] or ['0'])[0]); b=Bed(f'{H}/r/twice-{prod}-{k}-{wait}-{os.getpid()}',prod); a=b.make(2); O=[b.add(f'w{i+1}') for i in range(k)]
for w in (a,*O): b.src(w,1,-1); b.cli(w,'start')
for w in (a,*O): b.settle(w)
exe0=b.exe(); sid={w:b.start_session(w)[0] for w in O}; out=dict(prod=prod,others=k,wait=wait,rounds=0,stale=[],silent=0,told=0,restart_helps=[])
for w in O: b.tool(w,sid[w]); b.cli(w,'run','--all','--force','--wait','60000'); b.settle(w)
n=lambda w:b.db('SELECT count(*) FROM runs WHERE worktree_id=?',(b.wid(w),))[0][0]
def current(w,s=30):
    t=time.time()
    while time.time()-t<s:
        r=b.settle(w,4); b.tool(w,sid[w])
        if not r.get('NOTSETTLED'): return True
    return False
def hears(w,sess):
    T=['vt/v0.test.mjs > v0 small','nt/n0.test.mjs > n0 small']; G=['vt/v0.test.mjs','nt/n0.test.mjs']; got=[]
    for v,kind in ((5,'FAIL'),(0,'PASS')):
        b.src(w,0,v); b.quiet(w,G,8); x='\n'.join(b.tool(w,sess) for _ in range(4) if not time.sleep(.5)); got.append(sum(l.startswith(kind) and l.endswith(t) for t in T for l in x.splitlines()))
    return got
for i in range(rounds):
    b.cli(a,'run','--all','--force','--wait','60000'); b.settle(a); before=[n(w) for w in O]
    r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{a}/.git'),'8'],cwd=f'{H}/src/ts',env=b.env,capture_output=True,text=True); assert r.returncode==0,r.stderr
    after=[n(w) for w in O]; time.sleep(wait); ok=[current(w) for w in O]; print(prod,i,'runs of the others',before,after,'current again',ok,'runs now',[n(w) for w in O],flush=True); out['rounds']+=1
    if not all(ok):
        w=O[ok.index(False)]; out['stale'].append(i); print('  status',b.cli(w,'status').stdout[:260].replace('\n',' | '),'| rows',b.db('SELECT DISTINCT pending FROM test_file_keys WHERE worktree_id=?',(b.wid(w),)))
        new=b.start_session(w)[0]; b.tool(w,new)
        for name,x in (('old',sid[w]),('new',new)):
            h=hears(w,x); out['silent']+=sum(v==0 for v in h)*2; out['told']+=sum(h); out['twice']=out.get('twice',0)+sum(v>2 for v in h); print('  a failure and its fix told, of 2 and 2,',name,'session:',h,flush=True)
        for x in (a,*O): b.cli(x,'stop')
        for x in (a,*O): b.cli(x,'start')
        z=[current(x) for x in O]; out['restart_helps'].append(all(z)); print('  after a restart current',z,flush=True); break
out['exe']=[[e[1] for e in exe0],[e[1] for e in b.exe()]]; print('RESULT',json.dumps(out)); b.close(); sys.exit(bool(out['stale'] or out['silent']))
