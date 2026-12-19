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
