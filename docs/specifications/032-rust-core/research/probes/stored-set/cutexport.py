"""cutexport.py EXPORTER IMPORTER clean-up|hand|whole [beside] : an export from a store that lost the failure of a set (row 719). Exit 1 if a pass stands in IMPORTER where a direct run fails.
EXPORTER: K1 {one, two red} is committed, then K2 {one, two}, K3 {one}. clean-up: stable's own clean-up takes `two` at K1, by the steps of clean.py. hand: with the daemon stopped the row is deleted. whole: nothing is lost (control).
It comes back to K1 and exports. IMPORTER is another clone at the commit of K1: it imports before its start, or beside its daemon (beside: which then has keys, and nothing runs at a start)."""
from bed import *
old,new,how=sys.argv[1:4]; beside=sys.argv[4:]==['beside']; root=f'{H}/r/cutex-{old}-{new}-{how}-{beside}-{os.getpid()}'; F=['vt/vk.test.mjs','nt/nk.test.mjs']; R="test('NAME two',()=>{throw new Error('red')});\n"; one="test('NAME one',()=>{});\n"; K1=one+R; K2='// 2\n'+one+"test('NAME two',()=>{});\n"; K3='// 3\n'+one
def st(b,w,x): b.write(w,F[0],"import {test} from 'vitest';\n"+x.replace('NAME','v')); b.write(w,F[1],"import test from 'node:test';\n"+x.replace('NAME','n'))
D=Bed(root+'-d',old); d=D.make(1); st(D,d,K1); D.git(d,'add','-A'); D.git(d,'commit','-qm','K1'); c=D.add('w1')
for w in (d,c): D.cli(w,'start')
for w in (d,c): D.settle(w)
def prune():
    r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{d}/.git'),'8'],cwd=f'{H}/src/ts',env=D.env,capture_output=True,text=True); assert r.returncode==0,r.stderr
key=[D.db('SELECT key FROM test_file_keys WHERE worktree_id=? AND path=?',(D.wid(d),f))[0][0] for f in F]; rows=lambda:[[x for x, in D.db('SELECT c.full_name FROM results r JOIN checks c ON c.id=r.check_id WHERE r.key=? AND c.test_path=? ORDER BY 1',(k,f))] for k,f in zip(key,F)]
exe=[e[1] for e in D.exe()]; whole=rows()
K=lambda w:[D.db('SELECT key FROM test_file_keys WHERE worktree_id=? AND path=?',(D.wid(w),f))[0][0] for f in F]
def go(w,x):  # until the daemon has seen the change and answered it
    k=K(w); st(D,w,x); t=time.time()
    while K(w)==k and time.time()-t<20: time.sleep(.1)
    D.settle(w); assert None not in K(w)
if how=='clean-up':
    for x in (K2,K3,K1): go(d,x)
    prune(); go(c,K3); D.cli(c,'run','--all','--force','--wait','60000'); D.settle(c); go(d,K3); prune()
if how=='hand': D.cli(d,'stop'); D.db("DELETE FROM results WHERE check_id IN (SELECT id FROM checks WHERE full_name LIKE '% two')",rw=True); D.cli(d,'start')
cut=rows(); runs=lambda:D.db("SELECT count(*) FROM runs")[0][0]; n=runs(); K(d)==key or go(d,K1); f=root+'.gz'; r=D.cli(d,'export','--out',f)
print('set',whole,'cut to',cut,'| runs of the exporter back at K1',runs()-n,'| export',r.returncode,(r.stdout+r.stderr).strip()[:300].replace('\n',' / '))
b=Bed(root,new,'lookup-only' if beside else 'lookup-then-run-missing'); sp.run(['git','clone','-q',d,b.main],check=True,env=b.env); b.modules(b.main); a=b.main
if beside:
    b.write(a,'squeal.config.json',open(f'{a}/squeal.config.json').read().replace('lookup-then-run-missing','lookup-only')); b.cli(a,'start')
    for _ in range(40):
        time.sleep(.3)
        try:
            if len(b.db('SELECT 1 FROM test_file_keys WHERE key IS NOT NULL'))>=5: break
        except sqlite3.Error: pass
if os.path.exists(f): r=b.cli(a,'import',f); print('import',r.returncode,(r.stdout+r.stderr).strip()[:700].replace('\n',' / '))
if not beside: b.cli(a,'start')
b.quiet(a,F,10); time.sleep(2); wrong=[(p,n) for p,n,g,o in b.compare(a)[0] if o=='fail' and p in F and not any(x[0]==p and x[4]!='current' for x in b.told(a)) and any(x[0]==p and x[4]=='current' for x in b.told(a))]
print('RESULT',json.dumps(dict(exporter=old,importer=new,how=how,beside=beside,export_has=[x['path'] for x in json.loads(__import__('gzip').open(f).read())['testFiles'] if x['path'] in F] if os.path.exists(f) else None,importer_runs=b.db('SELECT count(*) FROM runs')[0][0],wrong_pass=wrong,exe=[exe,[e[1] for e in b.exe()]]))); D.close(); b.close(); sys.exit(bool(wrong))
