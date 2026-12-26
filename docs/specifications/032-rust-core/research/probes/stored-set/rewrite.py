"""rewrite.py ROUNDS NEW OLD : OLD (stable or ts) writes at a key for which NEW has a record. `same_key` 0 says that the two do not share keys and nothing was tested. The outcome of `two` hangs on a file outside the project (not in the key)."""
from bed import *
rounds,new,old=int(sys.argv[1]),sys.argv[2],sys.argv[3]; b=Bed(f'{H}/r/rewrite-{new}-{old}-{os.getpid()}',new); a=b.make(2); c=b.add('w1'); O=f'{b.r}/out.txt'; open(O,'w').write('ok')
F=('vt/vk.test.mjs','nt/nk.test.mjs'); out=dict(new=new,old=old,rounds=0,same_key=0,stable_took=0,stable_wrote=0,ran_after=0,wrong=0,peer_wrong=0,back_took=0,bad_cmd=0,exes=[])
rd=lambda q:"if(process.getBuiltinModule('fs').readFileSync('%s','utf8')!=='ok')throw new Error('red outside')"%O
def st(w,k,n=2):
    body=f"// {k}\ntest('NAME one',()=>{{}});\n"+(f"test('NAME two',()=>{{{rd(0)}}});\n" if n==2 else '')
    b.write(w,F[0],"import {test} from 'vitest';\n"+body.replace('NAME','v')); b.write(w,F[1],"import test from 'node:test';\n"+body.replace('NAME','n'))
def key(w): return dict(b.db(f"SELECT path,key FROM test_file_keys WHERE worktree_id=? AND path IN (?,?)",(b.wid(w),*F)))
def runs(w): return {f:b.db("SELECT count(*) FROM runs,json_each(test_files) WHERE worktree_id=? AND value->>'path'=?",(b.wid(w),f))[0][0] for f in F}
def ran(w,n): m=runs(w); return sum(m[f]>n[f] for f in F)
def swap(p):
    for w in (a,c): b.cli(w,'stop')
    t=time.time()
    while b.pids() and time.time()-t<10: time.sleep(.1)
    b.use(p)
    for w in (a,c): b.cli(w,'start')
    for w in (a,c): b.settle(w,40)
    out['exes'].append(json.dumps([p,[e[1] for e in b.exe()]]))
def bad(w,l,f='wrong'):
    x=[y for y in b.compare(w)[0] if y[0] in F]; out[f]+=len(x); x and b.log('WRONG',l,x)
def cmds(i):
    """Stable's own readers of runs.test_files, on rows that the beta has written."""
    for q in (('status',),('status','--json'),('why',F[0]),('why',F[1]),('why',F[1]+' > n two'),('why',F[0]+' > v two'),('ps',)):
        r=b.cli(a,*q); t=(r.stdout+r.stderr)
        if i==0: print('CMD',' '.join(q),'exit',r.returncode,t[:420].replace('\n',' | '),flush=True)
        if re.search('TypeError|not a list|file:///',t): out['bad_cmd']+=1
for w in (a,c): b.cli(w,'start')
for w in (a,c): b.settle(w)
for i in range(rounds):
    red=i%2==0  # what the beta records at K: a failure in even rounds, a pass in odd ones; stable then stores the other
    open(O,'w').write('no' if red else 'ok'); st(a,f'k{i}'); b.quiet(a,F); k0=key(a); st(a,f'm{i}'); b.quiet(a,F); st(a,f'l{i}',1); b.quiet(a,F)
    if i==0: print('RUNS',b.db("SELECT test_files FROM runs WHERE test_files LIKE '%sets%' LIMIT 2"))
    swap(old); n=runs(a); st(a,f'k{i}'); b.quiet(a,F); out['same_key']+=sum(key(a)[f]==k0[f] for f in F); out['stable_took']+=2-ran(a,n); bad(a,'stable at K, the set of the beta'); cmds(i)
    open(O,'w').write('ok' if red else 'no'); r=b.cli(a,'run','--all','--force','--wait','60000'); b.quiet(a,F); bad(a,'stable after its forced run')
    out['stable_wrote']+=b.db("SELECT count(DISTINCT c.test_path) FROM results r JOIN checks c ON c.id=r.check_id JOIN runs u ON u.id=r.run_id WHERE r.key IN (?,?) AND u.test_files NOT LIKE '%sets%'",tuple(k0.values()))[0][0]
    st(a,f'l{i}',1); b.quiet(a,F); swap(new); open(O,'w').write('no' if red else 'ok')  # now a direct run says again what the beta had said
    n=runs(a); st(a,f'k{i}'); b.quiet(a,F); out['ran_after']+=ran(a,n); bad(a,'back at K, the set is of stable')
    st(c,f'k{i}'); b.quiet(c,F); bad(c,'the other worktree at K','peer_wrong')
    n=runs(a); st(a,f'm{i}'); b.quiet(a,F); out['back_took']+=2-ran(a,n); bad(a,'at M, the set of the beta before stable'); out['rounds']+=1
out['integrity']=b.db('PRAGMA integrity_check')[0][0]; out['exes']=sorted(set(out['exes'])); print('RESULT',json.dumps(out)); b.close(); sys.exit(bool(out['wrong']+out['peer_wrong']+out['bad_cmd']))
