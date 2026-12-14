"""Seed only a test's temporary cwd, using the frozen store contracts."""
import hashlib
import json
from pathlib import Path
import sqlite3
import sys
import zlib

root = Path.cwd()
store = root / '.git/squeal'
schema = Path(sys.argv[1]).read_text()
worktree = hashlib.sha256(str(root).encode()).hexdigest()[:16]


def database(name):
    path = store / name
    assert not path.exists()
    db = sqlite3.connect(path)
    db.executescript(schema.split('-- database: ' + name + '\n')[1].split('-- database:')[0])
    return db


def blob(value):
    return zlib.compress(json.dumps(value).encode())[2:-4]


db = database('store.sqlite')
if sys.argv[2] == 'empty':
    db.executescript('drop table test_file_imports; drop table environment_walks;')
    sys.exit(0)

(root / 'src').mkdir()
for path in ['src/index.ts', 'src/x.ts', 'data.json', 'setup.ts', 'side.ts']:
    (root / path).touch()
(root / 'src/index.ts').write_text('export * from "./x.js";')
(root / 'squeal.config.json').write_text(json.dumps({
    'inputs': {'a.ts': ['*.json']},
    'checks': [{'name': 'nightly', 'runner': 'vitest', 'tests': ['b.ts'], 'at': 'manual'}]
}))
code = database('code.sqlite')
for i, path in enumerate(['a.ts', 'b.ts', 'c.ts'], 1):
    db.execute("INSERT INTO test_file_keys VALUES (?, '', ?, ?, 1, NULL)", (worktree, path, path))
    db.execute("INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at) VALUES ('file','',?,'',0,1)", (path,))
    db.execute("INSERT INTO results VALUES (?,?,'pass',?,NULL,NULL,NULL,NULL,NULL,?,1,NULL,0,'run',1,1)", (i, path, i * 1125, worktree))
    paths = [path, 'src/x.ts', 'src/index.ts', 'data.json']
    db.execute("INSERT INTO test_files VALUES ('',?,?,1,'static imports plus declared inputs',10,?)", (path, json.dumps(paths), 'peer' if i == 2 else worktree))
    imports = [[path, ['src/index.ts'], ['src/x.ts'] if i == 3 else []], ['src/index.ts', ['src/x.ts'], []]]
    db.execute("INSERT INTO test_file_imports VALUES ('',?,?,'env',?,20)", (path, 'old' if i == 2 else path, blob(imports)))
    if i != 2:
        record = {'v': 1, 'unread': [], 'sources': [{'path': 'src/x.ts', 'blob': 'x', 'lines': 'Aw==', 'covered': '', 'functions': [[1, 0, 2, 1, 1], [1, 0, 1, 10, int(i == 1)]]}]}
        code.execute('INSERT INTO coverage VALUES (?,4,?,50)', (path, blob(record)))
code.commit()
db.execute("INSERT INTO environment_walks VALUES ('','env',?,?,?,1)", (json.dumps(['setup.ts', 'side.ts']), json.dumps(['setup.ts']), blob([['setup.ts', ['side.ts'], []]])))
db.execute("INSERT INTO revisions VALUES ('other',0,0,'a',1,'start','[]')")
for i, paths in enumerate([['src/x.ts'], ['data.json', 'src/x.ts'], ['side.ts']], 1):
    changes = json.dumps([{'path': path, 'oldHash': 'x', 'newHash': 'y'} for path in paths])
    db.execute("INSERT INTO revisions VALUES ('other',?,?,'a',1,'watch',?)", (i, 1793577600000 + i * 86400000, changes))
db.commit()
