"""cut.py PRODUCT WHO(own|peer) ROUNDS : rows of a stored set are removed by hand while the set's state is not the present one; then the state returns."""
from bed import *
prod,whose,rounds=sys.argv[1],sys.argv[2],int(sys.argv[3]); b=Bed(f'{H}/r/cut-{prod}-{whose}-{os.getpid()}',prod)
a=b.make(2); c=b.add('w1')
for w in (a,c): b.cli(w,'start')
for w in (a,c): b.settle(w)
exe0=b.exe(); out={}; k=0
def st(w,body):
    b.write(w,'vt/vk.test.mjs',"import {test,expect} from 'vitest';\n"+body.replace('NAME','v')); b.write(w,'nt/nk.test.mjs',"import test from 'node:test';\n"+body.replace('NAME','n'))
FS=('vt/vk.test.mjs','nt/nk.test.mjs')
def runs(w,f): return b.db('SELECT count(*) FROM runs,json_each(test_files) WHERE worktree_id=? AND value->>\'path\'=?',(b.wid(w),f))[0][0]
for i in range(rounds):
    for row in ('none','file','first test','middle red','last','two tests','all tests','all rows','run row'):
        k+=1; red=whose=='own'  # another worktree's failure never counts anyway: there a pass
        full=f"// {k}\ntest('NAME one',()=>{{}});\ntest('NAME two',()=>{{{'throw new Error(`red`)' if red else ''}}});\ntest('NAME three',()=>{{}});\n"
        src=a if whose=='own' else c
        st(src,full); b.settle(src); keys={f:b.files(src)[f]['key'] for f in FS}
        st(src,f"// off {k}\ntest('NAME one',()=>{{}});\n"); b.settle(src)
        for f in FS:
            rows=b.db('SELECT r.rowid,c.kind,c.full_name,r.run_id FROM results r JOIN checks c ON c.id=r.check_id WHERE r.key=? AND c.test_path=? ORDER BY r.rowid',(keys[f],f)); assert len(rows)==4,rows
            if row=='run row': b.db('DELETE FROM runs WHERE id=?',(rows[0][3],),rw=True)
            elif row!='none':
                name=('first test','middle red','last','file') if b.stable else ('file','first test','middle red','last') if rows[0][1]=='file' else ('first test','middle red','last','file')
                gone=dict([(n,[n]) for n in name]+[('two tests',['middle red','last']),('all tests',['first test','middle red','last']),('all rows',name)])[row]
                for n in gone: b.db('DELETE FROM results WHERE rowid=?',(rows[name.index(n)][0],),rw=True)
        n={f:runs(a,f) for f in FS}; st(a,full); s=b.settle(a,25); bad,_=b.compare(a)
        o=out.setdefault(row,dict(taken=0,ran=0,wrong=0,unsettled=0)); o['wrong']+=len(bad); o['unsettled']+=bool(s.get('NOTSETTLED'))
        for f in FS: o['ran' if runs(a,f)>n[f] else 'taken']+=1
        if bad and i==0: b.log(row,bad)
        if s.get('NOTSETTLED') and i==0:
            b.log(row,'NOT SETTLED',s['last'][:500]); print(b.cli(a,'status').stdout[:900])
            for l in sorted(__import__('glob').glob(f'{a}/.git/squeal/**/*.log',recursive=True))[-3:]: print(l,open(l,errors='replace').read()[-600:])
        st(a,f"// off b {k}\ntest('NAME one',()=>{{}});\n"); b.settle(a,25)
print('RESULT',json.dumps(dict(prod=prod,whose=whose,rounds=rounds,out=out,exe0=exe0,exe1=b.exe()))); b.close(); sys.exit(any(o['wrong'] for o in out.values()))
