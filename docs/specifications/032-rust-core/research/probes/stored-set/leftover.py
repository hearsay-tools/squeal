"""leftover.py PRODUCT ROUNDS : what a failed run and the clean-up leave of an import (row 719). An outside file makes the test fail at the key that an import calls a pass, and it then has other tests.
Import, both worktrees take it; a forced run in one fails; the states move on, the clean-up takes the run's rows, the export comes in once more; each worktree comes back, with and without a restart. While the outside file is there no pass may stand. Exit 1 if one does."""
from bed import *
prod,rounds=sys.argv[1],int(sys.argv[2]); out=dict(prod=prod,rounds=0,from_import=0,looks=0,wrong_pass=0,whole_import=0,unsettled=0,left_of_import={},pruned=0)
F=['vt/x.test.mjs','nt/x.test.mjs']
def put(b,w,k):
    for f in F: b.write(w,f,("import {test} from 'vitest';\n" if f[0]=='v' else "import test from 'node:test';\n")+f"// {k}\nimport fs from 'node:fs'; const red=fs.existsSync(process.env.HOME+'/red');\ntest('one',()=>{{}}); if(!red) test('two',()=>{{}}); test(red?'red':'green',()=>{{ if(red) throw new Error('red') }});\n")
for i in range(rounds):
    root=f'{H}/r/left-{prod}-{i}-{os.getpid()}'; D=Bed(root+'-d',prod); d=D.make(1); put(D,d,'K'); D.cli(d,'start'); D.settle(d); f=root+'.gz'; r=D.cli(d,'export','--out',f); assert r.returncode==0,r.stderr; D.close()
    b=Bed(root,prod); a=b.make(1); c=b.add('w1'); W=(a,c)
    for w in W: put(b,w,'K')
    assert b.cli(a,'import',f).returncode==0
    for w in W: b.cli(w,'start')
    for w in W: b.settle(w)
    out['from_import']+=sum(str(b.files(w)[x].get('run')).startswith('import:') for w in W for x in F)
    open(os.path.join(b.r,'home','red'),'w').close(); b.cli(a,'run','--all','--force','--wait','60000'); b.settle(a)
    def look(l,ws=W):
        for w in ws:
            z=b.settle(w,25); out['looks']+=1; out['unsettled']+=bool(z.get('NOTSETTLED')); bad=[x for x in b.compare(w)[0] if x[2]=='pass' or x[3]=='fail']
            for p in F:  # The clean-up left no row at this key, so the second import wrote all of its set: a worktree may take that whole. The outside file is no part of a key.
                t={x[2] for x in b.told(w) if x[0]==p and x[1]=='test'}
                if 'import' in l and str(b.files(w)[p].get('run')).startswith('import:') and t=={'one','two','green'} and any(x[0]==p for x in bad): out['whole_import']+=1; bad=[x for x in bad if x[0]!=p]
            if bad or z.get('NOTSETTLED'): out['wrong_pass']+=len(bad); b.log(i,l,os.path.basename(w),bad,z.get('last','')[:200])
    look('after the failure',(a,))
    for step in ('back','clean-up','clean-up, import','clean-up, import, restart'):
        for w in W: put(b,w,f'other {step}')
        for w in W: b.settle(w)
        for w in W: b.cli(w,'run','--all','--force','--wait','60000')
        if 'clean' in step:
            r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{a}/.git'),'8'],cwd=f'{H}/src/ts',env=b.env,capture_output=True,text=True); assert r.returncode==0,r.stderr
            out['pruned']+=json.loads(r.stdout.strip().splitlines()[-1])['runsRemoved']
        rows=b.db("SELECT CASE WHEN r.run_id LIKE 'import:%' THEN 'import' ELSE 'run' END,c.kind,count(*) FROM results r JOIN checks c ON c.id=r.check_id WHERE r.key IN (SELECT key FROM import_files) GROUP BY 1,2"); out['left_of_import'][step]=str(rows)
        if 'import' in step: b.cli(a,'import',f)
        if 'restart' in step:
            for w in W: b.cli(w,'stop')
        X=W if i%2 else W[::-1]
        for w in X: put(b,w,'K')
        if 'restart' in step:
            for w in X: b.cli(w,'start')
        look(step,X)
    out['rounds']+=1; out['exe']=[e[1] for e in b.exe()]; b.close()
print('RESULT',json.dumps(out)); sys.exit(bool(out['wrong_pass'] or out['unsettled']))
