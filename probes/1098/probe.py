#!/usr/bin/env python3
"""Review probe of 032-1098. usage: probe.py CASE BIN ROUNDS SEED"""
import json, os, random, shutil, signal, sqlite3, subprocess, sys, tempfile, threading, time
case, BIN, rounds, seed = sys.argv[1], os.path.abspath(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
rnd = random.Random(seed)
H = os.path.realpath(tempfile.mkdtemp(prefix='r1098-', dir='/tmp')); os.chmod(H, 0o700)
ENV = dict(PATH=os.environ['PATH'], HOME=H, TMPDIR=H, XDG_RUNTIME_DIR=H)
faults = []; unfinished = []; done = 0
def say(*a): print(*a, flush=True)
def fault(*a): faults.append(' '.join(map(str, a))); say('  FAULT', *a)
def git(*a, cwd=None): subprocess.run(['git', *a], cwd=cwd or R, env=ENV, check=True, stdout=subprocess.DEVNULL)
R = H + '/repo'; os.mkdir(R); git('init', '-q')
PASS = "import test from 'node:test'; test('t',()=>{});\n"
def bad(m): return "import test from 'node:test'; test('t',()=>{throw Error('%s')});\n" % m
open(R + '/squeal.config.json', 'w').write('{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}')
open(R + '/x.test.mjs', 'w').write(PASS); os.mkdir(R + '/node_modules')
git('add', '.'); git('-c', 'user.name=T', '-c', 'user.email=t@example.org', 'commit', '-qm', 'init')
truth = {}   # tree -> None (passes) or marker
def tree(i): return f'{H}/{i}'
def mk(n):
    for i in range(1, n + 1):
        git('worktree', 'add', '--detach', '-q', tree(i)); os.mkdir(tree(i) + '/node_modules'); truth[i] = None
def cli(i, *a, harness='codex', inp=None, timeout=60):
    t = time.time()
    try: p = subprocess.run([BIN, *a], cwd=tree(i), env=ENV, input=inp or '', capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired: return 124, 'TIMEOUT', time.time() - t
    return p.returncode, p.stdout + p.stderr, time.time() - t
EV = {'session-start': 'SessionStart', 'post-tool-use': 'PostToolUse', 'stop': 'Stop', 'user-prompt-submit': 'UserPromptSubmit'}
def hook(i, name, harness='codex'):
    return cli(i, 'hook', harness, name, inp=json.dumps(dict(cwd='.', session_id=f'tree-{i}', hook_event_name=EV[name], source='startup', prompt='go')))
def write(i, marker):
    truth[i] = marker; tmp = tree(i) + '/x.test.mjs'
    open(tmp, 'w').write(bad(marker) if marker else PASS)
def db(q, *a):
    for _ in range(50):
        try:
            c = sqlite3.connect(f'file:{R}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5)
            try: return c.execute(q, a).fetchall()
            finally: c.close()
        except sqlite3.OperationalError as e: err = e; time.sleep(.05)
    raise err
def served():
    ids = {r: i for i, r in db('SELECT id,root FROM worktrees')}
    locks = {l.split()[-3].split(':')[-1] for l in open('/proc/locks') if '->' not in l}
    out = set()
    for i in truth:
        try: ino = os.stat(f'{R}/.git/squeal/locks/{ids[tree(i)]}.sqlite').st_ino
        except (KeyError, FileNotFoundError): continue
        if str(ino) in locks: out.add(i)
    return out
def daemon():
    out = []
    for p in os.listdir('/proc'):
        if p.isdigit():
            try:
                c = open(f'/proc/{p}/cmdline').read().split('\0')
            except OSError: continue
            if len(c) > 2 and c[0].endswith('squeal') and c[1].startswith('--serve-live') and c[2].startswith(H): out.append(int(p))
    return out
def kill():
    ps = daemon()
    for p in ps: os.kill(p, signal.SIGKILL)
    while daemon(): time.sleep(.01)
    return ps
def short(t): return ' | '.join(x.strip() for x in t.replace('\\n', '\n').splitlines() if x.strip())[:420]
def verdict(i, wait=20000):
    """The truth against `status --wait`."""
    c, t, s = cli(i, 'status', '--wait', str(wait), 'x.test.mjs'); m = truth[i]
    ok = (c == 1 and m in t) if m else c == 0
    return ok, f'exit {c} want {m or "pass"} {s:.2f}s: {short(t)[:260]}'
told_bad = lambda t, m: bool(m) and m in t
told_ok = lambda t: 'FAIL -> PASS' in t or 'recovered' in t.lower()
def old_pass(i, t):
    """A fail on disk; does the text call the pass known, without a reserve?"""
    return bool(truth[i]) and truth[i] not in t and ('1 passed' in t or 'Known failures: 0' in t) and not any(w in t for w in ('No verdict', 'not current', 'not confirmed', '0 of 1 test file is current'))
def news(i, want, tries=30, name='post-tool-use'):
    """Hook until `want` ('bad'/'ok') was told, then twice more. Number of times told, the other kind told, longest."""
    n = o = after = 0; longest = 0
    for _ in range(tries):
        c, t, s = hook(i, name); longest = max(longest, s)
        b, k = told_bad(t, truth[i]), told_ok(t)
        n += (b if want == 'bad' else k); o += (k if want == 'bad' else b)
        if n: after += 1
        if after == 3: break
        time.sleep(.1)
    return n, o, longest
def wait_for(f, sec=20):
    t = time.time()
    while time.time() - t < sec:
        if f(): return True
        time.sleep(.02)
    return False
def finish():
    say(f'RESULT case={case} rounds={done} faults={len(faults)} unfinished={len(unfinished)}')
    for f in faults: say(' F', f)
    for f in unfinished: say(' U', f)
    kill(); 
def begin(n):
    for i in range(1, n + 1):
        c, t, s = hook(i, 'session-start')
        if i in (1, 33, 34): say(f'start {i} {s:.2f}s {short(t)[:200]}')
    say('served', len(served()))
def push_out(vs, others):
    """Use all others until every tree of vs has given up its place."""
    for _ in range(3):
        for i in others:
            hook(i, 'post-tool-use')
            if not (set(vs) & served()): return True
    return not (set(vs) & served())

def A(leave, N):
    """F: known, told failure. P: a stored pass, made wrong while away. U: a failure nobody was told."""
    global done
    mk(N); begin(N)
    acts = ['post-tool-use', 'session-start', 'stop', 'user-prompt-submit', 'status', 'wait', 'run']
    for r in range(rounds):
        F, P, U = rnd.sample(sorted(truth), 3); rest = [i for i in truth if i not in (F, P, U)]; rnd.shuffle(rest)
        say(f'ROUND {r} F={F} P={P} U={U}')
        for i in (F, P, U):
            if truth[i]: write(i, None)
            ok, v = verdict(i)
            if not ok: unfinished.append(f'{r} prepare {i} {v}')
            hook(i, 'post-tool-use'); hook(i, 'post-tool-use')
        write(F, f'badF{r}x'); write(U, f'badU{r}x')
        a, b = verdict(F), verdict(U)
        if not a[0] or not b[0]: unfinished.append(f'{r} prepare {a} {b}'); continue
        n, o, _ = news(F, 'bad')
        if n != 1 or o: fault(r, f'preparation: F told {n}, other {o}')
        time.sleep(.7)
        gone = push_out((F, P, U), rest) if leave == 'leave' else False
        if leave == 'leave' and not gone: unfinished.append(f'{r} did not leave, served {len(served())}'); continue
        killed = r % 3 == 2 or leave == 'restart'
        if killed and r % 2: kill()
        write(P, f'badP{r}x')
        if killed and not r % 2: kill()
        if killed:
            # with no daemon at all
            for i in (P, F):
                c, t, s = cli(i, 'status'); say(f'  nodaemon status {"P" if i == P else "F"} exit {c} {s:.2f}s {short(t)}')
                if i == P and old_pass(P, t): fault(r, 'status without a daemon calls the old pass known:', short(t))
            hook(rest[0], 'post-tool-use')
        say(f'  left={gone} killed={killed} served={len(served())} unlooked={db("SELECT count(*) FROM meta WHERE key LIKE ?", "%unlooked%")[0][0]}')
        first = acts[r % len(acts)]
        for name, i in (('F', F), ('P', P), ('U', U)):
            if first in EV: c, t, s = hook(i, first)
            elif first == 'status': c, t, s = cli(i, 'status')
            elif first == 'wait': c, t, s = cli(i, 'status', '--wait', '20000')
            else: c, t, s = cli(i, 'run', 'tests', 'x.test.mjs', '--wait', '20000')
            say(f'  {name} {first} exit {c} {s:.2f}s back={i in served()} {short(t)}')
            if first in EV and s > 1.8: fault(r, name, first, f'{s:.2f}s')
            if old_pass(i, t): fault(r, name, first, 'old pass:', short(t))
            if name != 'P' and told_ok(t): fault(r, name, first, 'recovery without a pass:', short(t))
            if name == 'F' and first in ('post-tool-use', 'user-prompt-submit') and told_bad(t, truth[F]): fault(r, 'F told again', short(t))
            if name in 'PF' and first in ('wait', 'run') and truth[i] not in t: fault(r, name, first, 'does not name the failure:', c, short(t))
            seen = told_bad(t, truth[i]) and first in EV
            c, t, s = cli(i, 'status')
            say(f'  {name} then status exit {c} {s:.2f}s {short(t)[:300]}')
            if old_pass(i, t): fault(r, name, 'status old pass:', short(t))
            ok, v = verdict(i); say(f'  {name} wait {v}')
            if not ok: fault(r, name, 'wait', v)
            n, o, l = (0, 0, 0)
            if name == 'F' or seen:
                for _ in range(3):
                    c, t, s = hook(i, 'post-tool-use'); n += told_bad(t, truth[i]); o += told_ok(t); l = max(l, s)
                want = 0
            else: n, o, l = news(i, 'bad'); want = 1
            say(f'  {name} told {n} want {want} recovered {o} longest {l:.2f}s')
            # a SessionStart or Stop lists what is known, that may count as told or not
            if (n != want and not (seen and first in ('session-start', 'stop'))) or o: fault(r, name, first, f'told {n} want {want}, recoveries {o}')
        # repaired while away or here: told exactly once
        write(F, None); ok, v = verdict(F)
        if not ok: fault(r, 'F repaired', v)
        n, o, l = news(F, 'ok'); say(f'  F repaired: told {n} want 1, failure {o}')
        if n != 1 or o: fault(r, f'F recovery told {n} failure {o}')
        done += 1

def refill():
    """After a SIGKILL a hook does nothing for a while (base too): start by hand."""
    for i in list(truth):
        if len(served()) >= 32: return
        if i not in served(): cli(i, 'start')
def order(N):
    """33 trees: each newcomer pushes out the one used longest ago."""
    mk(N); begin(N); time.sleep(2)
def B(kind_of):
    global done
    N = 33; order(N); left = 0; used = list(range(1, N + 1))
    seenk = {}
    for r in range(rounds):
        s = served(); out = [i for i in truth if i not in s]
        if len(out) != 1: refill(); time.sleep(1); out = [i for i in truth if i not in served()]
        if len(out) != 1: unfinished.append(f'{r} out={out}'); continue
        X = out[0]; W = next(i for i in used if i != X); used.remove(X); used.append(X)
        kind = kind_of[r % len(kind_of)]; off = rnd.uniform(-.02, .1)
        if 'edit' in kind: new = None if truth[W] else f'bad{W}r{r}x'
        time.sleep(.6); res = {}
        def newcomer(): res['X'] = hook(X, 'post-tool-use')
        def event():
            if 'edit' in kind: write(W, new)
            if 'hook' in kind: res['W'] = hook(W, 'post-tool-use')
            if kind == 'wait': res['W'] = cli(W, 'status', '--wait', '20000', 'x.test.mjs')
            if 'kill' in kind: kill()
        t0 = time.time() + .05; ths = []
        for f, at in ((newcomer, t0), (event, t0 + off)):
            th = threading.Thread(target=lambda f=f, at=at: (time.sleep(max(0, at - time.time())), f())); th.start(); ths.append(th)
        for t in ths: t.join()
        time.sleep(.05); gone = W not in served() if daemon() else 'dead'
        if 'kill' in kind: cli(W, 'start'); cli(X, 'start')
        left += gone is True
        say(f'ROUND {r} {kind} off={off*1000:.0f}ms X={X} W={W} left={gone} X {res["X"][2]:.2f}s {short(res["X"][1])[:120]!r} W {res["W"][2] if "W" in res else 0:.2f}s {short(res["W"][1])[:160] if "W" in res else ""!r}')
        for k in res:
            if kind != 'wait' and res[k][2] > 1.8: fault(r, k, f'hook {res[k][2]:.2f}s')
        if kind == 'wait' and res['W'][0] != (1 if truth[W] else 0): fault(r, 'waiting status', res['W'][0], short(res['W'][1]))
        c, t, _ = cli(W, 'status')
        if 'edit' in kind and truth[W] and old_pass(W, t): fault(r, kind, 'old pass:', short(t))
        ok, v = verdict(W); say(f'  W {v}')
        if not ok: fault(r, kind, 'W', v)
        ok, v = verdict(X)
        if not ok: fault(r, kind, 'X', v)
        if 'edit' in kind:
            n0 = 0
            if 'W' in res: n0 = told_bad(res['W'][1], truth[W]) if truth[W] else told_ok(res['W'][1])
            if n0: n, o = 1, 0; more = [hook(W, 'post-tool-use')[1] for _ in range(3)]; n += sum((told_bad(m, truth[W]) if truth[W] else told_ok(m)) for m in more)
            else: n, o, _ = news(W, 'bad' if truth[W] else 'ok')
            say(f'  told {n} want 1 other {o}')
            if n != 1 or o: fault(r, kind, f'told {n} other {o}')
        seenk.setdefault(kind, [0, 0]); seenk[kind][0] += 1; seenk[kind][1] += gone is True
        if W in used: used.remove(W); used.append(W)
        if daemon() and len(served()) < 32:
            for i in truth:
                if i not in served() and i != W and len(served()) < 32: hook(i, 'post-tool-use')
        done += 1
    say('rounds / gave up its place', seenk)
    for i in truth:
        ok, v = verdict(i)
        if not ok: fault('end', i, v)

def P(_):
    """Deterministic: the build stops at a named point for a while and says so."""
    global done
    N = 33; order(N); used = list(range(1, N + 1))
    plans = [(p, k) for p in ('p0', 'p2', 'p3') for k in ('edit', 'hook', 'edit+hook', 'prompt', 'status', 'wait', 'run', 'edit+kill', 'kill+edit')]
    for r in range(rounds):
        point, kind = plans[r % len(plans)]
        s = served(); out = [i for i in truth if i not in s]
        if len(out) != 1: refill(); time.sleep(1); out = [i for i in truth if i not in served()]
        if len(out) != 1: unfinished.append(f'{r} out={out}'); continue
        X = out[0]
        time.sleep(.8)
        W = None
        for f in os.listdir(H):
            if f.startswith('at.'): os.remove(f'{H}/{f}')
        open(f'{H}/pause.{point}', 'w').write('250' if point == 'p0' else '700')
        if point == 'p0': open(f'{H}/pause.p1', 'w').write('600')
        res = {}
        th = threading.Thread(target=lambda: res.__setitem__('X', hook(X, 'post-tool-use'))); th.start()
        hit = wait_for(lambda: os.path.exists(f'{H}/at.{point}'), 5)
        if hit:
            time.sleep(.01); w = open(f'{H}/at.{point}').read(); W = int((w if w[0] == '/' else db('SELECT root FROM worktrees WHERE id=?', w)[0][0]).rsplit('/', 1)[-1])
        if not hit: th.join(); os.remove(f'{H}/pause.{point}'); unfinished.append(f'{r} {point} not reached'); continue
        new = None if truth[W] else f'bad{W}r{r}x'
        if kind == 'kill+edit': kill()
        if 'edit' in kind: write(W, new)
        if kind == 'edit+kill': time.sleep(.05); kill()
        if 'kill' in kind: 
            c, t, s = cli(W, 'status'); say(f'  nodaemon status exit {c} {short(t)}')
            if old_pass(W, t) and 'before changes on disk' not in t: fault(r, point, kind, 'status without a daemon, old pass:', short(t))
        if kind in ('hook', 'edit+hook'): res['W'] = hook(W, 'post-tool-use')
        if kind == 'prompt': res['W'] = hook(W, 'user-prompt-submit')
        if kind == 'status': res['W'] = cli(W, 'status')
        if kind == 'wait': res['W'] = cli(W, 'status', '--wait', '20000', 'x.test.mjs')
        if kind == 'run': res['W'] = cli(W, 'run', 'tests', 'x.test.mjs', '--wait', '20000')
        th.join()
        if 'kill' in kind: cli(X, 'start'); cli(W, 'status')
        for p in ('p0', 'p1', 'p2', 'p3'):
            if os.path.exists(f'{H}/pause.{p}'): os.remove(f'{H}/pause.{p}')
        time.sleep(.8)
        pts = sorted(f for f in os.listdir(H) if f.startswith('at.'))
        w = res.get('W', (0, '', 0))
        say(f'ROUND {r} {point} {kind} X={X} W={W} points={[p[:5] for p in pts]} X {res["X"][2]:.2f}s {short(res["X"][1])[:120]!r}; W exit {w[0]} {w[2]:.2f}s {short(w[1])[:200]!r}')
        if kind in ('hook', 'edit+hook', 'prompt') and w[2] > 1.8: fault(r, point, kind, f'{w[2]:.2f}s')
        if 'W' in res and kind == 'edit+hook' and old_pass(W, w[1]): fault(r, point, kind, short(w[1]))
        if kind == 'wait' and w[0] != (1 if truth[W] else 0): fault(r, point, 'wait', w[0], short(w[1]))
        if kind == 'run' and truth[W] and truth[W] not in w[1]: fault(r, point, 'run', w[0], short(w[1]))
        c, t, _ = cli(W, 'status'); say(f'  W status back={W in served()} {short(t)[:260]}')
        if 'kill' in kind: cli(W, 'start')
        if old_pass(W, t): fault(r, point, kind, 'old pass:', short(t))
        ok, v = verdict(W); say(f'  W {v}')
        if not ok: fault(r, point, kind, 'W', v)
        ok, v = verdict(X)
        if not ok: fault(r, point, kind, 'X', v)
        if 'edit' in kind:
            n0 = (told_bad(w[1], truth[W]) if truth[W] else told_ok(w[1])) if 'W' in res else 0
            if n0: n, o = 1 + sum((told_bad(m, truth[W]) if truth[W] else told_ok(m)) for m in [hook(W, 'post-tool-use')[1] for _ in range(3)]), 0
            else: n, o, _ = news(W, 'bad' if truth[W] else 'ok')
            say(f'  told {n} want 1 other {o}')
            if n != 1 or o: fault(r, point, kind, f'told {n} other {o}')
        for i in truth:
            if len(served()) >= 32: break
            if i not in served(): hook(i, 'post-tool-use')
        done += 1

def busy(N):
    """All work at once: edit, hook, short pause, hook."""
    global done
    mk(N); begin(N); time.sleep(1)
    for r in range(rounds):
        log = []; lock = threading.Lock()
        def work(i):
            q = random.Random(seed * 1000 + r * 100 + i); time.sleep(q.uniform(0, 1))
            for k in range(6):
                write(i, None if truth[i] else f'bad{i}r{r}k{k}x')
                for _ in range(2):
                    c, t, s = hook(i, 'post-tool-use')
                    with lock: log.append((i, k, c, s, t))
                    time.sleep(q.uniform(.2, 1.5))
            c, t, s = hook(i, 'stop')
            with lock: log.append((i, 'stop', c, s, t))
        ths = [threading.Thread(target=work, args=(i,)) for i in truth]
        a = time.time(); [t.start() for t in ths]; [t.join() for t in ths]
        xs = sorted(l[3] for l in log); says = [l for l in log if l[4].strip()]
        full = [l for l in log if '32 worktrees' in l[4]]
        say(f'ROUND {r} N={N} {time.time()-a:.0f}s load {os.getloadavg()[0]:.1f} hooks {len(xs)} median {xs[len(xs)//2]*1000:.0f}ms p95 {xs[int(len(xs)*.95)]*1000:.0f}ms max {xs[-1]*1000:.0f}ms over1.8s {sum(x>1.8 for x in xs)} exit!=0 {sum(l[2]!=0 for l in log)} with text {len(says)} limit told {len(full)} in {len(set(l[0] for l in full))} trees; served {len(served())}')
        for l in full[:3]: say('  limit', l[0], short(l[4])[:200])
        for l in sorted(log, key=lambda l: -l[3])[:4]: say(f'  slow tree {l[0]} step {l[1]} {l[3]:.2f}s {short(l[4])[:160]}')
        slow = [f'{l[0]}/{l[1]} {l[3]:.2f}s' for l in log if l[3] > 1.8]
        if slow: fault(r, 'hooks above 1.8 s:', slow)
        dup = {}
        for l in log:
            k = (l[0], [w for w in l[4].replace("'", ' ').replace('\\', ' ').split() if w.startswith('bad') and w.endswith('x')][:1].__repr__())
            if k[1] != '[]': dup[k] = dup.get(k, 0) + 1
        if any(v > 1 for v in dup.values()): fault(r, 'told more than once', {k: v for k, v in dup.items() if v > 1})
        time.sleep(1); wrong = 0; ws = []
        for i in truth:
            t0 = time.time(); ok, v = verdict(i); ws.append(time.time() - t0)
            if not ok: wrong += 1; fault(r, 'end', i, v)
        say(f'  end: wrong {wrong} of {N}, longest wait {max(ws):.2f}s'); done += 1

def stops(N):
    global done
    mk(N); begin(N); time.sleep(1)
    for r in range(rounds):
        until = r % 2 == 1; early = r % 4 >= 2; W = rnd.choice(sorted(truth)); rest = [i for i in truth if i != W]; rnd.shuffle(rest)
        hook(W, 'post-tool-use'); ok, v = verdict(W)
        if not ok: unfinished.append(f'{r} {v}'); cli(W, 'start'); continue
        time.sleep(.7); gone = None
        a = ['stop'] + (['--until-start'] if until else [])
        if early: t = cli(W, *a)[1]
        if N > 32 and not early:
            gone = push_out((W,), rest)
            if not gone: unfinished.append(f'{r} did not leave'); continue
            t = cli(W, *a)[1]
        elif not early: t = cli(W, *a)[1]
        say(f'ROUND {r} W={W} until={until} stopped before leaving={early} left={gone} stop: {short(t)[:160]}')
        if r % 3 == 2: kill(); hook(rest[0], 'post-tool-use')
        back = []
        for what in (('status',), ('status', '--wait', '1500'), ('status', '--wait', '1500', 'x.test.mjs')):
            c, t, s = cli(W, *what); time.sleep(.2); b = W in served(); back.append(b)
            say(f'  {" ".join(what)} exit {c} {s:.2f}s back={b} {short(t)[:240]}')
        for i in rest[:6]: hook(i, 'post-tool-use')
        back.append(W in served())
        if any(back): fault(r, f'stopped tree is served again until={until} early={early} left={gone}: {back}')
        cli(W, 'start'); done += 1

def race():
    """No pressure at all: a plain status so many ms after an edit of a served worktree."""
    global done
    mk(32); begin(32); time.sleep(3); c = {}
    for i in truth: verdict(i)
    time.sleep(2)
    for r in range(rounds):
        i = r % 32 + 1; ms = (0, 50, 100, 150, 250, 400)[r % 6]
        write(i, None if truth[i] else f'bad{i}r{r}x'); time.sleep(ms / 1000); m = truth[i]
        t = cli(i, 'status')[1]; k = c.setdefault(ms, [0, 0])
        if m: k[0] += 1; k[1] += old_pass(i, t)
        verdict(i); done += 1
    say('RACE delay ms: [edits that break, status called the old pass current]', c)

def smoke():
    mk(3); begin(3); say(verdict(1)); say(open('/proc/locks').read()[:0], served(), daemon())
    write(1, 'bad1x'); say(verdict(1)); say(news(1, 'bad')); say(hook(1, 'post-tool-use'), cli(1, 'status')[1])
    say(old_pass(1, 'x 1 passed')); write(1, None); say(verdict(1))
    for _ in range(5): say(hook(1, 'post-tool-use')); time.sleep(.2)
    write(1, 'bad1y'); say(verdict(1)); say(hook(1, 'session-start')); say(hook(1, 'post-tool-use')); say(hook(1, 'stop')); say(cli(1, 'run', 'tests', 'x.test.mjs', '--wait', '20000'))
    kill(); say(served())

def waiter(N, waits=(5, 30, 60)):
    """Idle Claude Code sessions, each with the waiter that the plugin starts."""
    global done
    mk(N); ws = []
    for i in range(1, N):
        c, t, s = hook(i, 'session-start', 'claude-code')
        hook(i, 'user-prompt-submit', 'claude-code')
        p = subprocess.Popen([BIN, 'hook', 'claude-code', 'waiter'], cwd=tree(i), env=ENV, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        p.stdin.write(json.dumps(dict(cwd='.', session_id=f'tree-{i}', hook_event_name='UserPromptSubmit', prompt='go'))); p.stdin.close(); ws.append(p)
    time.sleep(1)
    for i in range(1, N): hook(i, 'stop', 'claude-code')
    for w in waits:
        time.sleep(w); alive = sum(p.poll() is None for p in ws); say([(p.returncode, p.stdout.read()[:200]) for p in ws if p.poll() is not None][:2])
        c, t, s = hook(N, 'session-start', 'claude-code')
        say(f'after {w}s more: waiters alive {alive}; 33rd {s:.2f}s in={N in served()} {short(t)[:300]}'); done += 1
        c, t, s = hook(N, 'post-tool-use', 'claude-code'); say(f'  its next hook {s:.2f}s in={N in served()} {short(t)[:300]}')
        if N in served(): break
    for p in ws: p.kill()

def speed():
    """32 at rest: the same hook of base and head in turn is done by two calls of this case."""
    global done
    mk(32); begin(32); time.sleep(3); xs = {}
    for r in range(rounds):
        i = rnd.randint(1, 32)
        for n, f in (('tool', lambda: hook(i, 'post-tool-use')), ('prompt', lambda: hook(i, 'user-prompt-submit')), ('status', lambda: cli(i, 'status'))):
            c, t, s = f(); xs.setdefault(n, []).append(s)
        done += 1
    for n, v in xs.items(): v.sort(); say(f'SPEED {n} n={len(v)} median {v[len(v)//2]*1000:.1f}ms p95 {v[int(len(v)*.95)]*1000:.1f}ms max {v[-1]*1000:.1f}ms')
    say('text of status', short(cli(1, 'status')[1]))

try:
    {'smoke': smoke, 'waiter1': lambda: waiter(2, (12,)), 'A-leave': lambda: A('leave', 40), 'A-stay': lambda: A('stay', 32), 'A-restart': lambda: A('restart', 32), 'B': lambda: B(['edit', 'hook', 'edit+hook', 'wait', 'kill', 'edit+kill']), 'Bn': lambda: B(['edit', 'hook', 'edit+hook', 'wait']), 'race': race, 'P': lambda: P(0),
     'busy40': lambda: busy(40), 'busy32': lambda: busy(32), 'stop40': lambda: stops(40), 'stop32': lambda: stops(32), 'waiter': lambda: waiter(33), 'speed': speed}[case]()
finally: finish()
