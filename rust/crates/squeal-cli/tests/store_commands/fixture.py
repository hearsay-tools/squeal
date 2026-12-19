"""Populate only an empty temporary cwd from the contract schema."""
import hashlib
import json
from pathlib import Path
import sqlite3
import sys

root = Path.cwd()
store = root / '.git/squeal'
store.mkdir(parents=True)
schema = Path(sys.argv[1]).read_text()
wt = hashlib.sha256(str(root).encode()).hexdigest()[:16]


def database(name):
    db = sqlite3.connect(store / name)
    db.executescript(schema.split('-- database: ' + name + '\n')[1].split('-- database:')[0])
    return db


(root / 'src').mkdir()
(root / 'src/a.ts').touch()
(root / 'squeal.config.json').write_text(json.dumps({
    'complexity': {'enabled': True}, 'lint': {'enabled': True}
}))
blob = hashlib.sha1(b'blob 0\0').hexdigest()
main = database('store.sqlite')
code = database('code.sqlite')
code.execute("INSERT INTO checks VALUES(1,'src/a.ts','a',0)")
code.execute("INSERT INTO states VALUES(?,1,'complexity','pass',2,20,2,?,2,NULL,NULL)", (wt,blob))
for path, key in [('src/a.ts',blob), ('src/b.ts','other'), ('src2/c.ts',blob)]:
    code.execute("INSERT INTO files VALUES(?,?,?,'typescript',1,0,3,0)", (wt,path,key))
functions = [dict(qualifiedName=name, occurrence=0, complexity=2, decisions={'if':1},
                  range={'startLine':line}) for name,line in [('z',5), ('a',2)]]
code.execute("INSERT INTO counts VALUES(?,'typescript',1,?,'[]',1)",(blob,json.dumps(functions)))
code.commit()

lint = database('lint.sqlite')
finding = json.dumps([dict(rule='style',message='Bad spacing',severity='warning',line=1,column=4,lineHash='hash')])
lint.execute("INSERT INTO checks VALUES(1,'src/a.ts','eslint')")
lint.execute("INSERT INTO results VALUES(1,'key','fail',?,'fp','1',123,123)",(finding,))
lint.execute("INSERT INTO states VALUES(?,1,'fail','key','fail','fp',?,3,0,NULL,3)",(wt,blob))
lint.execute("INSERT INTO transitions VALUES(1,?,1,'first-seen-fail',?,'[]',3,123)",(wt,finding))
lint.commit()
main.execute("INSERT INTO consumers VALUES(?,'demo','',1,1,NULL)",(wt,))
main.execute("INSERT INTO meta VALUES(?,?)",('revision-registered:'+wt,json.dumps({'demo\n':1})))
main.execute("INSERT INTO worktrees VALUES(?,?,?,1,0,NULL,NULL,NULL,NULL,NULL)",(wt,str(root),str(root/'.git')))
main.execute("INSERT INTO revisions VALUES(?,3,2000,'abcdef123456789',1,'watch','[]')",(wt,))
main.execute("INSERT INTO test_file_keys VALUES(?,'','test/a.ts','key',3,NULL)",(wt,))
main.execute("INSERT INTO failure_texts VALUES('id','Bad answer',?)",(json.dumps([{'name':'Error','message':'Bad answer','stack':'trace'}]),))
for i,name in enumerate(['suite > adds','suite > subtracts'],1):
    main.execute("INSERT INTO checks VALUES(?,'test','','test/a.ts',?,NULL,NULL,NULL,0,1)",(i,name))
    main.execute("INSERT INTO known_states VALUES(?,?,'fail','current',NULL,3,'abcdef123456789','own',NULL,NULL,3.5,'test/a.ts',2,1,'Bad answer','fp')",(wt,i))
    main.execute("INSERT INTO transitions VALUES(?,?,?,'first-seen-fail',NULL,'fail',NULL,'fp',3,4200)",(i,wt,i))
for i,key,tree,at in [(1,'old',wt,2000),(1,'key',wt,4200),(2,'key',wt,4400),(2,'elsewhere','other',4900)]:
    main.execute("INSERT INTO results VALUES(?,?,'fail',3.5,'test/a.ts',2,1,'fp','id',?,3,'abcdef123456789',1,'run',?,?)",(i,key,tree,at,at))
logs=store/'runs/run'
logs.mkdir(parents=True)
(logs/'vitest.log').write_text('[stdout] test/b.ts: unrelated\n[stderr] test/a.ts: hello\n')
main.execute("INSERT INTO runs VALUES('run',?,3,'[]',NULL,?,3000,4400,'completed')",(wt,str(logs)))
main.commit()

if sys.argv[2:] == ['history']:
    # The current row was replaced. Only the producer still names the failing run.
    check = dict(kind='test', project='', testPath='test/a.ts', fullName='suite > adds')
    identity = 'test\0\0test/a.ts\0suite > adds'
    provenance = dict(worktreeId=wt, revision=3, commit=None, dirty=False,
                      runId='run', recordedAt=4500)
    replaced = dict(check=check, key='pruned', provenance=provenance, durationMs=2.2,
                    location=None, fingerprint='fp', summary='Old failure', failureId='id',
                    loadPerCpu=0.1, replacedBy=dict(runId='pass', worktreeId='other', recordedAt=4600))
    unknown = dict(worktreeId=wt, testFile=dict(path='test/a.ts', project=''), runId='run',
                   reason='Bad answer', revision=3, at=4500)
    for key, value in {
        'replaced-failures': [replaced],
        'failure-producers:' + wt: {identity: dict(runId='run', recordedAt=4200)},
        'failure-keys:' + wt: {identity: 'key'},
        'unknown-runs': [unknown],
    }.items():
        main.execute('INSERT INTO meta VALUES (?,?)', (key, json.dumps(value)))
    change = dict(path='src/a.ts', oldHash='abc', newHash='def')
    main.execute("INSERT INTO revisions VALUES(?,4,4900,'abcdef123456789',1,'watch',?)",
                 (wt, json.dumps([change])))
    main.execute("INSERT INTO test_file_keys VALUES(?,'','test/q.ts','new',4,'queued')", (wt,))
    main.execute("UPDATE known_states SET outcome='unknown',origin_kind=NULL WHERE check_id=2")
    main.execute("UPDATE results SET run_id='new',worktree_id='other' WHERE check_id=1 AND key='key'")
    for i in range(20):
        main.execute("INSERT INTO results VALUES(1,?,'pass',1,NULL,NULL,NULL,NULL,NULL,?,4,"
                     "NULL,0,'pass',?,?)", (f'pass-{i}', wt, 4700+i, 4700+i))
    main.commit()
