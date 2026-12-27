"""How long the hooks of one worktree stay silent while another worktree runs
its whole suite and each of its tests reads a new file. Temporary (032-1031)."""
import json, os, pathlib as P, random, re, shutil, sqlite3, subprocess as sp, sys, tempfile, threading, time, uuid

mode, binary, host, out, N = sys.argv[1], P.Path(sys.argv[2]).resolve(), P.Path(sys.argv[3]).resolve(), P.Path(sys.argv[4]), int(sys.argv[5])
SECONDS, OWN, GROUPS = int(sys.argv[6]), 12, max(1, N // 40)
out.mkdir(parents=True, exist_ok=True)
d = P.Path(tempfile.mkdtemp(prefix='window-'))
home = d / 'home'; home.mkdir(mode=0o700)
A, B = d / 'a', d / 'b'; A.mkdir()
env = dict(PATH=os.environ['PATH'], HOME=str(home), TMPDIR=str(home), XDG_CONFIG_HOME=str(home / '.config'), XDG_CACHE_HOME=str(home / '.cache'),
           XDG_DATA_HOME=str(home / '.local/share'), XDG_RUNTIME_DIR=str(home), GIT_NO_REPLACE_OBJECTS='1', SQUEAL_RUNNER_HOST=str(host))
session, zero, log = str(uuid.uuid4()), time.monotonic(), open(out / 'window.jsonl', 'w')
lock = threading.Lock()

def now(): return round(time.monotonic() - zero, 3)
def emit(**x):
    with lock: print(json.dumps(x), file=log, flush=True)
def run(args, cwd, stdin=None, limit=90):
    try: return sp.run(list(map(str, args)), cwd=cwd, env=env, text=True, input=stdin, stdout=sp.PIPE, stderr=sp.PIPE, timeout=limit)
    except sp.TimeoutExpired: return sp.CompletedProcess(args, 124, '', 'deadline')
def cli(root, *args, **k): return run([binary, *args], root, **k)
def write(root, p, text):
    p = root / p; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(text)
def files(root, path='.'):
    try: x = json.loads(cli(root, 'status', path, '--json').stdout)
    except ValueError: return {}
    return {f['path']: (f.get('state'), f.get('verdict')) for f in x.get('selection', {}).get('testFiles', [])}
def hook(event='PostToolUse', path='own/x0.test.mjs'):
    name = {'PostToolUse': 'post-tool-use', 'SessionStart': 'session-start'}[event]
    body = dict(cwd=str(A), session_id=session, hook_event_name=event, tool_name='Edit', tool_input={'file_path': str(A / path)}, tool_response={'ok': True})
    t = time.monotonic(); r = cli(A, 'hook', 'codex', name, stdin=json.dumps(body), limit=15)
    return r.stdout, round(1000 * (time.monotonic() - t))

def shared(kind):
    name = {'base': "'base.txt'", 'same': "'base' + '.txt'", 'new': "`n${i}.txt`"}[kind]
    return f"export const name = i => {name};\n"
def test(i, value=1, note=''):
    return ("import { test, expect } from 'vitest'; import fs from 'node:fs';\n"
            "import { name } from '../shared.mjs';\n"
            f"import {{ value }} from '../g/g{i % GROUPS}.mjs';\n"
            f"test('t{i}', () => {{ fs.readFileSync('data/' + name({i}), 'utf8'); expect(value).toBe({value}); }}); // {note}\n")
def own(value=1, note=''):
    return f"import {{ test, expect }} from 'vitest';\ntest('own', () => expect({value}).toBe(1)); // {note}\n"

write(A, '.gitignore', 'node_modules\n'); write(A, 'package.json', '{"type":"module"}'); write(A, 'shared.mjs', shared('base')); write(A, 'data/base.txt', '1')
for i in range(N): write(A, f't/t{i}.test.mjs', test(i)); write(A, f'data/n{i}.txt', '1')
for i in range(GROUPS): write(A, f'g/g{i}.mjs', 'export const value = 1;\n')
for i in range(OWN): write(A, f'own/x{i}.test.mjs', own())
write(A, 'vitest.config.mjs', "export default { test: { include: ['t/*.test.mjs', 'own/*.test.mjs'] } };\n")
write(A, 'squeal.config.json', json.dumps(dict(baseline=dict(onStart='lookup-then-run-missing'),
      coverage=dict(enabled=False), complexity=dict(enabled=False), interrupt=dict(onRegression=False))))
git = lambda *a: run(['git', '-c', 'user.name=Probe', '-c', 'user.email=probe@example.invalid', *a], A).check_returncode()
git('init', '-q'); git('add', '.'); git('commit', '-qm', 'fixture'); git('worktree', 'add', '-q', '--detach', str(B))
for root in (A, B): (root / 'node_modules').symlink_to(P.Path(sys.argv[7]).resolve(), target_is_directory=True)

def settled(root, limit):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        got = files(root)
        if len(got) == N + OWN and all(s == 'current' for s, _ in got.values()): return True
        time.sleep(2)
    return False
def grown():
    c = sqlite3.connect(f"file:{A}/.git/squeal/store.sqlite?mode=ro", uri=True, timeout=5)
    try: return c.execute("SELECT count(*) FROM test_files WHERE closure_paths LIKE '%data/n%'").fetchone()[0], c.execute("SELECT value FROM meta WHERE key='dev.inventory.growth'").fetchone()
    finally: c.close()
done = threading.Event()
def other():
    """The other worktree: its whole suite runs, with or without new reads."""
    began = now(); write(B, 'shared.mjs', shared(mode)); emit(type='other_edit', at=began)
    started = False
    while not done.is_set():
        n = sum(s == 'current' for s, _ in files(B).values()); emit(type='other', at=now(), current=n)
        started |= n < N + OWN or now() - began > 20
        if started and n == N + OWN: break
        time.sleep(3)
    emit(type='other_end', at=now()); done.set()
def cycle(k, path, good, body):
    write(A, path, body); began = now(); hooks = []; ready = told = None
    want = 'FAIL -> PASS' if good else 'PASS -> FAIL'
    while told is None and now() - began < 240:
        text, ms = hook(path=path); hooks.append(ms)
        if want in text: told = now(); break
        if ready is None and files(A, path).get(path) == ('current', 'pass' if good else 'fail'): ready = now()
        time.sleep(.25)
    emit(type='cycle', k=k, path=path, good=good, at=began, result=None if ready is None else round(ready - began, 2), told=None if told is None else round(told - began, 2),
         silent=None if told is None or ready is None else round(told - ready, 2), hooks=len(hooks), slowest=max(hooks), beside=not done.is_set(), unconfirmed='not confirmed' in text)

def group(k, g, good):
    """One edit of a file that 40 tests read. When each is told, and what the store said meanwhile."""
    mine = {f't/t{i}.test.mjs' for i in range(g, N, GROUPS)}; want = ('current', 'pass' if good else 'fail')
    write(A, f'g/g{g}.mjs', f"export const value = {1 if good else 0}; // {k}\n"); began = now()
    told = n = 0; first = ready = whole = None; slowest = 0; steps = []
    while now() - began < 240 and n < len(mine):
        text, ms = hook(path=f'g/g{g}.mjs'); slowest = max(slowest, ms)
        found = re.search(r'(\d+) checks? changed', text)
        if found:
            n += int(found[1]); first = first or round(now() - began, 2); whole = round(now() - began, 2)
        got = files(A); right = sum(got.get(p) == want for p in mine); others = sum(s != 'current' for p, (s, _) in got.items() if p not in mine)
        if ready is None and right == len(mine): ready = round(now() - began, 2)
        steps.append((round(now() - began, 2), n, right, others)); time.sleep(.2)
    emit(type='group', k=k, g=g, good=good, at=began, files=len(mine), told=n, first=first, whole=whole if n >= len(mine) else None, ready=ready, slowest=slowest, beside=not done.is_set(), steps=steps)

try:
    print(cli(A, 'start').stderr); hook('SessionStart'); emit(type='first', ok=settled(A, 900), at=now())
    print(cli(B, 'start').stderr); emit(type='second', ok=settled(B, 300), at=now(), grown=grown()); hook()
    if mode == 'idle': threading.Timer(SECONDS / 4, done.set).start()
    else: threading.Thread(target=other, daemon=True).start(); time.sleep(4)
    k, pick, began = 0, random.Random(1), now()
    while not done.is_set() and now() - began < SECONDS:
        if k % 4 != 3:
            g = pick.randrange(GROUPS); group(k, g, False); group(k, g, True); k += 1; continue
        path = f'own/x{k % OWN}.test.mjs' if k % 2 == 0 else f't/t{pick.randrange(N)}.test.mjs'
        make = (lambda v, n: own(v, n)) if k % 2 == 0 else (lambda v, n: test(int(path[3:-9]), v, n))
        cycle(k, path, False, make(0, f'broken {k}')); cycle(k, path, True, make(1, f'fixed {k}')); k += 1
    emit(type='end', at=now(), other_done=done.is_set(), grown=grown())
finally:
    done.set()
    for root in (A, B): cli(root, 'stop', '--until-start')
    for i, p in enumerate(d.rglob('*.log')): shutil.copy(p, out / f'daemon-{i}.log')
rows = [json.loads(l) for l in open(out / 'window.jsonl')]
print(mode, [r for r in rows if r['type'] in ('first', 'second', 'other_edit', 'other_end', 'end')])
for r in rows:
    if r['type'] in ('cycle', 'group'): print({k: v for k, v in r.items() if k not in ('type', 'steps')})
for i, p in enumerate(sorted(out.glob('daemon-*.log'))):
    text = p.read_text(errors='replace').replace(str(d), '')
    for why in ('held back', 'told as recorded', 'nothing told', 'no engine answer'): print(p.name, why, len(re.findall(why, text)))
