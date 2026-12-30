"""Worktrees share one used store. Compare the same two edit rounds, then one edit at a time."""
from concurrent.futures import ThreadPoolExecutor
import math, shutil, threading
from observe import *

LIMITS = dict(start=dict(rows=1.5, wchar=2.1, total_cpu_s=1.5, daemon_pss=1.5, total_pss=1.5, silent=1.1, answer_s=1.1),
              edit=dict(rows=1.5, wchar=1.5, total_cpu_s=1.5), block_edit=False)
STEAL = 5; DURATION = 1200

def compare(stable, beta, note, other=(), phase='start'):
    ratio = {k: round(beta[k] / x, 3) if x else 'inf' if beta[k] else '-' for k, x in stable.items() if isinstance(beta.get(k), (int, float)) and isinstance(x, (int, float))}
    note.append(f'stable {stable} beta {beta} ratio {ratio}')
    # A bad arm invalidates both steps, including edits after an incomplete start.
    if any(not x or x.get('keyed_min', FILES) <= 2000 or x.get('states_min', FILES) < FILES or x.get('timeout') or x.get('oom') or x['steal_pct'] > STEAL for x in (stable, beta, *other)):
        raise ValueError('incomplete arm, OOM or excessive CPU steal')
    for a, b in [(stable, beta)] + ([other] if other else []):
        if abs(b['tests'] - a['tests']) * 10 > a['tests']:
            raise ValueError('unequal test workload')
    limits = LIMITS[phase]
    if phase == 'start':
        record('Start logical bytes (032-1162)', 'MEASURED', detail=f"stable {stable['wchar']} beta {beta['wchar']} ratio {ratio['wchar']} limit {limits['wchar']}")
    over = [k for k, limit in limits.items() if k in stable and beta[k] > limit * stable[k]]
    check(not over, f'above limit: {over}')

def counters(db):
    """Count committed changes, including rewrites to the same value. Only on the disposable arm copy."""
    tables = db.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%'").fetchall()
    db.execute('create table load_count(n integer)'); db.execute('insert into load_count values(0)')
    for i, (table,) in enumerate(tables):
        for op in ('insert', 'update', 'delete'):
            db.execute(f'create trigger count_{i}_{op} after {op} on "{table}" begin update load_count set n=n+1; end')

def changed(stable, pins):
    if stable:
        return store('select n from load_count')[0][0]
    # Native validates the schema. Its shipping client exposes committed SQLite changes (bench/bridge.mjs).
    script = '''import {stats} from "./socket.mjs";
        const s = await stats(JSON.parse(process.argv[1]));
        console.log(JSON.stringify([s.server,s.writers.main.committedChanges]));'''
    server, rows = json.loads(run(native / 'current/shims/client', 'node', '--input-type=module', '-e', script, json.dumps(pins)))
    if pins.setdefault('server', server) != server or not isinstance(rows, int):
        raise ValueError('lost daemon writer counters')
    return rows

def steal():
    return int(P('/proc/stat').read_text().splitlines()[0].split()[8]) / os.sysconf('SC_CLK_TCK')

def family(ps, roots):
    if any(pid not in ps or ps[pid][1] != start for pid, start in roots.items()):
        raise ValueError('daemon changed during CPU measurement')
    tree = set(roots)
    while more := {pid for pid, (parent, *_) in ps.items() if parent in tree} - tree:
        tree.update(more)
    return {pid: ps[pid] for pid in tree}

def cpu_ticks(tree, roots):
    """Live descendants plus waited CPU at each level, not a sum across samples."""
    daemon = sum(tree[p][2] for p in roots)
    return daemon, sum(own + waited for _, _, own, waited in tree.values()) - daemon

def cpu_snapshot(roots):
    # A child can move into its parent's waited ticks during a scan. Require
    # the same family and waited ticks twice. Running ticks may advance.
    previous = None
    for _ in range(8):
        ps = {}
        for p in P('/proc').glob('[0-9]*'):
            with contextlib.suppress(FileNotFoundError, ProcessLookupError):
                st = (p / 'stat').read_bytes().rsplit(b')', 1)[1].split()
                ps[int(p.name)] = (int(st[1]), int(st[19]), sum(map(int, st[11:13])), sum(map(int, st[13:15])))
        tree = family(ps, roots)
        stamp = {pid: (parent, start, waited) for pid, (parent, start, _, waited) in tree.items()}
        if stamp == previous:
            return cpu_ticks(tree, roots)
        previous = stamp
    raise ValueError('unstable CPU measurement')

class Meter:
    def __init__(s):
        s.open = {}; s.daemons = {}; s.lock = threading.Lock(); s.longest = 0
        s.wchar = s.peak = s.all = s.hosts = s.hooks = 0; s.busy = set()
    def sample(s):
        """One clone daemon or several engines and a store process. PSS in bytes, including their helpers separately."""
        roots = (b'daemon', b'store-process', b'--serve-live-inherited', b'--serve-live')
        s.wchar = 0
        total = daemon = hosts = hooks = 0
        for p in P('/proc').glob('[0-9]*'):
            with contextlib.suppress(FileNotFoundError, ProcessLookupError, PermissionError):
                args = (p / 'cmdline').read_bytes().split(b'\0')
                # The native daemon clears HOME. Match its serve argument and the trial common dir as in bench/processes.mjs.
                live = len(args) > 2 and args[1] in roots[2:] and args[2] == bytes(A / '.git')
                if not live and f'HOME={H}\0'.encode() not in (p / 'environ').read_bytes():
                    continue
                kb = re.search(rb'^Pss:\s+(\d+)', (p / 'smaps_rollup').read_bytes(), re.M)
                if not kb:
                    continue
                size = int(kb[1]) * 1024; total += size
                if not any(x in args for x in roots):
                    if b'runner-host' in args or any(x.endswith(b'/runner-host.mjs') for x in args):
                        hosts += size
                    elif any(b'/hooks/' in x or b'session-start' in x or b'post-tool-batch' in x for x in args):
                        hooks += size
                    continue
                daemon += size
                stat = (p / 'stat').read_bytes().rsplit(b')', 1)[1].split()
                written = int(re.search(r'wchar: (\d+)', (p / 'io').read_text())[1])
                s.daemons.setdefault(int(p.name), int(stat[19]))
                s.wchar += written
        s.hosts = max(s.hosts, hosts); s.hooks = max(s.hooks, hooks)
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
            if s.busy or t >= next_sample:
                with s.lock:
                    s.sample(); next_sample = t + 1

# Outside the fixture's test closures. In particular .mjs would select a repository-wide policy test.
INPUT = 'beta-load.mts'
FILES = 2471

def settled(keys):
    # Native leaves the 140 manual browser files listed without keys.
    wanted = '(' + ','.join('?' for _ in keys) + ')'
    return store(f'select worktree_id,count(key) from test_file_keys where worktree_id in {wanted} group by 1 '
                 "having count(*)=? and count(pending)=0 and count(key)>=? and sum(key is null and project not like '%e2e%')=0", *keys, FILES, FILES-140)

def wait_for(test, end, why, interval=.5):
    while not test():
        if now() >= end:
            raise TimeoutError(why)
        sleep(interval)

def play(trees, stable, pool, meter, b, c):
    """Lookup-only. Confirm the exact edited blob on a watch revision, with the full selection still listed."""
    root = W / 'stable' if stable else plugin
    for w in trees:
        sessions[w] = str(uuid.uuid4()); files[w] = INPUT; titles[w] = 'beta-load'
        (w / INPUT).write_text("export const title = 'initial'\n")
    t = now(); start = int(time.time()*1000); stolen = steal(); kills = oom(); end = t + DURATION
    keys = [hashlib.sha256(str(w).encode()).hexdigest()[:16] for w in trees]
    common = str(A / '.git')
    pins = dict(common=common, clone=hashlib.sha256(common.encode()).hexdigest()[:16], version=release['version'])
    def hooks(kind):
        def fire(w):
            if kind == 'SessionStart':
                sleep(max(0, t + 50 * trees.index(w)/(len(trees)-1) - now()))
            meter.busy.add(w)
            try:
                return event(w, kind, root=root, answer=True)
            finally:
                meter.busy.remove(w)
        answers = list(pool.map(fire, trees))
        b['silent'] += answers.count(False)
        b['late'] += sum(spent[w][-1][1] > LIMIT for w in trees)
    def listed():
        rows = settled(keys)
        for k, n in rows:
            keyed[k] = n; ready.setdefault(keys.index(k), round(now()-t, 2))
        return len(rows) == len(trees)
    def edit(group, index, times):
        expected = {}
        for w in group:
            (w / INPUT).write_text(f'export const n = {index}\n')
            expected[keys[trees.index(w)]] = run(w, 'git', 'hash-object', INPUT).strip()
        if index < 3:
            hooks('PostToolBatch')
        else:
            c['withdrawn'].append(0)
        def answered():
            for k, blob in expected.items():
                i = keys.index(k)
                if index >= 3:
                    left = store('select count(key) from test_file_keys where worktree_id=?', k)[0][0]
                    c['withdrawn'][-1] = max(c['withdrawn'][-1], keyed[k]-left)
                if i not in times and store("select 1 from revisions r,json_each(r.changes) j where r.worktree_id=? and r.created_at>=? "
                        "and r.trigger!='start' and j.value->>'path'=? and j.value->>'newHash'=?", k, start, INPUT, blob):
                    times[i] = round(now()-t, 2)
            return len(times) == len(expected) and listed()
        wait_for(answered, end, f'edit {index}', .05 if index >= 3 else .5)
    def snapshot(out, n=1):
        with meter.lock:
            meter.sample()
            cpu, children = cpu_snapshot(meter.daemons)
            written = meter.wchar
        scale = os.sysconf('SC_CLK_TCK') * n
        if children < child_ticks or cpu < ticks:
            raise ValueError('CPU counters moved backwards')
        total = store("select count(*) from results r indexed by results_by_time cross join checks c on c.id=r.check_id where r.recorded_at>=? and c.kind='test'", start)[0][0]
        rows = changed(stable, pins) if 'timeout' not in b or stable else None; seconds = now()-t; loss = steal()-stolen
        out.update(seconds=round(seconds, 3), tests=total-tests, rows=(rows-changes)/n if rows is not None else None,
                   cpu_s=(cpu-ticks)/scale, children_cpu_s=(children-child_ticks)/scale, total_cpu_s=(cpu-ticks+children-child_ticks)/scale,
                   wchar=(written-chars)/n, daemon_pss=meter.peak, total_pss=meter.all, hosts_pss=meter.hosts, hooks_pss=meter.hooks, oom=oom()-kills, steal_s=round(loss, 2), steal_pct=round(100*loss/(os.cpu_count()*seconds), 3))
        return total, rows, cpu, children, written
    ready = {}; keyed = {}; b.update(ready=ready, first={}, second={}); tests = changes = ticks = child_ticks = chars = 0
    try:
        hooks('SessionStart'); b['start_silent'] = b['silent']
        if max(spent[w][-1][0] for w in trees) - start > 60000:
            raise ValueError('starts spread beyond one minute')
        # A SessionStart may run out of time before registration. Give both arms the same next three hooks.
        for deadline in (120, 180, 240):
            with contextlib.suppress(TimeoutError):
                wait_for(listed, t+deadline, 'initial listing')
            hooks('PostToolBatch')
        wait_for(listed, end, 'listing')
        b['keyed_min'] = min(keyed.values()); log('Ready', stable, ready, b['keyed_min'])
        if stable and any(store('select daemon_version from worktrees where id=?', k) != [(STABLE,)] for k in keys):
            raise ValueError('wrong serving version')
        for i, times in enumerate((b['first'], b['second']), 1):
            edit(trees, i, times); log('Round', i, times)
        b['answer_s'] = round(now() - t, 3)
        sleep(5); wait_for(listed, end, 'still busy')
    except TimeoutError as e:
        b['timeout'] = str(e)
    tests, changes, ticks, child_ticks, chars = snapshot(b)
    b['lock_ms'] = round(1000*meter.longest)
    states = [store("select count(*),count(*) filter(where validity='current') from known_states where worktree_id=?", k)[0] for k in keys]
    b['states_min'], b['current_min'] = map(min, zip(*states))
    log('Burst', stable, b)
    if 'timeout' in b:
        return
    if not ticks or not chars or not meter.peak:
        raise ValueError('missing daemon counters')
    meter.peak = meter.all = meter.hosts = meter.hooks = 0
    t = now(); stolen = steal(); kills = oom(); c.update(edits=0, withdrawn=[], keyed_min=min(keyed.values()))
    with no_oom(c):
        try:
            for i in range(10):
                edit([trees[i % len(trees)]], i+3, {}); sleep(3); wait_for(listed, end, 'edit did not settle')
                c['edits'] += 1
        except TimeoutError as e:
            c['timeout'] = str(e)
        snapshot(c, max(1, c['edits'])); log('Single', stable, c)

def many(mine):
    """Every arm gets the same sanitized, offline store. Never run this beside the ordinary check."""
    import prepare, seed
    trees = [R / x for x in 'cdefghijkl'[:opt.trees]]; base = W / 'original'; stable_root = W / 'stable'
    def setup(w):
        run(w, 'pnpm', 'install', '--offline', '--frozen-lockfile', '--ignore-scripts')
    both = {}
    with step('Many worktrees', duration=lambda elapsed: elapsed-singles(both)) as note, no_oom(), ThreadPoolExecutor(11) as pool:
        if STABLE != '0.1.812':
            raise ValueError('comparison needs stable 0.1.812')
        stable_root.mkdir()
        run(stable_root, 'tar', 'xf', IN / 'stable.tar', '--strip-components=2', 'plugins/claude-code')
        for w in trees:
            run(A, 'git', 'worktree', 'add', '-q', '--detach', w, PIN)
        list(pool.map(setup, trees))
        G.rename(base)
        for stable in ([True, False] if int(release['version'].split('.')[-1]) % 2 == 0 else [False, True]):
            for w in trees: prepare.links(w)
            run(W, 'cp', '-a', '--reflink=auto', base, G)
            with contextlib.closing(sqlite3.connect(G / 'store.sqlite')) as db, db:
                seed.histories(db, trees)
                db.execute("insert or replace into meta values('prune:last-at',?)", (str(int(time.time()*1000)),))
                if stable: counters(db)
            b = dict(silent=0, late=0); c = {}; both[stable] = (b, c)
            log('Arm', stable)
            cmd = ['node', stable_root / 'dist/cli/squeal.mjs'] if stable else [cli]
            meter = Meter(); done = threading.Event(); watcher = pool.submit(meter.watch, done)
            try:
                play(trees, stable, pool, meter, b, c)
            finally:
                done.set()
                stops = list(pool.map(lambda w: run(w, *cmd, 'stop', '--until-start', expect=None), trees))
                log('Nonzero stops', sum(p.returncode != 0 for p in stops))
                live = roots()
                wait_for(lambda: not mine() and not lifetime() and not any(locked(live[str(w)]) for w in trees if str(w) in live), now()+180, 'still serving')
                watcher.result()
            shutil.rmtree(G)
        base.rename(G)
        note.append(f'first {"stable" if next(iter(both)) else "beta"}')
        compare(both[True][0], both[False][0], note, (both[True][1], both[False][1]))
    cost_per_edit(both)
    return not base.exists()

def singles(both): return sum(c.get('seconds', 0) for b, c in both.values())

def cost_per_edit(both):
    with step('Cost per edit', duration=lambda _: singles(both), fail_required=LIMITS['block_edit']) as note:
        for arm in [True, False]:
            c = both.get(arm, ({}, {}))[1]
            if c.get('edits') != 10 or any(c.get(k) is None or not math.isfinite(c[k]) or c[k] <= 0 for k in LIMITS['edit']):
                raise ValueError(f'incomplete edit measurements: {both}')
        compare(both[True][1], both[False][1], note, (both[True][0], both[False][0]), phase='edit')
