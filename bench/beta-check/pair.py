"""Run both versions on disposable store copies. Only a proven restore lets the ordinary trial start."""
from concurrent.futures import ThreadPoolExecutor
import math, shutil
import prepare, seed
from many import *

BASE = W / 'original'
STEPS = ('Many worktrees', 'Cost per edit')
RESTORE = 'Many worktrees: restore'
STOLEN = ('NOT MEASURED', 'excessive CPU steal')

def stamp():
    """The same files, not merely a store with the same number of rows."""
    def file(p):
        st = p.stat()
        return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns
    return {p: file(p) for p in (G, *G.rglob('*'))}, run(A, 'git', 'worktree', 'list', '--porcelain')

def quiet(mine, trees):
    keys = [hashlib.sha256(str(w).encode()).hexdigest()[:16] for w in trees]
    wait_for(lambda: not mine() and not lifetime() and not any(map(locked, keys)), now()+180, 'still serving')

def restore(mine, trees, before):
    quiet(mine, trees)
    if BASE.exists():
        if G.exists(): shutil.rmtree(G)
        BASE.rename(G)
    for w in trees:
        if w.exists():
            prepare.links(w)
            run(A, 'git', 'worktree', 'remove', '--force', w)
    prepare.links(B)
    if stamp() != before or any(run(w, 'git', 'status', '--porcelain') for w in (A, B)):
        raise RuntimeError('original store or worktrees changed')

def copy_store(trees, stable):
    for w in trees: prepare.links(w)
    run(W, 'cp', '-a', '--reflink=auto', BASE, G)
    with contextlib.closing(sqlite3.connect(G / 'store.sqlite')) as db, db:
        seed.histories(db, trees)
        db.execute("insert or replace into meta values('prune:last-at',?)", (str(int(time.time()*1000)),))
        if stable: counters(db)

def arm(pool, trees, stable, budget, b, c):
    with no_oom():
        copy_store(trees, stable)
    name = 'stable' if stable else 'beta'
    log('Arm', name)
    cmd = ['node', W / 'stable/dist/cli/squeal.mjs'] if stable else [cli]
    kills = oom(); meter = Meter(); done = threading.Event(); watcher = pool.submit(meter.watch, done)
    try:
        start = now()
        play(trees, stable, pool, meter, b, c, budget)
        if now()-start > budget: b['timeout'] = 'arm time limit'
    except (Product, TimeoutError) as e:
        b['failure'] = str(e) or type(e).__name__
    except Exception as e:
        b['error'] = f'{type(e).__name__}: {str(e)[:300]}'
    finally:
        done.set()
        try:
            watcher.result()
            meter.retire_missing()
        finally:
            if meter.ended:
                n = len(meter.ended); b['restart'] = f'{name} restarted {n} time' + ('s' if n != 1 else '')
                record('CPU: ' + b['restart'], 'NOT MEASURED', required=False)
            stops = list(pool.map(lambda w: run(w, *cmd, 'stop', '--until-start', expect=None), trees))
            log('Nonzero stops', sum(p.returncode != 0 for p in stops))
            killed = oom()-kills
            if killed: b['oom'] = killed

def incomplete(b, c):
    if why := b.get('failure') or b.get('timeout') or c.get('timeout'): return why
    if b.get('error'): return None
    if not b.get('answer_s'): return 'missing answer'
    if b.get('states_min', 0) < FILES or b.get('keyed_min', 0) <= 2000: return 'short list'
    if c.get('edits') != 10: return 'incomplete edits'
    if c.get('keyed_min', 0) <= 2000: return 'short list after edits'

def invalid(both):
    """A beta fault takes precedence over noisy numbers and even a missing baseline."""
    stable, beta = both[True], both[False]
    killed = lambda arm: any(x.get('oom') for x in arm)
    if killed(beta) and killed(stable): return 'ERROR', 'both versions hit OOM'
    if killed(beta): return 'FAIL', 'beta hit OOM'
    if why := beta[0].get('restart') or incomplete(*beta): return 'FAIL', 'beta: ' + why
    if beta[0].get('error'): return 'ERROR', beta[0]['error']
    if killed(stable): return 'NOT MEASURED', 'stable hit OOM'
    if stable[0].get('error'): return 'ERROR', stable[0]['error']
    if why := incomplete(*stable): return 'NOT MEASURED', 'stable: ' + why
    for b, c in both.values():
        for phase, data in [('start', b), ('edit', c)]:
            for k in LIMITS[phase]:
                if k == 'total_cpu_s' and b.get('restart') and data.get(k) is None: continue
                if data.get(k) is None or not math.isfinite(data[k]) or (phase == 'edit' and data[k] <= 0):
                    return 'ERROR', f'invalid {phase} {k}'
    for a, b in zip(stable, beta):
        if abs(b['tests'] - a['tests']) * 10 > a['tests']: return 'ERROR', 'unequal test workload'
    if any(x['steal_pct'] > STEAL for arm in both.values() for x in arm): return STOLEN

def verdict(both, issue, elapsed):
    edits = sum(c.get('seconds', 0) for b, c in both.values())
    for i, seconds in enumerate((max(0, elapsed-edits), edits)):
        stable, beta = both[True][i], both[False][i]
        if issue:
            result, reason = issue
            record(STEPS[i], result, seconds, f'{reason}; stable {stable} beta {beta}', required=result != 'NOT MEASURED')
        else:
            with step(STEPS[i], duration=lambda _: seconds, fail_required=not i or LIMITS['block_edit']) as note:
                note.append(f'first {"stable" if next(iter(both)) else "beta"}')
                compare(stable, beta, note, phase='edit' if i else 'start')

def pairs(mine, pool, trees):
    order = [True, False] if int(release['version'].split('.')[-1]) % 2 == 0 else [False, True]
    start = now(); budgets = dict.fromkeys(order, DURATION)
    for attempt in range(2):
        both = {s: ({'error': 'arm not run'}, {}) for s in order}
        try:
            for stable in order:
                t = now(); b, c = both[stable] = (dict(silent=0, late=0), {})
                arm(pool, trees, stable, budgets[stable], b, c)
                quiet(mine, trees)
                shutil.rmtree(G)
                budgets[stable] -= now()-t
        except Exception:
            # A setup or cleanup error cannot retract a product failure already observed.
            b['error'] = 'arm interrupted'
            issue = invalid(both)
            if issue and issue[0] == 'FAIL': verdict(both, issue, now()-start)
            raise
        issue = invalid(both)
        # Repeat only when each arm still has at least as much time as its first run took.
        if attempt or issue != STOLEN or min(budgets.values()) < DURATION/2:
            return verdict(both, issue, now()-start)
        record('First pair: excessive CPU steal, repeating both arms', 'NOT MEASURED', detail=str(both), required=False)

def many(mine):
    trees = [R / x for x in 'cdefghijkl'[:opt.trees]]; stable_root = W / 'stable'
    def setup(w):
        run(w, 'pnpm', 'install', '--offline', '--frozen-lockfile', '--ignore-scripts')
    with step('Many worktrees: driver'):
        if BASE.exists(): raise RuntimeError('original store already set aside')
        before = stamp()
        try:
            with ThreadPoolExecutor(11) as pool:
                if STABLE != '0.1.812': raise ValueError('comparison needs stable 0.1.812')
                with no_oom():
                    stable_root.mkdir()
                    run(stable_root, 'tar', 'xf', IN / 'stable.tar', '--strip-components=2', 'plugins/claude-code')
                    for w in trees:
                        run(A, 'git', 'worktree', 'add', '-q', '--detach', w, PIN)
                    list(pool.map(setup, trees))
                G.rename(BASE)
                pairs(mine, pool, trees)
        finally:
            with step(RESTORE):
                restore(mine, trees, before)
    return passed(RESTORE)
