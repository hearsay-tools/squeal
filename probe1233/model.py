"""model.py <work> <seed or plan> <arm label> <label=package>...  A model knows from the files on disk which test must fail.
Each reader (status, status --wait, session start, stop, the hook after an edit, run --all, the store) is compared with it."""
import contextlib, json, os, random, re, shutil, sqlite3, subprocess as sp, sys, time, uuid
from pathlib import Path
base, seed, arm = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]
pkgs = {a: Path(b).resolve() for a, b in (x.split('=') for x in sys.argv[4:])}
rng = random.Random(seed); N, M = 14, 6
base.mkdir(parents=True); home, tmp, run = base/'home', base/'tmp', base/'run'
home.mkdir(); tmp.mkdir(); run.mkdir(mode=0o700)
env = dict(HOME=str(home), PATH=f'{os.path.dirname(shutil.which("node"))}:/usr/bin:/bin', TMPDIR=str(tmp), XDG_RUNTIME_DIR=str(run), LANG='C.UTF-8', GIT_CONFIG_NOSYSTEM='1',
  **{f'GIT_{a}_{b}': 'load@example.org' for a in ('AUTHOR','COMMITTER') for b in ('NAME','EMAIL')})
T, bad, cuts = time.monotonic(), [], 0
def say(*a): print(f'{time.monotonic()-T:6.1f}', *a, flush=True)
def sh(cwd, *a, wait=120, inp=None):
    try: p = sp.run([str(x) for x in a], cwd=cwd, env=env, capture_output=True, text=True, timeout=wait, input=inp)
    except sp.TimeoutExpired: return 'cut', ''
    return p.returncode, (p.stdout + p.stderr).strip()
def git(t, *a):
    rc, out = sh(t, 'git', *a); assert rc == 0, (a, out); return out
now_at = arm
def sq(t, *a, **k): return sh(t, pkgs[now_at]/'bin/squeal', *a, **k)
def wrong(what, *more): bad.append(what); say('WRONG', what, *more); rows()
trees = [base/f'w{i}' for i in range(1, 4 if seed.isdigit() and int(seed) % 2 else 3)]
sess = {t: str(uuid.uuid4()) for t in trees}
def module(ok, note=''): return f'export const ok = {str(ok).lower()};\n' + (f'// {note}\n' if note else '')
def body(n, own=True, note=''):
    return (f"import test from 'node:test';\nimport assert from 'node:assert';\nimport {{setTimeout}} from 'node:timers/promises';\nimport {{ok}} from './src/m{n % M}.mjs';\n"
            f"const own = {str(own).lower()};\ntest('t{n:02} works', async () => {{ await setTimeout({(n * 7 % 5) * 250}); assert.ok(ok && own); }});\n" + (f'// {note}\n' if note else ''))
def name(n): return f't{n:02}.test.mjs'
def model(t):
    """path -> must it pass, from the disk alone."""
    good = {m: 'ok = true' in (t/f'src/m{m}.mjs').read_text() for m in range(M)}
    return {f.name: good[int(f.name[1:3]) % M] and 'own = true' in f.read_text() for f in t.glob('t*.test.mjs')}
def sql(q, *a):
    for _ in range(50):
        try:
            with contextlib.closing(sqlite3.connect(f'file:{trees[0]}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)) as db: return db.execute(q, a).fetchall()
        except sqlite3.OperationalError as e: err = e; time.sleep(.1)
    return []
def rows():
    for r in sql("""select substr(w.root,-2),(select max(number) from revisions r where r.worktree_id=w.id),(select value from meta where key='refined.'||w.id),
        (select value from meta where key='dev.ledger.'||w.id||'.listed'), group_concat(substr(k.path,1,3)||':'||k.revision||coalesce(':'||k.pending,'')||iif(k.key is null,':nokey',''),' ')
        from worktrees w join test_file_keys k on k.worktree_id=w.id group by 1"""): print('        ROWS tree, last, refined, listed, rows:', *r, flush=True)
def store(t):
    return {p: (v, o, q) for p, v, o, q in sql("""select c.test_path,s.validity,s.outcome,k.pending from known_states s join checks c on c.id=s.check_id join worktrees w on w.id=s.worktree_id
        left join test_file_keys k on k.worktree_id=w.id and k.path=c.test_path where w.root=? and c.kind='test'""", str(t))}
def hook(t, event, **data):
    p = pkgs[now_at]; n = {'SessionStart':'session-start','PostToolBatch':'post-tool-batch','PreToolUse':'pre-tool-use','Stop':'stop'}[event]
    cmd = [p/'bin/squeal','hook','claude-code',n] if (p/'bundle.json').exists() else ['node','--disable-warning=ExperimentalWarning',p/f'dist/{n}.mjs']
    global cuts
    rc, out = sh(t, *cmd, wait=20, inp=json.dumps(dict(data, cwd=str(t), session_id=sess[t], hook_event_name=event)))
    cuts += rc == 'cut'
    return out.replace('\\n', '\n')
def settle(t, what, path=None):
    """What the readers say once Squeal says that it knows."""
    want = model(t); start = time.monotonic()
    rc, out = sq(t, 'status', '--wait', '60000', *([path] if path else []))
    took = time.monotonic() - start
    if rc == 'cut' or 'imed out' in out or took > 58: wrong(f'{what}: status --wait {path} took {took:.0f} s', out[-700:])
    if path and path in want and ('FAIL' in out) == want[path]: wrong(f'{what}: status --wait {path} says {"FAIL" if "FAIL" in out else "PASS"}, right is {want[path]}', out[-900:])
    current(t, what); return took
def current(t, what):
    want, have = model(t), store(t)
    for p, (v, o, q) in have.items():
        if v == 'current' and (p not in want or (o == 'pass') != want[p]): wrong(f'{what}: {t.name} shows {p} as current {o}, right is {want.get(p)}')
def quiet(t, what, most=75):
    """Nothing may stay queued or running for good."""
    end = time.monotonic() + most
    while time.monotonic() < end:
        left = sql("select k.path,k.pending from test_file_keys k join worktrees w on w.id=k.worktree_id where w.root=? and k.pending is not null", str(t))
        if not left: return
        time.sleep(.4)
    wrong(f'{what}: {t.name} still has {left} after {most} s', sq(t, 'status')[1][:500])
def readers(t, what):
    want = model(t); fails = {p for p, ok in want.items() if not ok}; have = store(t)
    known = {p for p, (v, o, q) in have.items() if o == 'fail' and v == 'current'}
    for label, out in (('status', sq(t, 'status', '--full')[1]), ('session start', hook(t, 'SessionStart', source='startup')), ('stop', hook(t, 'Stop', stop_hook_active=False))):
        named = set(re.findall(r'^\s*FAIL\s.*?(t\d\d\.test\.mjs)', out, re.M))
        if named - fails: wrong(f'{what}: {label} of {t.name} names {named - fails} as failing', out[:900])
        m = re.search(r'Known failures: (\d+)', out)
        if label == 'status' and not m: wrong(f'{what}: status has no count', out[:400])
        if label == 'status' and m and int(m[1]) < len(known): wrong(f'{what}: status counts {m[1]} failures, the store has {known}', out[:600])
        if re.search(r'all \d+ test files (are )?current', out) and (fails - known): wrong(f'{what}: {label} says all current, {fails - known} fail unseen', out[:600])
def edit(t, path, text, told=True):
    if told: hook(t, 'PreToolUse', tool_name='Write', tool_input=dict(file_path=str(t/path), content=text))
    (t/path).write_text(text)
    if told: return hook(t, 'PostToolBatch', tool_calls=[dict(tool_name='Write', tool_use_id=str(uuid.uuid4()), tool_input=dict(file_path=str(t/path), content=text))])
def start(t): return sq(t, 'start')
def switch(to, what, while_away):
    global now_at
    say('SWITCH', now_at, '->', to)
    for t in trees: sq(t, 'stop')
    time.sleep(1); rows(); while_away(); now_at = to
    for t in trees: start(t); hook(t, 'SessionStart', source='startup')
def everything(t, what):
    """The checkpoint: every file runs or has its result."""
    for _ in range(3):
        rc, out = sq(t, 'run', '--all', '--wait', '90000', wait=110); have, want = store(t), model(t)
        if all(have.get(p, ('',))[0] == 'current' for p in want): break
        time.sleep(2)
    got = {p: o == 'pass' for p, (v, o, q) in have.items() if v == 'current'}
    if got != want: wrong(f'{what}: after run --all {t.name} differs', dict(set(got.items()) ^ set(want.items())), out[-600:])
    readers(t, what); return sorted(got.items())
def setup():
    one = trees[0]; (one/'src').mkdir(parents=True)
    mode = 'lookup-only' if seed.isdigit() and int(seed) % 4 > 1 else 'lookup-then-run-missing'
    (one/'squeal.config.json').write_text(json.dumps(dict(baseline=dict(onStart=mode), nodeTest=[dict(name='app', include=['t*.test.mjs'])], coverage=dict(enabled=False), lint=dict(enabled=False))))
    (one/'package.json').write_text('{"type":"module"}'); (one/'.gitignore').write_text('node_modules/\n')
    for m in range(M): (one/f'src/m{m}.mjs').write_text(module(True))
    for n in range(N): (one/name(n)).write_text(body(n))
    git(one,'init','-q','-b','main'); git(one,'add','.'); git(one,'commit','-qm','first')
    for t in trees[1:]: git(one,'worktree','add','-q','-b',t.name,t)
    for t in trees: (t/'node_modules').mkdir()
    time.sleep(2.2); say('SETUP', arm, seed, mode, len(trees), 'trees', {k: sh(trees[0], v/'bin/squeal', '--version')[1] for k, v in pkgs.items()})
    for t in trees: start(t); hook(t, 'SessionStart', source='startup')
    everything(one, 'setup')
def fresh(t):
    """The same files in a new clone, a new store, the arm's own version."""
    global trees, now_at
    f = base/f'fresh-{t.name}'; shutil.copytree(t, f, ignore=shutil.ignore_patterns('.git','node_modules')); (f/'node_modules').mkdir()
    git(f,'init','-q','-b','main'); git(f,'add','.'); git(f,'commit','-qm','fresh'); time.sleep(2.2)
    keep, trees, sess[f] = trees, [f], str(uuid.uuid4()); was, now_at = now_at, arm
    try: start(f); return everything(f, f'fresh {t.name}')
    finally: sq(f,'stop'); trees, now_at = keep, was
def end():
    final = {}
    for t in trees:
        quiet(t, 'end'); final[t.name] = everything(t, 'end')
    rows(); left = sum(r[0] < r[1] for r in sql("select k.revision,(select max(number) from revisions r where r.worktree_id=k.worktree_id) from test_file_keys k"))
    for t in trees:
        if fresh(t) != final[t.name]: wrong(f'end: {t.name} differs from a fresh start')
    print('FINAL', seed, arm, json.dumps({k: [p for p, ok in v if not ok] + [len(v)] for k, v in final.items()}), flush=True)
    for t in trees: sq(t, 'stop')
    print('SUM', seed, arm, 'WRONG' if bad else 'RIGHT', len(bad), 'rows left at older revisions at the end', left, 'hooks cut', cuts, *bad, sep=' | ', flush=True)
    sys.exit(1 if bad else 0)
def randomly():
    order = iter([v for v in ('stable', arm, 'b259', arm, 'stable', arm) if v in pkgs] if int(seed) > 4 else [])
    for step in range(26):
        t = rng.choice(trees); m, n = rng.randrange(M), rng.randrange(N + 4); f = t/name(n)
        op = rng.choice(['break','break','repair','note','note','newfile','delete','back','commit','restart','share','burst','away'] + (['switch','switch'] if int(seed) > 4 else []))
        say('OP', step, op, t.name, m, name(n), now_at)
        path = None
        if op in ('break','repair','note'):
            path = f'src/m{m}.mjs'; good = 'ok = true' in (t/path).read_text()
            edit(t, path, module({'break': False, 'repair': True, 'note': good}[op], step))
            path = next((p for p in sorted(model(t)) if int(p[1:3]) % M == m), None)
        elif op in ('newfile','back'): edit(t, name(n), body(n, rng.random() < .7, step)); path = name(n)
        elif op == 'delete': f.unlink(missing_ok=True)
        elif op == 'commit': git(t,'add','-A'); git(t,'commit','-q','--allow-empty','-m',f'step {step}')
        elif op == 'restart': sq(t,'stop'); start(t)
        elif op == 'away':
            sq(t,'stop'); (t/f'src/m{m}.mjs').write_text(module(rng.random() < .5, step)); start(t)
            path = next((p for p in sorted(model(t)) if int(p[1:3]) % M == m), None)
        elif op == 'share':        # the same change in all worktrees, a restart with the queue, a save elsewhere
            text = module(rng.random() < .5, f'shared {step}')
            for u in trees: edit(u, f'src/m{m}.mjs', text, False)
            time.sleep(.6); sq(t,'stop'); start(t); time.sleep(.5); edit(t, f'src/m{(m+1) % M}.mjs', module(True, step)); 
        elif op == 'burst':
            for i in range(5): edit(t, f'src/m{(m+i) % M}.mjs', module(rng.random() < .6, f'{step} {i}'), i % 2 == 0); time.sleep(rng.random() * .5)
        elif op == 'switch':
            to = next(order, None)
            if to: switch(to, op, lambda: (trees[0]/f'src/m{m}.mjs').write_text(module(rng.random() < .5, step)))
        if rng.random() < .7: settle(t, f'step {step} {op} on {now_at}', path)
        if rng.random() < .35: quiet(t, f'step {step} {op} on {now_at}'); sq(t,'status','--wait','60000'); readers(t, f'step {step} {op} on {now_at}')
def ways():
    """seed is ways-<other>: this version, the other one, this one; with work left in the queue at each change."""
    other = seed.split('-')[1]; one, two = trees[0], trees[1]
    def turn(k, to):
        w = f'turn {k} {to}'
        def away():
            (one/'src/m1.mjs').write_text(module(k % 2 == 0, f'away {k}'))
        switch(to, w, away)
        say(w, 'first status:', sq(one,'status')[1][:260].replace('\n',' / ')); current(two, w + ' at once')
        say(w, 'edited while away', f'{settle(one, w, name(1)):.1f} s'); say(w, 'untouched', f'{settle(two, w, name(3)):.1f} s')
        for i in range(3): edit(one, 'src/m5.mjs', module(True, f'{k} {i}')); say(w, 'save', i, f'{settle(one, w + " save", name(5)):.1f} s')
        edit(one, 'src/m2.mjs', module(k % 2 == 1, k)); say(w, 'edited beside it', f'{settle(one, w, name(2)):.1f} s')
        for t in trees: quiet(t, w); readers(t, w)
        everything(one, w + ' checkpoint'); edit(one, 'src/m0.mjs', module(True, f'last {k}')); settle(one, w, name(0)); rows()
        # A queue goes with the change of version: all files that read m3 and m4 are due, in both worktrees.
        for t in trees: edit(t, 'src/m3.mjs', module(True, f'queue {k}'), False); edit(t, 'src/m4.mjs', module(k % 2 == 1, f'queue {k}'), False)
        time.sleep(1.2); edit(one, 'src/m0.mjs', module(True, f'after the queue {k}'), False); time.sleep(.3)
    for k, to in enumerate((other, arm, other, arm)): turn(k, to)
try:
    setup(); (randomly if seed.isdigit() else ways)(); end()
except SystemExit: raise
except Exception:
    import traceback; traceback.print_exc(); print('SUM', seed, arm, 'BROKE'); sys.exit(2)
finally:
    for t in trees: sq(t, 'stop')
