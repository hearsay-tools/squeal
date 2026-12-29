"""Compare release named status on private, daemonless stores (Linux, Python 3).

From rust/ in the candidate checkout, use two clean scratch directories:
  base=$(mktemp -d); out=$(mktemp -d)
  git worktree add --detach "$base" 81a980abab
  # Copy only the test harness to the base, not decision.rs:
  cp -r crates/squeal-cli/src/status_wait/decision_tests{,.rs} "$base/rust/crates/squeal-cli/src/status_wait/"
  build() { (
    cd "$1" && cargo build --locked --release -p squeal-cli && cp target/release/squeal "$out/cli-$2" &&
    cargo test --locked --release -p squeal-cli --bin squeal --no-run --message-format=json > "$out/$2.jsonl" &&
    cp "$(jq -r 'select(.executable != null and .target.name == "squeal") | .executable' "$out/$2.jsonl")" "$out/test-$2"
  ); }
  build "$base/rust" before && build . after
  taskset -c 0 python3 status-selection.py ../test/contracts/store/schema.sql "$out" before after
"""

import hashlib
import json
from pathlib import Path
import re
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time


def fixture(home, schema, files, failures):
    root = home / 'repo'
    root.mkdir()
    env = dict(HOME=str(home), TMPDIR=str(home), PATH='/usr/bin:/bin',
               SQUEAL_TEST_NOW_MS='1792929600000')

    def git(*args):
        return subprocess.check_output(['git', *args], cwd=root, env=env)

    git('init', '-q')
    (root / 'squeal.config.json').write_text('{"complexity":{"enabled":false},"coverage":{"enabled":false}}')
    paths = []
    for group in ['selected', 'other']:
        (root / group).mkdir()
        for i in range(files):
            path = f'{group}/f{i:05}.test.mjs'
            (root / path).write_text('// synthetic status fixture\n')
            paths.append(path)
    git('add', '.')
    git('-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', 'commit', '-qm', 'fixture')
    head = git('rev-parse', 'HEAD').decode().strip()
    blob = git('rev-parse', 'HEAD:' + paths[0]).decode().strip()  # every file is identical
    wt = hashlib.sha256(str(root).encode()).hexdigest()[:16]
    store = root / '.git/squeal'
    store.mkdir()
    db = sqlite3.connect(store / 'store.sqlite')
    db.executescript(schema)
    db.execute('INSERT INTO worktrees VALUES (?,?,?,1,1,NULL,NULL,NULL,NULL,NULL)', (wt, str(root), str(root / '.git')))
    db.execute('INSERT INTO revisions VALUES (?,7,1,?,0,?,?)', (wt, head, 'watch', '[]'))
    db.execute('INSERT INTO meta VALUES (?,?)', ('refinedRevision:' + wt, '7'))
    for i, path in enumerate(paths):
        db.execute('INSERT INTO test_file_keys VALUES (?,?,?,?,7,NULL)', (wt, '', path, f'key-{i}'))
        db.execute('INSERT INTO test_files VALUES (?,?,?,1,?,1,?)', ('', path, json.dumps([path]), 'static', wt))
        f = root / path
        s = f.stat()
        db.execute('INSERT INTO file_hashes VALUES (?,?,?,?,?,?,?)',
                   (wt, path, s.st_mtime*1000, s.st_ctime*1000, s.st_size, s.st_ino, blob))
        count = len(range(i-files, failures, files)) if i >= files else 0
        for j in range(max(count, 1)):
            check = db.execute('INSERT INTO checks VALUES (NULL,?,?,?,?,NULL,NULL,NULL,0,1)',
                               ('test', '', path, f'case {j}')).lastrowid
            db.execute('INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,summary) VALUES (?,?,?,?,7,?)',
                       (wt, check, 'fail' if count else 'pass', 'current', 'expected one' if count else None))
    db.commit()
    db.close()
    return root, env


def compare(versions, measure):
    samples = {v: {} for v in versions}
    for i in range(6 if len(versions) > 1 else 1):
        for v in (versions if i % 2 == 0 else versions[::-1]):
            for k, elapsed in measure(v).items():
                if i or len(versions) == 1:  # discard paired warmup
                    samples[v].setdefault(k, []).append(elapsed)
    for v, results in samples.items():
        for key, times in results.items():
            print(v, key, 'median', round(statistics.median(times), 3), times, flush=True)


def main(schema_path, binary_dir, *versions):
    schema = Path(schema_path).read_text().split('-- database: store.sqlite\n')[1].split('-- database:')[0]
    binaries = Path(binary_dir).resolve()

    def classify(v):
        text = subprocess.check_output([binaries / f'test-{v}', '::classify_scale', '--ignored', '--nocapture'], text=True)
        assert '1 passed' in text, text
        rows = re.findall(r'(classify [0-9]+ [0-9]+ (?:true|false)) ([0-9.]+) us', text)
        assert len(rows) == 6, text
        return {key + ' us': float(elapsed) for key, elapsed in rows}

    compare(versions, classify)
    for files, failures in [(1, 0), (100, 5), (500, 8500), (2700, 45900)]:
        with tempfile.TemporaryDirectory() as home:
            root, env = fixture(Path(home), schema, files, failures)
            outputs = {}

            def status(v):
                times = {}
                for path in ['selected/f00000.test.mjs', 'selected']:
                    start = time.perf_counter()
                    p = subprocess.run([binaries / f'cli-{v}', 'status', path], cwd=root, env=env,
                                       capture_output=True, timeout=120)
                    times[f'cli {files} {failures} {path} ms'] = round((time.perf_counter()-start)*1000, 3)
                    assert p.returncode == 3 and b'Named test files have no verdict' in p.stdout, p
                    expected = f'known failures {failures} (' if failures else 'known failures 0;'
                    assert expected.encode() in p.stdout, p.stdout[-500:]
                    count = files if path == 'selected' else 1
                    assert p.stdout.count(b'1 pass: selected/') == count, p.stdout[-500:]
                    assert outputs.setdefault(path, (p.stdout, p.stderr)) == (p.stdout, p.stderr), p.stdout[-500:]
                return times

            compare(versions, status)


if __name__ == '__main__':
    main(*sys.argv[1:])
