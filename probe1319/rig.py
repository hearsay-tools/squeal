"""rig.py <name>=<binary>...: worktrees of one repository that start together (032-1314)."""
import contextlib, hashlib, json, os, re, shutil, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
TOP, FROM, LOG = Path(os.environ['TMPDIR']).resolve(), Path(os.environ['CORPUS']), Path('/home/runner/work/_temp/probe.log')
CODE = re.compile(r'\.(ts|tsx|mts|cts|js|jsx|mjs|cjs|py)$')
base, trees = TOP / 'rig', [TOP / f'rig/w{i}' for i in (1, 2, 3, 4)]
who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'load'), ('EMAIL', 'load@example.org'))}
ENV = who | dict(HOME=str(base / 'home'), TMPDIR=str(base / 'tmp'), XDG_RUNTIME_DIR=str(base / 'run'), PATH=os.environ['PATH'])
HARD = 'export function hard(x) {\n' + ''.join(f'  if (x === {k}) return {k};\n' for k in range(30)) + '  return 0;\n}\n'


def do(cwd, *a, ok=True):
    p = sp.run([str(x) for x in a], cwd=cwd, env=ENV, capture_output=True, text=True, timeout=300)
    if ok and p.returncode:
        raise RuntimeError(f'{a[:4]} {p.returncode} {p.stdout[-800:]} {p.stderr[-800:]}')
    return p


def make():
    for d in ('home', 'tmp', 'run', 'w1'):
        (base / d).mkdir(parents=True, mode=0o700)
    first = trees[0]
    names = [p for p in sp.run(['git', 'ls-files', '-z'], cwd=FROM, capture_output=True, text=True).stdout.split('\0') if CODE.search(p)]
    for p in names:
        to = first / 'src' / p
        to.parent.mkdir(parents=True, exist_ok=True); shutil.copyfile(FROM / p, to)
    for p, t in {'package.json': '{"name":"x","type":"module"}', 'own/a.mjs': HARD + 'export function cold(x) {\n  return x + 1;\n}\n',
                 'own/a.test.mjs': 'import { test } from "node:test";\nimport { hard } from "./a.mjs";\ntest("a", () => { hard(1); });\n',
                 'squeal.config.json': json.dumps(dict(nodeTest=[dict(name='app', include=['own/*.test.mjs'])], complexity=dict(enabled=True)))}.items():
        (first / p).parent.mkdir(exist_ok=True); (first / p).write_text(t)
    do(first, 'git', 'init', '-qb', 'main'); do(first, 'git', 'add', '-Af'); do(first, 'git', 'commit', '-qm', 'one')
    for t in trees[1:]:
        do(first, 'git', 'worktree', 'add', '-qb', t.name, t)
    print('files', len(names), flush=True)


STORE = trees[0] / '.git/squeal'


class Watch:
    """The daemon's processor time is that of its process, its threads only split it."""
    def __init__(self, squeal):
        self.squeal, self.on, self.anon, self.first, self.last = squeal, True, 0, {}, {}
        self.thread = threading.Thread(target=self.loop); self.thread.start()

    def pids(self):
        for d in Path('/proc').iterdir():
            with contextlib.suppress(OSError):
                if d.name.isdigit() and os.readlink(d / 'exe') == self.squeal:
                    yield int(d.name)

    def cpu(self):
        own = kids = 0
        for pid in self.pids():
            with contextlib.suppress(OSError):
                f = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()
                own += int(f[11]) + int(f[12]); kids += int(f[13]) + int(f[14])
        return own / 100, kids / 100

    def loop(self):
        while self.on:
            for pid in self.pids():
                with contextlib.suppress(OSError, ValueError):
                    self.anon = max(self.anon, int(re.search(r'RssAnon:\s+(\d+)', Path(f'/proc/{pid}/status').read_text())[1]))
                for d in Path(f'/proc/{pid}/task').glob('*'):
                    with contextlib.suppress(OSError, ValueError):
                        self.last[pid, d.name] = (d / 'comm').read_text().strip(), int((d / 'schedstat').read_text().split()[0]) / 1e9
            time.sleep(.1)

    def lane(self):
        return sum(v for n, v in self.last.values() if n.startswith('code.sqlite'))

    def end(self):
        self.on = False; self.thread.join()


def ask(sql, *a):
    with contextlib.suppress(sqlite3.OperationalError), contextlib.closing(sqlite3.connect(f'file:{STORE}/code.sqlite?mode=ro', uri=True, timeout=5)) as db:
        return db.execute(sql, a).fetchall()
    return []


def rest(w, seconds=2, limit=240):
    end, last, since = time.monotonic() + limit, -1, time.monotonic()
    while time.monotonic() < end:
        now = sum(w.cpu())
        if now - last > .03:
            last, since = now, time.monotonic()
        if time.monotonic() - since > seconds:
            return True
        time.sleep(.1)
    return False


def digest():
    out = {}
    for w, *row in ask("SELECT worktree_id,path,qualified_name,occurrence,measure,outcome,value,threshold,blob FROM states JOIN checks ON check_id=id ORDER BY 1,2,3,4,5"):
        out.setdefault(w, hashlib.sha1()).update(repr(row).encode())
    return [h.hexdigest()[:10] for h in out.values()]


def run(name, squeal, what, n, edit=False, after=False):
    shutil.rmtree(STORE, ignore_errors=True); LOG.write_text('')
    w, began, zero, done = Watch(squeal), time.monotonic(), time.time() * 1000, {}
    starts = [sp.Popen([squeal, 'start'], cwd=t, env=ENV, stdout=sp.DEVNULL, stderr=sp.DEVNULL) for t in trees[:n]]
    at = told = None
    victim = trees[0] / 'src/vitest.config.ts'
    if not victim.exists():
        victim = next((trees[0] / 'src/src').rglob('*.ts'))
    text = victim.read_text()
    while len(done) < n or (edit and not told):
        for key, value in ask("SELECT key,value FROM meta WHERE key LIKE 'pass:%'"):
            with contextlib.suppress(ValueError, TypeError):
                if json.loads(value)['revision'] is not None:
                    done.setdefault(key, time.monotonic() - began)
        if edit and at is None and w.lane() > 3:
            victim.write_text(text + HARD); at = time.monotonic()
        if at and not told and ask("SELECT 1 FROM states JOIN checks ON check_id=id WHERE path=? AND qualified_name='hard' AND outcome='fail'", str(victim.relative_to(trees[0]))):
            told = time.monotonic() - at
        if time.monotonic() - began > 300:
            print('   NOT DONE', done); break
        time.sleep(.05)
    calm = rest(w); own, kids = w.cpu()
    lines = [l.split() for l in LOG.read_text().splitlines()]
    kept = sum(int(l[-1]) for l in lines if l[0] == 'kept')
    stored, files = ask('SELECT count(*) FROM counts')[0][0], ask('SELECT count(DISTINCT blob||language) FROM files WHERE too_big=0')[0][0]
    print(f'== {what} / {name}: daemon {own:.1f} children {kids:.1f} s; first results {" ".join(f"{v:.1f}" for v in sorted(done.values()))} s; counts written {kept}, stored {stored}, files {files}; '
          f'RssAnon {w.anon / 1024:.0f} MB' + (f'; told {told:.1f} s after the edit' if told else ''), '' if calm else 'NOT CALM', flush=True)
    by = {}
    for (_, _), (t, v) in w.last.items():
        by[t] = by.get(t, 0) + v
    top = sorted(by.items(), key=lambda x: -x[1])
    print('   threads:', ', '.join(f'{t} {v:.1f}' for t, v in top[:9]), f'; not seen {own - sum(by.values()):.1f} s')
    print('   passes:', ' '.join(f'{int(l[3]) / 1e6:.1f}/{int(l[4]) / 1e6:.1f}{"!" if l[5] == "cut" else ""}' for l in lines if l[0] == 'pass' and l[1] == 'code.sqlite'), '; states', *digest(), flush=True)
    writer = {}
    for l in lines:
        if l[0] == 'writer':
            k = ' '.join(l[1:-1]); writer.setdefault(k, [0, 0]); writer[k][0] += 1; writer[k][1] += int(l[-1])
    print('   writer, s (jobs):', ', '.join(f'{k} {v / 1e6:.1f} ({c})' for k, (c, v) in sorted(writer.items(), key=lambda x: -x[1][1])))
    print('   RssAnon MB:', ', '.join(f'{l[2]} {l[3]} at {(int(l[1]) - zero) / 1000:.2f}' for l in lines if l[0] == 'anon'))
    if after:
        print('   rows', ask('SELECT measure,outcome,count(*) FROM states GROUP BY 1,2'), ask('SELECT count(*) FROM checks'), 'bytes', (STORE / 'code.sqlite').stat().st_size, ask('SELECT sum(length(functions)+length(errors)) FROM counts'), flush=True)
    for t in trees[:n]:
        do(t, squeal, 'stop', ok=False)
    for s in starts:
        s.wait()
    while any(True for _ in w.pids()):
        time.sleep(.1)
    w.end(); victim.write_text(text)


CONFIG = 'squeal.config.json'


def ended(name, squeal, how, wait):
    """The daemon ends in the middle of the first judgement of w2. Afterwards w2 must have the states of w1."""
    shutil.rmtree(STORE, ignore_errors=True); LOG.write_text('')
    w, two, text = Watch(squeal), trees[:2], (trees[1] / CONFIG).read_text()
    go = lambda ts: [sp.Popen([squeal, 'start'], cwd=t, env=ENV, stdout=sp.DEVNULL, stderr=sp.DEVNULL) for t in ts]
    starts = go(two[:1]); rest(w, 4)
    first = {k.split(':')[1] for k, in ask("SELECT key FROM meta WHERE key LIKE 'coverage:%' AND key NOT LIKE 'coverage:%:%'")}
    starts += go(two[1:]); end, seen = time.monotonic() + 120, []
    while time.monotonic() < end and not seen:
        seen = [i for k, in ask("SELECT key FROM meta WHERE key LIKE 'pass:%'") if (i := k.split(':')[1]) not in first and ask("SELECT 1 FROM states WHERE worktree_id=? AND measure!='complexity' LIMIT 1", i)]; time.sleep(.002)
    time.sleep(wait)
    inside = ask("SELECT outcome,count(*) FROM states WHERE worktree_id=? AND measure!='complexity' GROUP BY 1", seen[0]) if seen else None
    if how == 'kill':
        for pid in w.pids(): os.kill(pid, 9)
    elif how == 'stop':
        do(two[1], squeal, 'stop', ok=False)
    else:
        (two[1] / CONFIG).write_text(json.dumps(json.loads(text) | dict(crap=dict(threshold=5))))
    begun = [i for i in seen if not ask("SELECT 1 FROM meta WHERE key=?", f'coverage:{i}')]
    if how != 'threshold':
        time.sleep(.5); starts += go(two)
    rest(w, 4)
    if how == 'threshold':
        (two[0] / CONFIG).write_text((two[1] / CONFIG).read_text()); rest(w, 4)
    states, told = digest(), ask("SELECT worktree_id,kind,count(*) FROM transitions GROUP BY 1,2")
    crap = ask("SELECT worktree_id,measure,outcome,count(*) FROM states WHERE measure!='complexity' AND outcome!='unknown' GROUP BY 1,2,3")
    left = ask("SELECT key FROM meta WHERE key LIKE 'coverage:%:'") + ask("SELECT DISTINCT worktree_id FROM states WHERE worktree_id LIKE '% recount'")
    other = [t for t in told if t[0] not in first]
    good = len(states) == 2 and len(set(states)) == 1 and not left and not other and not (begun and {o for o, _ in inside} & {'pass', 'fail'})
    print(f'== {how} +{wait} / {name}:', 'SAME' if good else 'DIFFERENT', f'states judged before {inside}, begun after {len(begun)}; states', *states, '; transitions', told, '; not unknown', crap, '; left', left, flush=True)
    for t in two:
        do(t, squeal, 'stop', ok=False); (t / CONFIG).write_text(text)
    for p in starts: p.wait()
    while any(True for _ in w.pids()): time.sleep(.1)
    w.end()


LOG.touch(); make()
builds = [a.split('=') for a in sys.argv[1:]]
for how, wait in (('kill', 0), ('kill', .1), ('kill', .3), ('stop', 0), ('stop', .2), ('threshold', 0), ('threshold', .2)):
    ended(*builds[-1], how, wait)
for r in range(int(os.environ['ROUNDS'])):
    order = builds[r % len(builds):] + builds[:r % len(builds)]
    for name, squeal in order:
        run(name, squeal, 'four together', 4)
        run(name, squeal, 'one, edited meanwhile', 1, edit=True)
    for i in range(4):
        for name, squeal in order[::1 if i % 2 else -1]:
            run(name, squeal, 'one alone', 1, after=r == i == 0)
