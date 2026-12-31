"""rig.py measure <name>=<binary>... | series <binary>: what one saved file costs a daemon (032-1204, 032-1205)."""
import contextlib, json, os, random, re, shutil, sqlite3, subprocess as sp, sys, threading, time
from pathlib import Path
TOP = Path(os.environ['TMPDIR']).resolve()
LOG = Path('/home/runner/work/_temp/probe.log')
N, FUNCTIONS, SHORT, LONG = 500, 20, " AND outcome!='pass'", ''
SQL = """SELECT count(*) FILTER(WHERE outcome='fail' AND measure='complexity'), count(*) FILTER(WHERE outcome='fail' AND measure='crap'),
 count(*) FILTER(WHERE outcome='fail' AND measure='uncovered'), count(*) FILTER(WHERE outcome='unknown'),
 count(*) FILTER(WHERE outcome='pending')>0 FROM states WHERE worktree_id=?"""


class Rig:
    def __init__(self, base, squeal, n=N):
        shutil.rmtree(base, ignore_errors=True)
        self.base, self.squeal, self.n = base, squeal, n
        self.trees = [base / f'w{i}' for i in (1, 2, 3)]
        for d in ('home', 'tmp', 'run'):
            (base / d).mkdir(parents=True, mode=0o700)
        who = {f'GIT_{a}_{b}': v for a in ('AUTHOR', 'COMMITTER') for b, v in (('NAME', 'load'), ('EMAIL', 'load@example.org'))}
        self.env = who | dict(HOME=str(base / 'home'), TMPDIR=str(base / 'tmp'), XDG_RUNTIME_DIR=str(base / 'run'), PATH=os.environ['PATH'])
        first = self.trees[0]
        first.mkdir()
        files = {'package.json': '{"name":"x","type":"module"}', 'src/shared.mjs': 'export const shared = 1;\n',
                 'squeal.config.json': json.dumps(dict(nodeTest=[dict(name='app', include=['test/*.test.mjs'])], coverage=dict(enabled=True),
                                                       complexity=dict(enabled=True), baseline=dict(onStart='lookup-only')))}
        for i in range(n):
            files[f'src/m{i}.mjs'] = self.source(i, 0)
            files[f'test/t{i}.test.mjs'] = (f'import {{ test }} from "node:test";\nimport * as m from "../src/m{i}.mjs";\nimport {{ shared }} from "../src/shared.mjs";\n'
                                            'test("a", () => { for (const f of Object.values(m)) if (f(1) + shared < 0) throw new Error("x"); });\n')
        for p, t in files.items():
            (first / p).parent.mkdir(exist_ok=True)
            (first / p).write_text(t)
        self.do(first, 'git', 'init', '-qb', 'main'); self.do(first, 'git', 'add', '-A'); self.do(first, 'git', 'commit', '-qm', 'one')
        for t in self.trees[1:]:
            self.do(first, 'git', 'worktree', 'add', '-qb', t.name, t)
        self.store = first / '.git/squeal/store.sqlite'
        self.code = first / '.git/squeal/code.sqlite'

    @staticmethod
    def source(i, v, hard=False):
        out = [f'export function f{k}(x) {{ return x > {k} ? {i} : {v}; }}\n' for k in range(FUNCTIONS)]
        if hard:
            out.append('export function hard(x) {\n' + ''.join(f'  if (x === {k}) return {k};\n' for k in range(30)) + '  return 0;\n}\n')
        return ''.join(out)

    def do(self, cwd, *a, ok=True, wait=300):
        p = sp.run([str(x) for x in a], cwd=cwd, env=self.env, capture_output=True, text=True, timeout=wait)
        if ok and p.returncode:
            raise RuntimeError(f'{a[:4]} {p.returncode} {p.stdout[-800:]} {p.stderr[-800:]}')
        return p

    def sq(self, tree, *a, ok=False, wait=300):
        return self.do(tree, self.squeal, *a, ok=ok, wait=wait)

    def daemons(self):
        """pid: seconds of its own, of its ended children, bytes written."""
        out = {}
        for d in Path('/proc').iterdir():
            with contextlib.suppress(OSError, ValueError):
                if d.name.isdigit() and os.readlink(d / 'exe') == self.squeal:
                    f = (d / 'stat').read_text().rsplit(')', 1)[1].split()
                    io = dict(x.split(': ') for x in (d / 'io').read_text().splitlines())
                    cmd = (d / 'cmdline').read_bytes().replace(b'\0', b' ').decode()
                    out[int(d.name)] = [(int(f[11]) + int(f[12])) / 100, (int(f[13]) + int(f[14])) / 100, int(io['wchar']), cmd]
        return out

    def rest(self, seconds=1.5, limit=120):
        """Until no daemon has used the processor for some time."""
        end, last, since = time.monotonic() + limit, None, time.monotonic()
        while time.monotonic() < end:
            now = sum(v[0] + v[1] for v in self.daemons().values())
            if last is None or now - last > .02:
                last, since = now, time.monotonic()
            if time.monotonic() - since > seconds:
                return True
            time.sleep(.1)
        return False

    def ready(self):
        for t in self.trees:
            self.sq(t, 'start', ok=True)
            said = self.sq(t, 'run', '--all', '--wait', '280000').stdout.strip().splitlines()
            print(t.name, said[0][:200] if said else '-', flush=True)
        self.rest()
        print({p: (v[0], v[1], v[3][-90:]) for p, v in self.daemons().items()}, flush=True)

    def stop(self):
        for t in self.trees:
            self.sq(t, 'stop')


def used(rig, work, name, edits):
    LOG.write_text('')
    a = rig.daemons(); began = time.monotonic()
    work()
    wall = time.monotonic() - began
    calm = rig.rest()
    b = rig.daemons()
    own, kids, wrote = (sum(v[k] - a.get(p, [0, 0, 0])[k] for p, v in b.items()) for k in (0, 1, 2))
    lines = LOG.read_text().splitlines()
    code = [int(x.split()[1]) for x in lines if x.startswith('code ')]
    lists = [[int(n) for n in re.findall(r'\d+', x)] for x in lines if x.startswith('list ')]
    waits = [x[1] for x in lists]
    print(f'{name}: per edit daemon {own / edits * 1000:.0f} ms, children {kids / edits * 1000:.0f} ms, passed to write {wrote / edits / 1000:.0f} kB; '
          f'progress read {len(code) / edits:.2f} times, {sum(code) / edits / 1000:.2f} ms; {len(lists) / edits:.2f} listings, '
          f'rows with another revision only {sum(waits) / edits:.1f}, most {max(waits, default=0)}, written {sum(x[2] for x in lists) / edits:.1f}; {wall:.0f} s, calm {calm}, daemons {len(b)}', flush=True)


def measure(builds):
    rounds = 2
    for r in range(rounds):
        for name, binary in builds if r % 2 == 0 else builds[::-1]:
            rig = Rig(TOP / 'rig', binary)
            try:
                rig.ready()
                with contextlib.closing(sqlite3.connect(rig.code)) as db:
                    print(name, 'states', db.execute('SELECT worktree_id=(SELECT min(worktree_id) FROM states),outcome,count(*) FROM states GROUP BY 1,2').fetchall())
                    for more in (LONG, SHORT):
                        print('  plan', db.execute('EXPLAIN QUERY PLAN ' + SQL + more, ['x']).fetchall()[-1][-1])

                def edits(count=20):
                    for v in range(1, count + 1):
                        for k, t in enumerate(rig.trees):
                            i = (v * 7 + k * 101) % N
                            (t / f'src/m{i}.mjs').write_text(rig.source(i, v))
                        for k, t in enumerate(rig.trees):
                            i = (v * 7 + k * 101) % N
                            p = rig.sq(t, 'status', '--wait', '60000', f'src/m{i}.mjs')
                            if p.returncode:
                                print('  exit', p.returncode, p.stdout[-300:])

                used(rig, edits, f'{name} {r} edits in three worktrees', 60)

                def busy():
                    t = rig.trees[0]
                    (t / 'src/shared.mjs').write_text('export const shared = 2;\n')
                    time.sleep(1)
                    for v in range(10):
                        (t / f'src/m{v + 300}.mjs').write_text(rig.source(v + 300, v + 50))
                        time.sleep(1)
                    rig.sq(t, 'run', '--all', '--wait', '200000')

                used(rig, busy, f'{name} {r} edits while 500 files wait', 11)
            finally:
                rig.stop()


def series(binary):
    """The short read beside the long one, on every state of a store that real daemons write."""
    red = 0
    for seed in (1, 2, 3):
        dice, rig = random.Random(seed), Rig(TOP / 'series', binary, 30)
        seen, stop = {}, threading.Event()

        def watch():
            while not stop.is_set():
                with contextlib.suppress(sqlite3.OperationalError), contextlib.closing(sqlite3.connect(f'file:{rig.code}?mode=ro', uri=True, timeout=5)) as db:
                    db.execute('BEGIN')
                    for (tree,) in db.execute('SELECT DISTINCT worktree_id FROM states').fetchall():
                        a, b = (db.execute(SQL + m, [tree]).fetchone() for m in (LONG, SHORT))
                        seen[a, b] = seen.get((a, b), 0) + 1
                time.sleep(.02)

        LOG.write_text('')
        try:
            rig.ready()
            thread = threading.Thread(target=watch); thread.start()
            for step in range(40):
                t, i, op = dice.choice(rig.trees), dice.randrange(30), dice.randrange(9)
                f, x = t / f'src/m{i}.mjs', t / f'test/t{i}.test.mjs'
                if op < 3: f.write_text(rig.source(i, step, hard=dice.random() < .5))
                elif op == 3: f.unlink(missing_ok=True)
                elif op == 4: x.unlink(missing_ok=True)
                elif op == 5: f.write_text('export function broken( {\n')
                elif op == 6:
                    rig.do(t, 'git', 'add', '-A'); rig.do(t, 'git', 'commit', '-qm', f's{step}', '--allow-empty')
                    other = dice.choice(['main', 'w2', 'w3'])
                    rig.do(t, 'git', 'checkout', '-q', '--detach', other)
                elif op == 7: rig.sq(t, 'stop'); rig.sq(t, 'start')
                else: rig.do(t, 'git', 'checkout', '-q', '--', '.', ok=False)
                if dice.random() < .5: rig.sq(t, 'status', '--wait', '20000')
            rig.rest()
            stop.set(); thread.join()
            # What each daemon itself read last is what the long way finds at rest.
            last = {}
            for line in LOG.read_text().splitlines():
                if line.startswith('code '):
                    _, _, tree, *v = line.split()
                    last[tree] = tuple(int(n) for n in v)
            with contextlib.closing(sqlite3.connect(rig.code)) as db:
                for tree, said in last.items():
                    now = db.execute(SQL, [tree]).fetchone()
                    print('  at rest', now == said, now, said); red += now != said
        finally:
            stop.set(); rig.stop()
        wrong = [k for k in seen if k[0] != k[1]]
        red += len(wrong)
        print(f'seed {seed}: {sum(seen.values())} looks, {len(seen)} different counts, {sum(1 for a, _ in seen if a[4])} of them with work, {len(wrong)} unequal {wrong[:3]}', flush=True)
        # A planted fault: a short read that leaves out what is unknown is seen.
        with contextlib.closing(sqlite3.connect(rig.code)) as db:
            print('  planted: states', db.execute('SELECT outcome,count(*) FROM states GROUP BY 1').fetchall())
    return red


if sys.argv[1] == 'measure':
    measure([a.split('=') for a in sys.argv[2:]])
else:
    sys.exit(1 if series(sys.argv[2]) else 0)
