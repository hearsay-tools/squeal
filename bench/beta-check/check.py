"""Checks a built Squeal beta on a disposable Cezar clone (docs/process.md, step 6d). See README.md."""
import shutil, signal, sys
sys.dont_write_bytecode = True   # no __pycache__ in the checkout
from scenario import *
import prepare
from load import quick
from pair import many
from alone import alone

def sampler():
    stop_file = W / 'sampler.stop'; stop_file.unlink(missing_ok=True)
    sp.Popen(['nice', '-n', '10', sys.executable, '-IB', P(__file__).with_name('sampler.py'), G / 'store.sqlite', EV / 'activity.jsonl', stop_file],
             cwd='/', env={'PATH': '/usr/bin:/bin'}, stdin=sp.DEVNULL, stdout=sp.DEVNULL, stderr=sp.DEVNULL)

def served(w, i):
    """The daemon has a word about the guest. With --local: it has looked at the worktree once. An edit before that look
    belongs to the starting state and gets no run. The beta writes this stamp with the first look; no stable store has it."""
    return str(w) in state['ids'] or meta(f'dev.ledger.{i}.stamp') if opt.local else meta('remote-summary:' + i)

def register(w):
    sessions[w] = str(uuid.uuid4()); t = now(); text = event(w, 'SessionStart'); heard_at = now() - t; later = 0
    for n in range(240):
        i = roots().get(str(w))
        if text and i and locked(i) and served(w, i):
            break
        if opt.store and not text and n % 8 == 7:   # a start out of time goes on with the session's next hook, as an agent's would
            text = event(w, 'PostToolBatch'); heard_at = now() - t; later += 1
        elif not opt.store and not text:
            break
        sleep(.25)
    else:
        raise Product(f'{w.name} did not register within 60s')
    ids[w] = i; state['ids'][str(w)] = i; save()
    check(text, f'{w.name}: the session start hook said nothing')
    return f'{w.name} {now() - t:.2f}s, start message after {heard_at:.1f}s with hook {later + 1}, remote {flags(w)}'

def begin():
    """Sessions in both worktrees, nothing run yet, both runners configured."""
    for w in (A, B):
        original[w] = (w / files[w]).read_text()
    with step('both sessions register, nothing runs before an edit') as note:
        for w in (A, B):
            note.append(register(w))
        sampler()
        check(ids[A] != ids[B] and all(map(locked, ids.values())) and lifetime(), 'the two worktrees do not hold their own locks')
        check(store('select count(*) from runs')[0][0] <= state.get('runs', 0), 'a run exists before any edit'); empty()
        for w in (A, B):
            text = sq(w, 'checks'); check('tests' in text and 'lint' in text, 'squeal checks does not list the project')
    return passed('both sessions register, nothing runs before an edit')

def listed(tag, w):
    with step(f'{tag} Vitest and node:test files are listed') as note:
        # Since beta.76 the edited test is listed and run first, the rest of the list follows.
        want = ('web', 'server', 'test:unit', 'root:test:unit'); t = now(); n = listing(w)
        while not all(n.get(x) for x in want) and now() < t + 120:
            sleep(1); n = listing(w)
        note.append(f'{n}, waited {now() - t:.0f}s'); runners = {x['project']: x['runner'] for x in json.loads(meta('runners:' + ids[w]) or '[]')}
        check(all(n.get(x) for x in want), 'a project has no files after two minutes')
        check(runners.get('web') == 'vitest' and runners.get('test:unit') == 'node-test', f'runners {runners}')

def stop(w):
    t = now(); sq(w, 'stop', '--until-start'); log('stop', w.name, 'rc 0', f'{now() - t:.2f}s')

def handoff(t):
    """B's edit waits while A holds the only guest. A's stop hands the guest over. With --local only A's stop is left."""
    if opt.local:
        with step("A stops after B's edit"):
            stop(A)
        return
    with step('B waits for the only guest, then gets it') as note:
        for _ in range(240):
            if 'waiting for lease' in flags(B):
                break
            sleep(.25)
        seen = flags(B); ran = store('select id from runs where worktree_id=?', ids[B])
        try:
            if locked(ids[A]):
                lease(A)
        finally:
            stop(A)
        note.append(f'B {seen} before, A released {now() - t:.1f}s after the edit')
        check('waiting for lease' in seen, f'B showed {seen}, not waiting'); check(not ran, 'B ran while A held the guest')

def rollback():
    name = f'rollback to {STABLE} with a running session'
    with step(name) as note:
        keep_logs('beta')     # the stable starts the same files anew
        serving = locked(ids[B]); t = now()
        p = run(R, 'sh', prepare.script, '--rollback', '--yes', extra=extra, expect=None)
        keep('commands.txt', f'rollback rc {p.returncode}\n{p.stdout}\n{p.stderr}')
        note.append(f'exit {p.returncode} in {now() - t:.1f}s, B was serving {serving}')
        check(p.returncode == 0, 'the rollback failed: ' + p.stderr[-400:])
        named = re.findall(r' PID \d+: (/.*)', p.stderr); note.append(f'{len(named)} daemon roots named')
        check(all(P(x.split(' (')[0]).is_relative_to(R) for x in named), 'the rollback named a daemon outside this trial')
        check(not serving or str(B) in named, 'the serving worktree is not named')
        check(not locked(ids[B]) and not lifetime(), 'a lock is still held')
        check(run(B, cli, '--version').strip() == STABLE, 'the launcher is not the stable one')
        check([[sha(x), x.stat().st_mode] for x in (cli, hooks, runner)] == state['stable'], 'launcher or hook files are not restored')
        check(all(roots().get(str(w)) == i for w, i in ids.items()), 'the worktree ids changed')
        for db in ('store', 'code', 'lint'):
            check(sql(db, 'pragma integrity_check') in ([('ok',)], []), db + '.sqlite is damaged')
    if not passed(name):
        return False
    with step('restored stable serves B') as note:
        note.append(register(B))
        for _ in range(120):
            v = store('select daemon_version from worktrees where id=?', ids[B])
            if v == [(STABLE,)]:
                break
            sleep(.5)
        check(v == [(STABLE,)], f'daemon version {v}')
        sleep(5)     # stable looks up what its first scan finds and does not run it: an edit before that scan gets no run
    return passed('restored stable serves B')

def reuse():
    """Recorded only: how much of the used store still fits, and how much ran since the start."""
    for w in (A, B):
        with step(f'{w.name} used store', required=False) as note:
            states = store("select k.validity,k.outcome,count(*) from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and c.kind='test' group by 1,2", ids[w])
            ran = selected(w, STARTED)
            note.append(f'tests by state {states}; since the start {len(ran)} of {sum(listing(w).values())} test files ran, in {sum(map(len, ran.values()))} runs of a file')

beside = []                       # the load check that runs on GitHub meanwhile
def load_check(run):
    """What the beta costs in use beside stable: a run on GitHub that went on beside this one. load/README.md."""
    with step('load check') as note:
        try:
            text, _ = run.communicate(timeout=80 * 60)
        except sp.TimeoutExpired:
            run.kill(); raise RuntimeError('no end of the load check')
        keep('load-check.txt', text); note.append(text.split('\n', 1)[0])
        if run.returncode not in (0, 1):
            raise RuntimeError('no verdict of the load check, see load-check.txt')
        check(run.returncode == 0, 'red, see load-check.txt')

def trial():
    if opt.local:
        print('left out without a remote machine:', *LEFT_OUT, sep='\n  ', flush=True)
    with step('package verified') as note:
        note.append(prepare.package())
    if not passed('package verified'):
        return
    if not opt.local and not opt.setup_only and not opt.store:
        script = P(__file__).with_name('load') / 'dispatch.py'
        beside.append(sp.Popen([sys.executable, '-B', script, release['commit'], EV / 'load'], stdout=sp.PIPE, stderr=sp.STDOUT, text=True))
    with step('two disposable worktrees with locked dependencies'):
        prepare.clones()
    if not passed('two disposable worktrees with locked dependencies'):
        return
    with step(f'stable {STABLE} installed, then upgraded to the package') as note:
        note.append(prepare.installs())
    if not passed(f'stable {STABLE} installed, then upgraded to the package'):
        return
    if opt.local and opt.store and not opt.setup_only and not many(mine):
        return
    if not begin():
        return
    if opt.setup_only:
        return
    # In A the fix comes as soon as the failure is told, in B when no test runs any more. The same for the stable and after the rollback.
    scenario('A failure', A, True)
    scenario('A fix', A, False, batches=15); listed('A', A); cli_reference('A fix', A); no_unsaved('A', A)
    scenario('B failure', B, True, handoff=handoff); listed('B', B)
    scenario('B fix', B, False); no_unsaved('B', B)
    if opt.store:
        reuse()
    with step('both worktrees are clean before the rollback'):
        dirty = [w.name for w in (A, B) if run(w, 'git', 'status', '--porcelain')]
        if dirty:
            raise RuntimeError(f'changed files in {dirty}')
    if rollback():
        since = int(time.time() * 1000)
        scenario('stable failure', B, True, stable=True); scenario('stable fix', B, False, stable=True)
        no_unsaved('stable', B, since, required=False)
        measure_stable(); again()
    else:
        for x in ('stable failure', 'stable fix'):
            skip(x, 'the rollback or its registration failed')

def again():
    """The beta once more on a store that both versions have written: what a tester does after a rollback."""
    name = 'upgraded again after the rollback'
    with step(name) as note:
        for w in (A, B):
            if locked(ids[w]):
                stop(w)
        # The stable phase left an edit in B. A changed worktree claims the only guest at its start, so A would wait.
        (B / files[B]).write_text(original[B])
        prepare.upgrade()
        for w in (B, A):
            sq(w, 'start'); note.append(register(w))   # both were stopped until a start
    if passed(name):
        since = int(time.time() * 1000)
        scenario('again A failure', A, True, stable='again'); scenario('again A fix', A, False, stable='again'); no_unsaved('again A', A, since)
        quick()

def measure_stable():
    """Recorded only: the same edits, batches and hooks in A on the stable, to compare with 'A failure' and 'A fix'."""
    mode['required'] = False
    with step('stable takes over A') as note:
        if locked(ids[B]):
            stop(B)
        sq(A, 'start'); note.append(register(A))
    if passed('stable takes over A'):
        since = int(time.time() * 1000)
        scenario('stable A failure', A, True, stable=True); scenario('stable A fix', A, False, stable=True, batches=15)
        cli_reference('stable A', A); no_unsaved('stable A', A, since)
    mode['required'] = True

def cleanup():
    """Always runs, also alone. Prunes a guest only after identity() proves it is ours. Returns whether all of it passed."""
    first = len(results); (W / 'sampler.stop').touch()
    try:
        if opt.local:
            stop_sessions()
        elif cfg.exists() and cli.exists():
            stop_sessions(); remove_guest()
        else:
            log('no pool was configured, so there is no guest')
        nothing_left(); keep_logs()
    except Exception as e:
        with step('cleanup: driver'):
            raise e
    return all(r['result'] == 'PASS' for r in results[first:])

def stop_sessions():
    # A signal can arrive after a worktree registered and before its id was saved.
    state['ids'].update({root: i for root, i in roots().items() if root in (str(A), str(B))}); save()
    for w in (B, A):
        i = state['ids'].get(str(w))
        if i and locked(i):
            with step(f'cleanup: stop {w.name}'):
                stop(w)

def remove_guest():
    with step('cleanup: the guest is removed') as note:
        for _ in range(60):
            machines, slots, n = registry()
            if not n and not slots:
                break
            sleep(1)
        if n or slots:
            raise RuntimeError(f'{n} leases and {len(slots)} slots are still held')
        if machines:
            (m,) = machines; mid = identity(m)
            if m['leaseHeld'] or m['status'] != 'detached':
                raise RuntimeError('the guest is not detached: ' + m['status'])
            config(0); dry = sq(A, 'pools', 'prune', '--dry-run').strip().splitlines()
            if len(dry) != 1 or not dry[0].startswith(f'would release {mid} (proxmox)'):
                raise RuntimeError(f'the dry prune selects something else: {dry}')
            if identity(registry()[0][0]) != mid:
                raise RuntimeError('the guest changed')
            check(f'released {mid} (proxmox)' in sq(A, 'pools', 'prune'), 'prune did not release the guest')
            note.append('one owned guest, dry prune selected only it, released')
        empty(); inv = inventory()
        if ours(inv):
            raise RuntimeError('a guest with this trial\'s name still exists and is not in the registry: do not delete the work directory')
        if state['witness']:
            check(all(state['witness'][0] not in x for x in inv) and not P(state['witness'][3]).exists(), 'the guest or its known-hosts file is still there')
        note.append('absent from the pool and cluster inventories, registry empty')

def keep_logs(part=''):
    """The daemons' own logs, redacted like the rest of the evidence. A log that cannot be read says nothing about the beta."""
    to = EV / 'logs' / part; to.mkdir(parents=True, exist_ok=True)
    for f in sorted((G / 'logs').glob('*.log*')):
        with contextlib.suppress(OSError):
            (to / f.name).write_text(redact(f.read_text(errors='replace')))

def nothing_left():
    with step('cleanup: no locks, sockets or processes left'):
        for _ in range(100):
            if not any(map(locked, state['ids'].values())) and not (G.exists() and lifetime()):
                break
            sleep(.2)
        else:
            raise RuntimeError('a lock is still held')
        check(not any((R / 'state').rglob('known-hosts/*')), 'a known-hosts file is left')
        left = mine()
        for _ in range(50):
            if not left:
                break
            sleep(.2); left = mine()
        check(not left, f'{len(left)} processes still use the trial: {[x[1] for x in left]}')
        check(not [x for x in R.rglob('*') if x.is_socket()], 'a socket is left')
def mine():
    """Processes whose command line, directory or HOME is inside this trial."""
    out = []
    for d in P('/proc').iterdir():
        if d.name.isdigit() and int(d.name) != os.getpid():
            with contextlib.suppress(OSError):
                line = (d / 'cmdline').read_bytes().decode(errors='replace'); t = str(R)
                if t in line or os.readlink(d / 'cwd').startswith(t) or f'HOME={H}\0'.encode() in (d / 'environ').read_bytes():
                    out.append((int(d.name), line.split('\0')[0].split('/')[-1]))
    return out

def judge(clean):
    """The verdict on the product, the exit code and the required steps that did not pass."""
    bad = [r for r in results if r['required'] and r['result'] != 'PASS' and not r['step'].startswith('cleanup')]
    if any(r['result'] == 'FAIL' for r in bad):
        verdict, code = 'FAIL', PRODUCT
    elif bad:
        verdict, code = 'NO VERDICT', NO_VERDICT
    else:
        verdict, code = {'run': 'SETUP ONLY' if opt.setup_only else 'PASS', 'measure-stable': 'MEASURED', 'cleanup': 'CLEANUP ONLY'}[opt.command], OK
    return verdict, code if clean else DIRTY, bad

def finish(clean):
    """Writes the short result file and returns the exit code."""
    verdict, code, bad = judge(clean)
    log('---- summary')
    for r in results:
        log(f"{r['result']:8} {'' if r['required'] else '(not required) '}{r['step']} {r['seconds']}s")
    brief = lambda rows: [{k: r[k] for k in ('step', 'result', 'detail')} for r in rows]
    x = dict(verdict=verdict, exit=code, cleanup='clean' if clean else 'NOT PROVEN', at=clock(), minutes=round((now() - began) / 60, 1),
             **{k: release.get(k) for k in ('tag', 'version', 'commit', 'archive', 'stable', 'local')},
             passed=sum(r['required'] and r['result'] == 'PASS' for r in results), not_passed=brief(bad),
             cleanup_not_passed=brief(r for r in results if r['step'].startswith('cleanup') and r['result'] != 'PASS'),
             recorded=brief(r for r in results if not r['required'] and r['result'] != 'PASS'))
    path = W / ('result.json' if opt.command == 'run' else f'result-{opt.command}.json')
    path.with_suffix('.tmp').write_text(json.dumps(x, indent=1) + '\n'); path.with_suffix('.tmp').rename(path)
    log('VERDICT', verdict, 'cleanup', x['cleanup'], 'exit', code); print('result file:', path, flush=True)
    return code

SIGNALS = (signal.SIGTERM, signal.SIGINT, signal.SIGHUP)
def deaf():
    for s in SIGNALS:
        signal.signal(s, signal.SIG_IGN)
def halt(*_):
    deaf(); raise Stop()          # a second signal cannot interrupt the cleanup

def forget():
    """The directory of a crashed trial is gone. Its guest name follows from the path, so its absence can still be proven."""
    if mine() or ours(inventory()):
        die('the deleted trial still has processes or a guest: tell the coordinator, do not start another run', DIRTY)
    lock.release(); print('no process and no guest of the deleted trial is left, the host is free')

def remove():
    if lock.owner() == str(W):
        die('the cleanup of this trial is not proven: run cleanup first', DIRTY)
    if (G.exists() and any(map(locked, state['ids'].values()))) or mine():
        die('the trial is still in use', DIRTY)
    if not opt.local and cfg.exists() and cli.exists():
        empty()
        if ours(inventory()):
            die('a guest with this trial\'s name exists', DIRTY)
    for x in [W] if opt.evidence else [x for x in (R, IN) if x.exists()]:
        shutil.rmtree(x)
    print('work directory removed' if opt.evidence else f'trial tree removed, evidence kept in {EV}')

if __name__ == '__main__':
    if lost or opt.command == 'remove':
        sys.exit(forget() if lost else remove())
    for s in SIGNALS:
        signal.signal(s, halt)
    interrupted = False; began = now()
    try:
        if opt.command == 'run':
            create(); save(); lock.claim(); print('work directory:', W, flush=True); trial()
            for x in beside:
                load_check(x)
            if opt.local and suspects:
                stop_sessions(); alone()
        if opt.command == 'measure-stable':
            # On the tree of a finished run after its cleanup: a new private guest, the same proofs.
            if lock.owner() or not cli.exists() or mine() or run(A, cli, '--version').strip() != STABLE:
                die('needs a finished, clean run that rolled back to the stable', NOT_STARTED)
            lock.claim()
            for w in (A, B):
                original[w] = (w / files[w]).read_text(); sessions[w] = str(uuid.uuid4()); ids[w] = state['ids'][str(w)]
            state['witness'] = None; prepare.private_pool(); sampler(); measure_stable()
    except Stop:
        interrupted = True
    except Exception as e:                 # a mistake outside a step: no verdict, still clean up
        if not EV.is_dir():
            raise                          # the directory was not created: there is nothing to clean
        with step('driver'):
            raise e
    finally:
        deaf()
        for x in beside:
            if x.poll() is None:
                x.kill()               # the run on GitHub ends by itself
        clean = EV.is_dir() and cleanup()
        if clean:
            lock.release()
    if interrupted:
        record('run interrupted by a signal', 'ERROR')
    sys.exit(finish(clean))
