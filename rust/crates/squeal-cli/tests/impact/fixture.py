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

# Keep the JSON intact but omit the final deflate block, or stop inside it.
mode = sys.argv[2]
if mode in ('unfinished-walk', 'truncated-walk', 'unfinished-record'):
    def unfinished(data):
        if mode == 'truncated-walk':
            return data[:len(data) // 2]
        stream = zlib.compressobj(wbits=-15)
        text = zlib.decompress(data, -15)
        return stream.compress(text) + stream.flush(zlib.Z_SYNC_FLUSH)

    if mode == 'unfinished-record':
        code.create_function('unfinished', 1, unfinished)
        code.execute("UPDATE coverage SET record=unfinished(record) WHERE result_key='a.ts'")
        code.commit()
    else:
        db.create_function('unfinished', 1, unfinished)
        db.execute("UPDATE test_file_imports SET imports=unfinished(imports) WHERE path='a.ts'")
        db.commit()

if mode == 'surrogate':
    paths = ['a.ts', 'a\ud800.js', 'src/x.ts']
    db.execute("UPDATE test_files SET closure_paths=? WHERE path='a.ts'", (json.dumps(paths),))
    db.commit()
    code.close()
    (store / 'code.sqlite').unlink()

if mode in ('surrogate-count', 'surrogate-no-count', 'replacement-count'):
    (root / 'a�.js').touch()
    paths = ['a.ts', 'a\ud800.js', 'a�.js', 'src/x.ts']
    db.execute("UPDATE test_files SET closure_paths=? WHERE path='a.ts'", (json.dumps(paths),))
    db.commit()
    source = {'path': 'a�.js' if mode == 'replacement-count' else 'a\ud800.js',
              'blob': 'x', 'lines': 'Aw==', 'covered': '', 'functions': [[1, 0, 2, 1, 1]]}
    code.execute("UPDATE coverage SET record=? WHERE result_key='a.ts'",
                 (blob({'v': 1, 'sources': [source], 'unread': []}),))
    if mode != 'surrogate-no-count':
        code.execute("INSERT INTO files VALUES (?,'a�.js','x','javascript',1,12,1,0)", (worktree,))
        code.execute("INSERT INTO counts VALUES ('x','javascript',1,'[]','[]',1)")
    code.commit()
