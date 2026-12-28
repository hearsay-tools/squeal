"""Independent busy-store comparison and drawn live lifecycle races. GitHub only."""
import collections
import json
import os
import pathlib
import random
import signal
import socket
import sqlite3
import statistics
import subprocess
import tempfile
import threading
import time

P = pathlib.Path
BASE = P('/tmp/review-r2')
TMP = P(tempfile.mkdtemp(prefix='ps-r2-', dir=BASE))
home = TMP / 'home'
runtime = TMP / 'run'
home.mkdir()
runtime.mkdir()
env = {k: v for k, v in os.environ.items() if k in ('PATH', 'LD_LIBRARY_PATH')}
env.update(HOME=str(home), TMPDIR=str(TMP), XDG_RUNTIME_DIR=str(runtime),
           GIT_NO_REPLACE_OBJECTS='1',
           SQUEAL_RUNNER_HOST=str(P(os.environ['GITHUB_WORKSPACE']) / 'plugins/claude-code/dist/cli/squeal.mjs'))
install = home / 'versions/0.2.0-beta.242/bin'
install.mkdir(parents=True)
exe = install / 'squeal'
exe.symlink_to(BASE / 'head-bin')
children = []
halt = threading.Event()
writer_thread = None
writer_errors = []
writes = []
phase = ['idle']
answers = []
race_answers = []
results = {}


def emit(label, value):
    print(label + ' ' + json.dumps(value, separators=(',', ':')), flush=True)


def cmd(args, cwd=TMP, ok=True, timeout=15):
    out = subprocess.run([str(x) for x in args], cwd=cwd, env=env,
                         capture_output=True, text=True, timeout=timeout)
    if ok and out.returncode:
        raise AssertionError((list(map(str, args)), out.returncode, out.stdout, out.stderr))
    return out


def wait(predicate, label):
    by = time.monotonic() + 20
    while not predicate():
        if time.monotonic() > by:
            raise AssertionError('timeout: ' + label)
        time.sleep(.005)


def repo(name, n):
    root = TMP / name
    root.mkdir()
    cmd(['git', 'init', '-q', root])
    (root / 'squeal.config.json').write_text('{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}')
    cmd(['git', 'add', '.'], root)
    cmd(['git', '-c', 'user.name=probe', '-c', 'user.email=probe@example.org', 'commit', '-qm', 'init'], root)
    roots = [root]
    for i in range(1, n):
        target = TMP / (name + '-trees') / ('w' + str(i))
        target.parent.mkdir(exist_ok=True)
        cmd(['git', 'worktree', 'add', '-q', '-b', 'probe' + str(i), target], root)
        roots.append(target)
    return root, roots


def launch(root):
    with open(TMP / 'daemon.log', 'a') as log:
        p = subprocess.Popen([str(exe), '--serve-live', str(root / '.git')],
                             cwd=root, env=env, stdout=log, stderr=log)
    children.append(p)
    wait(lambda: any(runtime.rglob('*.sock')) and p.poll() is None, 'daemon socket')
    def ready():
        # A published socket can still greet us as starting. Registration is
        # only fixture setup; wait for its actual readiness rather than retry
        # a product ps result or guess a startup sleep.
        for path in runtime.rglob('*.sock'):
            try:
                with socket.socket(socket.AF_UNIX) as stream:
                    stream.settimeout(.2)
                    stream.connect(str(path))
                    def exact(n):
                        data = b''
                        while len(data) < n:
                            part = stream.recv(n-len(data))
                            if not part:
                                raise EOFError()
                            data += part
                        return data
                    size = int.from_bytes(exact(4), 'big')
                    greeting = json.loads(exact(size))
                    if 'ready' in str(greeting).lower():
                        return True
            except (OSError, EOFError, ValueError):
                pass
        return False
    wait(ready, 'daemon ready greeting')
    return p


def stop_process(p):
    if p.poll() is None:
        p.send_signal(signal.SIGCONT)
        p.kill()
    p.wait(timeout=10)
    for path in runtime.rglob('*.sock'):
        path.unlink(missing_ok=True)


def lockset(p):
    found = set()
    try:
        names = list((P('/proc') / str(p.pid) / 'fd').iterdir())
    except FileNotFoundError:
        return found
    for fd in names:
        try:
            path = os.readlink(fd)
            info = (fd.parent.parent / 'fdinfo' / fd.name).read_text()
        except (FileNotFoundError, ProcessLookupError):
            continue
        if '/squeal/locks/' in path and path.endswith('.sqlite'):
            if any(line.startswith('lock:') and 'POSIX' in line and 'WRITE' in line and '->' not in line for line in info.splitlines()):
                found.add(path)
    return found


def stored(root, roots):
    try:
        with sqlite3.connect('file:' + str(root / '.git/squeal/store.sqlite') + '?mode=ro', uri=True) as db:
            names = {row[0] for row in db.execute('select root from worktrees')}
        return set(map(str, roots)) <= names
    except sqlite3.Error:
        return False


def sample(p, binary):
    began = time.monotonic()
    out = cmd([binary, 'ps', '--json', '--full'], ok=False, timeout=5)
    elapsed = (time.monotonic() - began) * 1000
    assert out.returncode in (0, 1), (out.returncode, out.stderr)
    parsed = json.loads(out.stdout)
    ds = [d for r in parsed['repositories'] for d in r['daemons'] if d['pid'] == p.pid]
    assert len(ds) == 1, parsed
    return ds[0], parsed['unknown'], elapsed, out.returncode


def stats(values):
    values = sorted(values)
    return {'n': len(values), 'median_ms': statistics.median(values),
            'p95_ms': values[int(.95 * (len(values)-1))], 'max_ms': max(values)} if values else {'n': 0}


try:
    root, roots = repo('many', 40)
    p = launch(root)
    served = roots[:32]
    for i, target in enumerate(served):
        cmd([exe, 'daemon', target], target)
        wait(lambda: stored(root, served[:i+1]), 'registration ' + str(i))
    wait(lambda: len(lockset(p)) == 32, '32 held locks')
    p.send_signal(signal.SIGSTOP)
    # Confirm the target actually stopped, not merely that the signal was sent.
    wait(lambda: (P('/proc')/str(p.pid)/'stat').read_text().split(') ')[1].startswith('T'), 'SIGSTOP state')
    store = root / '.git/squeal/store.sqlite'
    with sqlite3.connect(store, timeout=3) as db:
        ids = dict(db.execute('select root,id from worktrees'))
        db.execute('delete from test_file_keys')
        for target in served:
            db.executemany("insert into test_file_keys(worktree_id,project,path,key,revision,pending) values (?,'probe',?,'k',1,'queued')",
                           ((ids[str(target)], f'f{k}.test.cjs') for k in range(3125)))
        db.commit()
    expected = sorted(map(str, served))
    emit('B_INPUT', {'known_roots': expected, 'pending_each': 3125, 'running_each': 0, 'pending_sum': 100000, 'served': 32, 'resting': 8, 'stopped': True})
    initial, unknown, _, _ = sample(p, exe)
    assert sorted(w['root'] for w in initial['worktrees']) == expected, (initial, unknown)
    assert initial['work']['pending'] == 100000, initial

    def writer():
        conn = sqlite3.connect(store, timeout=1)
        try:
            k = 0
            while not halt.is_set():
                before = time.monotonic()
                label = phase[0]
                conn.execute("insert or replace into meta(key,value) values ('review-writer',?)", (str(k),))
                conn.commit()
                writes.append((label, (time.monotonic()-before)*1000))
                k += 1
                halt.wait(.001)
        except Exception as error:
            writer_errors.append(repr(error))
        finally:
            conn.close()

    writer_thread = threading.Thread(target=writer, daemon=True)
    writer_thread.start()
    binaries = {'original': BASE/'original-bin', 'failed': BASE/'failed-bin', 'head': exe}
    for pair in range(50):
        order = ['failed', 'head', 'original'] if pair % 2 == 0 else ['original', 'head', 'failed']
        for label in order:
            phase[0] = label
            d, unknown, elapsed, code = sample(p, binaries[label])
            got = d.get('worktrees')
            known = got is not None
            names = sorted(w['root'] for w in got) if known else None
            per_root_ok = known and all((w['pending'], w['running']) == (3125, 0) for w in got)
            correct = names == expected and per_root_ok and d['work']['pending'] == 100000 and d['work']['running'] == 0
            answer = {'pair': pair, 'version': label, 'ms': elapsed, 'exit': code,
                      'expected_count': 32, 'expected_pending': 100000,
                      'correct': correct, 'roots': names, 'work': d['work'], 'unknown': unknown,
                      'per_root': got, 'missing': sorted(set(expected)-set(names or []))}
            answers.append(answer)
            emit('B_ANSWER', answer)
    halt.set()
    writer_thread.join(timeout=3)
    assert not writer_thread.is_alive() and not writer_errors, writer_errors
    results['B'] = {label: {'ps': stats([a['ms'] for a in answers if a['version'] == label]),
                           'correct': sum(a['correct'] for a in answers if a['version'] == label),
                           'unknown': sum(a['roots'] is None for a in answers if a['version'] == label),
                           'exits': dict(collections.Counter(a['exit'] for a in answers if a['version'] == label)),
                           'writes': stats([ms for version, ms in writes if version == label])}
                    for label in binaries}
    emit('B_SUMMARY', results['B'])
    stop_process(p)

    # Fresh clone: one permanently served sentinel plus one transitioning root.
    root, roots = repo('races', 2)
    target = roots[1]
    p = launch(root)
    cmd([exe, 'daemon', root], root)
    wait(lambda: stored(root, [root]), 'race sentinel registration')
    wait(lambda: len(lockset(p)) == 1, 'race sentinel lock')
    store = root / '.git/squeal/store.sqlite'
    rng = random.Random(1095)
    offsets = [rng.randrange(0, 201)/1000 for _ in range(20)]
    for mode in ('opening', 'closing', 'refused'):
        for draw, delay in enumerate(offsets):
            # First start/stop gives us its stable id and retained lock file.
            cmd([exe, 'daemon', target], target)
            wait(lambda: len(lockset(p)) == 2 and stored(root, roots), 'both settled')
            cmd([exe, 'stop', target], target)
            wait(lambda: len(lockset(p)) == 1, 'only sentinel after stop')
            with sqlite3.connect(store) as db:
                mapping = dict(db.execute('select root,id from worktrees'))
            target_lock = root / '.git/squeal/locks' / (mapping[str(target)]+'.sqlite')
            held_by_other = None
            if mode == 'closing':
                cmd([exe, 'daemon', target], target)
                wait(lambda: len(lockset(p)) == 2, 'before closing')
            elif mode == 'refused':
                held_by_other = sqlite3.connect(target_lock, timeout=1)
                held_by_other.execute('BEGIN EXCLUSIVE')
            action = {}
            error = []
            def transition():
                try:
                    time.sleep(delay)
                    args = [exe, 'stop', target] if mode == 'closing' else [exe, 'daemon', target, '--await-lock', '20']
                    out = cmd(args, target, ok=False, timeout=8)
                    action.update(exit=out.returncode, stdout=out.stdout, stderr=out.stderr)
                except Exception as problem:
                    error.append(repr(problem))
            before = lockset(p)
            thread = threading.Thread(target=transition, daemon=True)
            thread.start()
            try:
                d, unknown, elapsed, code = sample(p, exe)
            finally:
                thread.join(timeout=10)
                if held_by_other is not None:
                    held_by_other.rollback()
                    held_by_other.close()
            assert not thread.is_alive() and not error, error
            after = lockset(p)
            got = d['worktrees']
            names = {w['root'] for w in got} if got is not None else None
            allowed = {str(root)} if mode == 'refused' else set(map(str, roots))
            correct = names is None and bool(unknown) and d['work']['pending'] is None and d['work']['running'] is None
            if names is not None:
                correct = str(root) in names and names <= allowed
                # When a root is held throughout the whole call, it cannot vanish silently.
                if len(before) == len(after) == 2:
                    correct = correct and str(target) in names
            row = {'mode': mode, 'draw': draw, 'delay_ms': delay*1000, 'before_locks': sorted(before),
                   'after_locks': sorted(after), 'roots': sorted(names) if names is not None else None,
                   'work': d['work'], 'unknown': unknown, 'correct': correct, 'ps_ms': elapsed, 'ps_exit': code,
                   'action': action}
            race_answers.append(row)
            emit('RACE_ANSWER', row)
    results['races'] = {'n': len(race_answers), 'correct': sum(a['correct'] for a in race_answers),
                        'by_mode': dict(collections.Counter(a['mode'] for a in race_answers))}
    emit('RACE_SUMMARY', results['races'])
    assert all(a['correct'] for a in answers if a['version'] == 'head'), 'repaired head returned incorrect B answers'
    assert all(a['correct'] for a in race_answers), 'lifecycle race returned a false set'
finally:
    # Stop and join before every exit, including a failed correctness assertion.
    halt.set()
    if writer_thread is not None:
        writer_thread.join(timeout=3)
    for child in children:
        if child.poll() is None:
            stop_process(child)
    (BASE/'busy-answers.json').write_text(json.dumps(answers, indent=2))
    (BASE/'race-answers.json').write_text(json.dumps(race_answers, indent=2))
    (BASE/'writer-times.json').write_text(json.dumps(writes))
    (BASE/'summary.json').write_text(json.dumps(results, indent=2))
