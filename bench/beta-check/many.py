"""Ten worktrees share one used store. Compare the same two edit rounds, then one edit at a time."""
from concurrent.futures import ThreadPoolExecutor
import shutil, threading
from observe import *

LIMITS = dict(rows=1.5, wchar=1.5, cpu_s=1.5, daemon_pss=1.5, total_pss=1.5, silent=1.1, answer_s=1.1)
STEAL = 5; DURATION = 1200

def compare(stable, beta, note):
    ratio = {k: round(beta[k] / x, 3) if x else 'inf' if beta[k] else '-' for k, x in stable.items() if k in beta and k in LIMITS}
    note.append(f'stable {stable} beta {beta} ratio {ratio}')
    if any(x.get('timeout') or x['steal_pct'] > STEAL for x in (stable, beta)):
        raise ValueError('incomplete arm or excessive CPU steal')
    if not stable['tests'] or abs(beta['tests'] - stable['tests']) * 10 > stable['tests']:
        raise ValueError('unequal or empty test workload')
    over = [k for k in LIMITS if k in stable and beta[k] > LIMITS[k] * stable[k]]
    check(not over, f'above limit: {over}')

def counters(db):
    """Count committed changes, including rewrites to the same value. Only on the disposable arm copy."""
    tables = db.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%'").fetchall()
    db.execute('create table load_count(n integer)'); db.execute('insert into load_count values(0)')
    for i, (table,) in enumerate(tables):
        for op in ('insert', 'update', 'delete'):
            db.execute(f'create trigger count_{i}_{op} after {op} on "{table}" begin update load_count set n=n+1; end')

def steal():
    return int(P('/proc/stat').read_text().splitlines()[0].split()[8]) / os.sysconf('SC_CLK_TCK')

class Meter:
    def __init__(s):
        s.open = {}; s.previous = {}; s.lock = threading.Lock(); s.longest = 0
        s.cpu = s.wchar = s.peak = s.all = 0
    def sample(s):
        """One clone daemon or several engines and a store process. PSS in bytes, including their helpers separately."""
        roots = (b'daemon', b'store-process', b'--serve-live-inherited', b'--serve-live')
        total = daemon = 0
        for p in P('/proc').glob('[0-9]*'):
            with contextlib.suppress(FileNotFoundError, ProcessLookupError, PermissionError):
                if f'HOME={H}\0'.encode() not in (p / 'environ').read_bytes():
                    continue
                args = (p / 'cmdline').read_bytes().split(b'\0')
                kb = re.search(rb'^Pss:\s+(\d+)', (p / 'smaps_rollup').read_bytes(), re.M)
                if not kb:
                    continue
                total += int(kb[1]) * 1024
                if not any(x in args for x in roots):
                    continue
                daemon += int(kb[1]) * 1024
                stat = (p / 'stat').read_text().rsplit(')', 1)[1].split()
                ticks = sum(map(int, stat[11:13])); written = int(re.search(r'wchar: (\d+)', (p / 'io').read_text())[1])
                key = (p.name, stat[19]); old, before = s.previous.get(key, (0, 0)); s.previous[key] = (ticks, written)
                s.cpu += ticks - old; s.wchar += written - before
        s.peak = max(s.peak, daemon); s.all = max(s.all, total)
    def watch(s, done):
        """As in bench/lock-watch.mjs: WAL writer byte, same PID across short gaps reads as one hold."""
        next_sample = 0
        while not done.wait(.02):
            t = now(); held = {}; inodes = set()
            for p in G.glob('*.sqlite-shm'):
                with contextlib.suppress(FileNotFoundError):
                    inodes.add(str(p.stat().st_ino))
            for line in P('/proc/locks').read_text().splitlines():
                m = re.fullmatch(r'\d+: (?:POSIX|OFDLCK)\s+ADVISORY\s+WRITE (-?\d+) \w+:\w+:(\d+) (\d+) (\d+|EOF)', line)
                if m and m[2] in inodes and int(m[3]) <= 120 and (m[4] == 'EOF' or int(m[4]) >= 120):
                    key = (m[1], m[2]); held[key] = s.open.get(key, t); s.longest = max(s.longest, t - held[key])
            s.open = held
            if t >= next_sample:
                with s.lock:
                    s.sample(); next_sample = t + .5

PROBE = 'scripts/beta-load.test.mjs'
INPUT = 'beta-load.mjs'

def wait_for(test, end, why):
    while not test():
        if now() >= end:
            raise TimeoutError(why)
        sleep(.5)

def play(trees, stable, pool, meter, b, c):
    """Lookup-only baseline; one short node:test imports the edited module and names its value."""
    root = W / 'stable' if stable else plugin
    for w in trees:
        sessions[w] = str(uuid.uuid4()); files[w] = INPUT; titles[w] = 'beta-load'
        (w / INPUT).write_text("export const title = 'initial'\n")
    t = now(); start = int(time.time()*1000); stolen = steal(); end = t + DURATION
    keys = [hashlib.sha256(str(w).encode()).hexdigest()[:16] for w in trees]
    wanted = '(' + ','.join('?' for _ in keys) + ')'
    def hooks(kind):
        answers = list(pool.map(lambda w: event(w, kind, root=root, answer=True), trees))
        b['silent'] += answers.count(False)
        b['late'] += sum(spent[w][-1][1] > LIMIT for w in trees)
    def listed():
        rows = store(f'select worktree_id,count(*) from test_file_keys where worktree_id in {wanted} group by 1', *keys)
        for k, n in rows:
            if n >= 2400:
                ready.setdefault(keys.index(k), round(now()-t, 2))
        return len(ready) == len(trees)
    def rest():
        return not store(f'select 1 from test_file_keys where worktree_id in {wanted} and pending is not null limit 1', *keys)
    def edit(group, index, times):
        names = {keys[trees.index(w)]: f'beta-load-{w.name}-{index}' for w in group}
        for w, title in zip(group, names.values()):
            (w / INPUT).write_text(f"export const title = '{title}'\n")
        if index < 3:
            hooks('PostToolBatch')
        def answered():
            rows = store("select r.worktree_id,c.full_name from results r indexed by results_by_time cross join checks c on c.id=r.check_id "
                         "join test_file_keys f on f.worktree_id=r.worktree_id and f.project=c.project and f.path=c.test_path and f.key=r.key "
                         "join known_states k on k.worktree_id=r.worktree_id and k.check_id=c.id "
                         "where r.recorded_at>=? and c.test_path=? and k.validity='current' and k.outcome='pass' and f.pending is null", start, PROBE)
            for k, title in rows:
                if k in names and names[k] in title:
                    times.setdefault(keys.index(k), round(now()-t, 2))
            return len(times) == len(names)
        wait_for(answered, end, f'edit {index}')
    def snapshot(out, n=1):
        with meter.lock:
            meter.sample(); cpu, written = meter.cpu, meter.wchar
        total = store("select count(*) from results r indexed by results_by_time cross join checks c on c.id=r.check_id where r.recorded_at>=? and c.kind='test'", start)[0][0]
        rows = store('select n from load_count')[0][0]; seconds = now()-t; loss = steal()-stolen
        out.update(seconds=round(seconds, 3), tests=total-tests, rows=(rows-changes)/n, cpu_s=(cpu-ticks)/os.sysconf('SC_CLK_TCK')/n,
                   wchar=(written-chars)/n, steal_s=round(loss, 2), steal_pct=round(100*loss/(os.cpu_count()*seconds), 3))
        return total, rows, cpu, written
    ready = {}; b.update(ready=ready, first={}, second={}); tests = changes = ticks = chars = 0
    try:
        hooks('SessionStart'); b['start_silent'] = b['silent']
        try:
            wait_for(listed, t+120, 'initial listing')
        except TimeoutError:
            hooks('PostToolBatch')
            wait_for(listed, end, 'listing')
        log('Ready', stable, ready)
        versions = store(f'select daemon_version from worktrees where id in {wanted}', *keys)
        if versions != [(STABLE if stable else release['version'],)] * len(keys):
            raise ValueError('wrong serving version')
        for i, times in enumerate((b['first'], b['second']), 1):
            edit(trees, i, times); log('Round', i, times)
        b['answer_s'] = round(now() - t, 3)
        wait_for(rest, end, 'still busy'); sleep(2)
    except TimeoutError as e:
        b['timeout'] = str(e)
    tests, changes, ticks, chars = snapshot(b)
    b.update(daemon_pss=meter.peak, total_pss=meter.all, lock_ms=round(1000*meter.longest))
    b['states_min'] = min(store('select count(*) from known_states where worktree_id=?', k)[0][0] for k in keys)
    log('Burst', stable, b)
    if 'timeout' in b:
        return
    if not ticks or not chars or not meter.peak:
        raise ValueError('missing daemon counters')
    t = now(); stolen = steal(); c['edits'] = 0
    try:
        for i in range(10):
            edit([trees[i % len(trees)]], i+3, {}); wait_for(rest, end, 'edit did not settle'); sleep(.6)
            c['edits'] += 1
    except TimeoutError as e:
        c['timeout'] = str(e)
    snapshot(c, max(1, c['edits'])); log('Single', stable, c)

def many():
    """Every arm gets the same sanitized, offline store. Never run this beside the ordinary check."""
    trees = [R / x for x in 'cdefghijkl']; base = W / 'original'; stable_root = W / 'stable'
    def setup(w):
        run(w, 'pnpm', 'install', '--offline', '--frozen-lockfile', '--ignore-scripts')
        (w / PROBE).write_text("import { test } from 'node:test'; import { title } from '../beta-load.mjs'; test(title, () => {});\n")
    both = {}
    with step('Many worktrees') as note, ThreadPoolExecutor(11) as pool:
        if STABLE != '0.1.812':
            raise ValueError('comparison needs stable 0.1.812')
        stable_root.mkdir()
        run(stable_root, 'tar', 'xf', IN / 'stable.tar', '--strip-components=2', 'plugins/claude-code')
        for w in trees:
            run(A, 'git', 'worktree', 'add', '-q', '--detach', w, PIN)
        list(pool.map(setup, trees))
        G.rename(base)
        for stable in ([True, False] if int(release['version'].split('.')[-1]) % 2 == 0 else [False, True]):
            run(W, 'cp', '-a', '--reflink=auto', base, G)
            with contextlib.closing(sqlite3.connect(G / 'store.sqlite')) as db, db:
                db.execute("insert or replace into meta values('prune:last-at',?)", (str(int(time.time()*1000)),))
                counters(db)
            b = dict(silent=0, late=0); c = {}; both[stable] = (b, c)
            log('Arm', stable)
            cmd = ['node', stable_root / 'dist/cli/squeal.mjs'] if stable else [cli]
            meter = Meter(); done = threading.Event(); watcher = pool.submit(meter.watch, done)
            try:
                play(trees, stable, pool, meter, b, c)
            finally:
                done.set()
                list(pool.map(lambda w: run(w, *cmd, 'stop', '--until-start', expect=None), trees))
                live = roots()
                wait_for(lambda: not lifetime() and not any(locked(live[str(w)]) for w in trees if str(w) in live), now()+60, 'still serving')
                watcher.result()
            shutil.rmtree(G)
        base.rename(G)
        note.append(f'first {"stable" if next(iter(both)) else "beta"}')
        compare(both[True][0], both[False][0], note)
    with step('Cost per edit') as note:
        if not all(both.get(i, ({}, {}))[1] for i in [True, False]):
            raise ValueError('no paired measurements')
        compare(both[True][1], both[False][1], note)
    return not base.exists()
