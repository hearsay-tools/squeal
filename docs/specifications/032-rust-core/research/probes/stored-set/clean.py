"""clean.py PRODUCT ROUNDS [one|several|all] [own|peer] : a stored set is cut by stable's own clean-up, then its state returns. Exit 1 if a result is wrong.
1 main at K1 {one, two red}, then K2 {one, two}, then K3 {one}, and back at K1 (control: nothing cut yet, so nothing runs)
2 clean-up, 8 days on, retention 7: K1 is the present state and stays whole
3 w1 at K3 runs everything again by force: the set at K3 is now w1's
4 main at K3, clean-up: K1 keeps the rows of the file and of `one`, and loses `two`
5 main back at K1: the files must run; a direct run says that `two` fails
several: K1 and K2 also have `three`, red at K1, and lose both. all: without step 3, so K1 loses every row. peer: step 5 is w1, which goes to the set of main."""
from bed import *
prod,rounds,much,who=[*sys.argv[1:],*('','','one','own')[len(sys.argv)-1:]]; rounds=int(rounds); b=Bed(f'{H}/r/clean-{prod}-{much}-{who}-{os.getpid()}',prod); a=b.make(2); c=b.add('w1')
for w in (a,c): b.cli(w,'start')
for w in (a,c): b.settle(w)
exe0=b.exe(); F=('vt/vk.test.mjs','nt/nk.test.mjs'); out=dict(prod=prod,much=much,who=who,rounds=0,control_taken=0,cut=0,wrong=0,ran=0); GD=os.path.realpath(f'{a}/.git')
def st(w,body):
    b.write(w,'vt/vk.test.mjs',"import {test} from 'vitest';\n"+body.replace('NAME','v')); b.write(w,'nt/nk.test.mjs',"import test from 'node:test';\n"+body.replace('NAME','n'))
def rows(f,key): return b.db('SELECT c.kind,c.full_name,r.outcome,r.worktree_id FROM results r JOIN checks c ON c.id=r.check_id WHERE r.key=? AND c.test_path=? ORDER BY r.rowid',(key,f))
def runs(w): return {f:b.db("SELECT count(*) FROM runs,json_each(test_files) WHERE worktree_id=? AND value->>'path'=?",(b.wid(w),f))[0][0] for f in F}
def prune():
    r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',GD,'8'],cwd=f'{H}/src/ts',env=b.env,capture_output=True,text=True); 
    if r.returncode: b.log(r.stderr[-600:]); raise SystemExit
    return json.loads(r.stdout.strip().splitlines()[-1])
def forced_run(w):
    r=b.cli(w,'run','--all','--force','--wait','60000')
    if r.returncode>1: b.log('run',r.returncode,(r.stdout+r.stderr)[-400:])
    b.quiet(w,F)
for i in range(rounds):
    K1=f"// {i}\ntest('NAME one',()=>{{}});\ntest('NAME two',()=>{{throw new Error('red')}});\n"+(f"test('NAME three',()=>{{throw new Error('red 3')}});\n" if much=='several' else ''); K2=f"// b{i}\ntest('NAME one',()=>{{}});\ntest('NAME two',()=>{{}});\n"+("test('NAME three',()=>{});\n" if much=='several' else ''); K3=f"// c{i}\ntest('NAME one',()=>{{}});\n"
    st(a,K1); b.quiet(a,F); k={f:b.files(a)[f]['key'] if not b.stable else b.db('SELECT key FROM test_file_keys WHERE worktree_id=? AND path=?',(b.wid(a),f))[0][0] for f in F}
    whole={f:rows(f,k[f]) for f in F}
    st(a,K2); b.quiet(a,F); st(a,K3); b.quiet(a,F); n=runs(a); st(a,K1); b.quiet(a,F); out['control_taken']+=sum(runs(a)[f]==n[f] for f in F); p1=prune()
    st(c,K3); b.quiet(c,F); much=='all' or forced_run(c)
    st(a,K3); b.quiet(a,F); p2=prune()
    left={f:rows(f,k[f]) for f in F}; out['cut']+=sum(len(left[f])==(0 if much=='all' else 2)!=len(whole[f]) for f in F)
    g=a if who=='own' else c; n=runs(g); st(g,K1); s=b.quiet(g,F); out['ran']+=sum(runs(g)[f]>n[f] for f in F); bad=[x for x in b.compare(g)[0] if x[0] in F]; why='' if b.stable else {f:b.files(g)[f].get('run','')[:8] for f in F}; out['wrong']+=len(bad); out['rounds']+=1
    if i==0 or bad: b.log(i,'prunes',p1['resultsRemoved'],p2['resultsRemoved'],'before',[x[:3] for x in whole[F[0]]],'left',{f:[x[:3] for x in left[f]] for f in F},'WRONG' if bad else 'ok',bad,why)
    if i==0: print(b.cli(g,'status').stdout[:700])
out['exe']=[exe0,b.exe()]; print('RESULT',json.dumps(out)); b.close(); sys.exit(bool(out['wrong']))
