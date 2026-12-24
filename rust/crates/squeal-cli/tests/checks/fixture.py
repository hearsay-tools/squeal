"""A closed scratch database, never a daemon or a live store."""
import hashlib
from pathlib import Path
import sqlite3
import sys

root = Path.cwd()
worktree = hashlib.sha256(str(root).encode()).hexdigest()[:16]
schema = Path(sys.argv[1]).read_text().split('-- database: store.sqlite\n')[1]
mode = sys.argv[2]
path = root / '.git/squeal/store.sqlite'
path.parent.mkdir()
db = sqlite3.connect(path)
db.executescript(schema.split('-- database:')[0])


def state(project, name, outcome, validity='current', kind='test'):
    row = db.execute('''INSERT INTO checks
        (kind, project, test_path, full_name, templated, first_seen_at)
        VALUES (?, ?, ?, ?, 0, 1)''', (kind, project, name, 'works' if kind == 'test' else ''))
    db.execute('''INSERT INTO known_states
        (worktree_id, check_id, outcome, validity, observed_at)
        VALUES (?, ?, ?, ?, 4)''', (worktree, row.lastrowid, outcome, validity))


def file(name, project='', key='key', pending=None):
    db.execute('INSERT INTO test_file_keys VALUES (?, ?, ?, ?, 4, ?)',
               (worktree, project, name, key, pending))


with db:
    if mode != 'absent':
        db.execute('INSERT INTO worktrees (id,root,common_dir,is_main,registered_at) VALUES (?,?,?,1,1)',
                   (worktree, str(root), str(root / '.git')))
    if mode == 'old':
        db.execute('PRAGMA user_version=0')
    if mode == 'part':
        db.execute("INSERT INTO meta VALUES ('refined.' || ?, '3')", (worktree,))
    if mode in ('full', 'one', 'part', 'listed'):
        db.execute("INSERT INTO revisions VALUES (?,4,1,NULL,0,'watch','[]')", (worktree,))
        file('unit/a.ts')
        state('', 'unit/a.ts', 'pass')
        state('', 'unit/a.ts', 'fail', 'stale', 'setup')
    if mode == 'listed':
        file('api/test_a.py', 'api')
        state('api', 'api/test_a.py', 'pass')
    if mode == 'full':
        file('unit/b.ts')
        state('', 'unit/b.ts', 'pass')
        state('', 'unit/b.ts', 'fail', kind='file')
        file('unit/c.ts')
        state('', 'unit/c.ts', 'fail', 'stale')
        file('unkeyed.ts', key=None)
        state('', 'unkeyed.ts', 'pass')
        file('queued.ts', pending='queued')
        state('', 'queued.ts', 'fail')
        file('unrun.ts')
        for name in ['slow/a.ts', 'slow/b.ts']:
            file(name)
            state('', name, 'fail')
    if mode == 'no-revision':
        file('unrun.ts')
db.close()
