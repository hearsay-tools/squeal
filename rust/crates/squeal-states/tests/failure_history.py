"""Paired status --json wall times. Run on a scratch boat.dev machine only.

Build each revision from rust/: cargo build --locked --release -p squeal-cli
Copy both target/release/squeal binaries, this script and test/contracts/store/schema.sql.
Run: taskset -c 0 python3 failure_history.py schema.sql ./before ./after
"""

import hashlib
import json
import os
from pathlib import Path
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time


EPOCH = 1798400000000
HOUR = 3600000


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def populate(db, schema, root, files, rounds, trees):
    tables, indexes = schema.split('CREATE INDEX', 1)
    db.executescript(tables)
    db.executescript('PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA cache_size=-1600000;')
    q = db.execute
    paths = [f'test/f{j:05}.test.ts' for j in range(files)]
    db.executemany("INSERT INTO checks VALUES(?,?,'',?,?,?,1,1,0,?)", (
        (18*j+k+1, 'test' if k else 'file', p, f'case {k}' if k else '', p, EPOCH)
        for j, p in enumerate(paths) for k in range(18)))
    roots = [root] + [root.parent / f'gone{x}' for x in range(trees - 1)]
    ids = [digest(str(p))[:16] for p in roots]
    db.executemany("INSERT INTO test_files VALUES('',?,'[]',1,'static',?,?)",
                   ((p, EPOCH, ids[0]) for p in paths))
    for i, (path, wt) in enumerate(zip(roots, ids)):
        q('INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES(?,?,?,?,?)',
          (wt, str(path), str(root / '.git'), i == 0, EPOCH))
        q("INSERT INTO revisions VALUES(?,1,?,NULL,0,'watch','[]')", (wt, EPOCH))
        n = rounds - 1 if not i else i % rounds
        db.executemany("INSERT INTO test_file_keys VALUES(?,'',?,?,1,NULL)",
                       ((wt, p, digest(f'{n}/{p}')) for p in paths))
        q("""INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,origin_kind,duration_ms)
             SELECT ?,id,'pass','current',1,'own',1.0 FROM checks""", (wt,))
        q('INSERT INTO state_born(worktree_id,check_id) SELECT ?,id FROM checks', (wt,))
    q('CREATE TEMP TABLE batch(j INTEGER PRIMARY KEY, key TEXT, run TEXT)')

    def add(n):
        q('DELETE FROM batch')
        db.executemany('INSERT INTO batch VALUES(?,?,?)', (
            (j, digest(f'{n}/{p}'), digest(f'run{n}/{j//10}')[:32]) for j, p in enumerate(paths)))
        wt = ids[0 if n == rounds - 1 else 1 + n % (trees - 1)]
        at = EPOCH + n * HOUR
        q("INSERT INTO runs SELECT DISTINCT run,?,1,'[]',NULL,'',?,?,'completed' FROM batch",
          (wt, at, at+100))
        q("""INSERT INTO results SELECT c.id,b.key,'pass',1.0,c.test_path,1,1,NULL,NULL,?,1,?,0,b.run,?,?
             FROM checks c CROSS JOIN batch b ON b.j=(c.id-1)/18 ORDER BY c.id""",
          (wt, digest('commit'+str(n))[:40], at, at))

    # Retire old rounds, reuse pages, then scatter gaps in early rounds of history.
    for n in range(-rounds//5, rounds-2):
        add(n)
    db.executescript('CREATE INDEX' + indexes)
    q('DELETE FROM results WHERE recorded_at < ?', (EPOCH,))
    q('DELETE FROM runs WHERE started_at < ?', (EPOCH,))
    for n in range(rounds-2, rounds):
        add(n)
    q('DELETE FROM results WHERE recorded_at < ? AND (check_id-1)/180%5=3',
      (EPOCH + (rounds//4)*HOUR,))
    q("INSERT INTO meta VALUES('dev.upgrade.032-1108','1')")
    db.commit()
    q('PRAGMA journal_mode=WAL')
    print(files, rounds, trees, 'results', q('SELECT count(*) FROM results').fetchone()[0],
          'free pages', q('PRAGMA freelist_count').fetchone()[0], flush=True)
    return ids[0]


def fail(db, wt, count):
    keys, producers = {}, {}
    rows = db.execute("""SELECT c.id,r.key,r.run_id,r.recorded_at,r.commit_sha,c.test_path
        FROM checks c JOIN test_file_keys t ON t.project=c.project AND t.path=c.test_path
        JOIN results r ON r.check_id=c.id AND r.key=t.key
        WHERE c.kind='file' AND t.worktree_id=? ORDER BY c.id LIMIT ?""", (wt, count))
    for cid, key, run, at, sha, path in rows.fetchall():
        identity = f'file\0\0{path}\0'
        keys[identity] = key
        producers[identity] = {'runId': run, 'recordedAt': at}
        db.execute("UPDATE results SET outcome='fail',fingerprint='fixture' WHERE check_id=? AND key=?",
                   (cid, key))
        db.execute("""UPDATE known_states SET outcome='fail',commit_sha=?,summary='fixture failed',
                   fingerprint='fixture' WHERE worktree_id=? AND check_id=?""", (sha, wt, cid))
    for prefix, values in [('failure-keys:', keys), ('failure-producers:', producers)]:
        db.execute('INSERT OR REPLACE INTO meta VALUES(?,?)', (prefix + wt, json.dumps(values)))
    db.commit()


def measure(root, binaries, count, files, samples=8):
    reference = None
    times = {b: [] for b in binaries}
    for i in range(-1, samples):  # warm up each binary once
        for binary in binaries[::1 if i % 2 == 0 else -1]:
            start = time.perf_counter()
            output = subprocess.check_output([binary, 'status', '--json'], cwd=root)
            elapsed = (time.perf_counter() - start) * 1000
            if reference is None:
                reference = output
                status = json.loads(output)
                assert status['counts']['current'] == files * 18
                assert len(status['knownFailures']) == count
                assert all('recorded' in f for f in status['knownFailures'])
            assert output == reference, (binary, i, count)
            if i >= 0:
                times[binary].append(elapsed)
    for binary, values in times.items():
        print(count, binary.name, 'median ms', round(statistics.median(values), 3),
              [round(x, 3) for x in values], flush=True)


if __name__ == '__main__':
    schema = Path(sys.argv[1]).read_text().split('-- database: code.sqlite')[0]
    binaries = [Path(p).resolve() for p in sys.argv[2:]]
    assert binaries
    os.environ['SQUEAL_TEST_NOW_MS'] = str(EPOCH + 100 * HOUR)
    for files, rounds, trees, counts in [
        (50, 2, 3, [0, 1, 50]), (500, 10, 6, [0, 10, 500]),
        (2550, 82, 76, [0, 10, 1000, 2550]),
    ]:
        with tempfile.TemporaryDirectory() as tmp:
            os.environ['HOME'] = tmp
            root = Path(tmp) / 'main'
            subprocess.run(['git', 'init', '-q', root], check=True)
            store = root / '.git/squeal/store.sqlite'
            store.parent.mkdir()
            db = sqlite3.connect(store)
            wt = populate(db, schema, root, files, rounds, trees)
            print('bytes', store.stat().st_size, flush=True)
            for count in counts:
                fail(db, wt, count)
                measure(root, binaries, count, files)
            db.close()
