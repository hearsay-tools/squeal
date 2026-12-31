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
        self.cli = os.environ['STABLE_CLI'] if '/stable/' in squeal else None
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
            out.append('export function hard(x) {\n' + ''.join(f'  if (x === {k}) return {k};\n' for k in range(30)) + '  return 0;\n}\nfunction never(x) {\n  return x ? 1 : 2;\n}\n')
        return ''.join(out)

    def do(self, cwd, *a, ok=True, wait=300):
        p = sp.run([str(x) for x in a], cwd=cwd, env=self.env, capture_output=True, text=True, timeout=wait)
        if ok and p.returncode:
            raise RuntimeError(f'{a[:4]} {p.returncode} {p.stdout[-800:]} {p.stderr[-800:]}')
        return p

    def sq(self, tree, *a, ok=False, wait=300):
        return self.do(tree, self.squeal, *a, ok=ok, wait=wait)

    def daemons(self):
        """pid: seconds of its own, of its ended children, bytes written, command line."""
        out = {}
        for d in Path('/proc').iterdir():
            with contextlib.suppress(OSError, ValueError):
                if not d.name.isdigit():
                    continue
                exe = os.readlink(d / 'exe')
                if exe != self.squeal and not exe.endswith('/node'):
                    continue
                words = (d / 'cmdline').read_bytes().decode().split('\0')
                if exe != self.squeal and not (self.cli and self.cli in words[:4] and not {'status', 'run', 'start', 'stop'} & set(words[2:4])):
                    continue
                f = (d / 'stat').read_text().rsplit(')', 1)[1].split()
                io = dict(x.split(': ') for x in (d / 'io').read_text().splitlines())
                out[int(d.name)] = [(int(f[11]) + int(f[12])) / 100, (int(f[13]) + int(f[14])) / 100, int(io['wchar']), ' '.join(words)]
        return out

    def threads(self, seen):
        """Microseconds of each thread so far, by pid, tid and name. One that has ended keeps its last."""
        for pid in self.pids:
            for d in Path(f'/proc/{pid}/task').glob('*'):
                with contextlib.suppress(OSError, ValueError):
                    seen[pid, d.name] = [(d / 'comm').read_text().strip(), int((d / 'schedstat').read_text().split()[0]) / 1000]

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


def group(name):
    return re.sub(r'[-:/ ]?[0-9a-f]{5,}$|\d+$', '', name)[:15]


def used(rig, work, name, edits):
    LOG.write_text('')
    a = rig.daemons(); rig.pids = list(a); before, after, stop = {}, {}, threading.Event()
    rig.threads(before)

    def watch():
        while not stop.wait(.2):
            rig.threads(after)
    began = time.monotonic(); thread = threading.Thread(target=watch); thread.start()
    work()
    wall = time.monotonic() - began
    calm = rig.rest()
    stop.set(); thread.join(); rig.threads(after)
    b = rig.daemons()
    own, kids, wrote = (sum(v[k] - a.get(p, [0, 0, 0])[k] for p, v in b.items()) for k in (0, 1, 2))
    lines = [x.split() for x in LOG.read_text().splitlines()]
    print(f'== {name}: daemon {own:.2f} s, children {kids:.1f} s, wall {wall:.1f} s, per edit {own / edits * 1000:.0f} ms; passed to write {wrote / 1e6:.1f} MB; calm {calm}, daemons {len(b)}', flush=True)
    by = {}
    for k, (comm, us) in after.items():
        by.setdefault(group(comm), [0, 0]); by[group(comm)][0] += us - before.get(k, ['', 0])[1]; by[group(comm)][1] += 1
    seen = sum(v[0] for v in by.values()) / 1e6
    print('   threads:', ', '.join(f'{n} {v[0] / 1e6:.2f} s ({v[1]})' for n, v in sorted(by.items(), key=lambda x: -x[1][0])[:14]), f'; all seen {seen:.2f} s', flush=True)
    passes = [x for x in lines if x[0] == 'pass' and x[1].startswith('code')]
    if passes:
        rows = [x for x in lines if x[0] == 'rows']
        took = sorted(int(x[3]) for x in passes)
        print(f'   passes {len(passes)}: cut {sum(x[5] == "cut" for x in passes)}, with rows {sum(x[2] != "0" for x in rows)}, with a summary only {sum(x[2] == "0" and x[3] != "0" for x in rows)}, counted {sum(x[0] == "counted" for x in lines)}; '
              f'lane {sum(int(x[4]) for x in passes) / 1e6:.2f} s of processor, {sum(int(x[3]) for x in passes) / 1e6:.2f} s of time, middle {took[len(took) // 2] / 1000:.1f} ms, longest {took[-1] / 1000:.0f} ms')
        asks = {}
        for x in lines:
            if x[0] == 'ask':
                k = f'{x[1].rsplit("/", 1)[-1]} {x[2]} {x[3]}'; asks.setdefault(k, [0, 0]); asks[k][0] += 1; asks[k][1] += int(x[4])
        print('   asked:', '; '.join(f'{k} {n}' for k, (n, _) in sorted(asks.items(), key=lambda x: -x[1][0])), f'; owner {sum(v[1] for v in asks.values()) / 1e6:.2f} s', flush=True)
    steps = [x for x in lines if x[0] == 'step']
    if steps:
        print(f'   steps {len(steps)}: judged none {sum(x[4] == "0" for x in steps)}, unfinished {sum(x[6] == "true" for x in steps)}, processor {sum(int(x[3]) for x in steps) / 1e6:.2f} s, time {sum(float(x[2]) for x in steps) / 1e3:.2f} s; asked soon {sum(x[0] == "soon" for x in lines)}', flush=True)


SEEN = """SELECT s.measure FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path=? AND s.outcome='fail'"""


def told(rig, edits, name):
    """How long after each save the findings of that file were in the store."""
    late, stop = {}, threading.Event()

    def watch():
        while not stop.wait(.01):
            with contextlib.suppress(sqlite3.OperationalError), contextlib.closing(sqlite3.connect(f'file:{rig.code}?mode=ro', uri=True, timeout=5)) as db:
                for path, at in list(edits.items()):
                    for (m,) in db.execute(SEEN, [path]).fetchall():
                        late.setdefault((path, m), time.monotonic() - at)

    thread = threading.Thread(target=watch); thread.start()

    def end():
        stop.set(); thread.join()
        for m in ('complexity', 'crap', 'uncovered'):
            v = [late.get((p, m)) for p in edits]
            print(f'   {name} {m}:', ' '.join('never' if x is None else f'{x * 1000:.0f}' for x in v), 'ms', flush=True)
    return end


def measure(builds):
    for r in range(int(os.environ['ROUNDS'])):
        for name, binary in builds[r % len(builds):] + builds[:r % len(builds)]:
            rig = Rig(TOP / 'rig', binary)
            try:
                for t in rig.trees:
                    rig.sq(t, 'start', ok=True)
                rig.rest()
                if not r:
                    print({p: v[3][-110:] for p, v in rig.daemons().items()}, flush=True)

                def first():
                    for t in rig.trees:
                        said = rig.sq(t, 'run', '--all', '--wait', '280000').stdout.strip().splitlines()
                        print('  ', t.name, said[0][:160] if said else '-', flush=True)
                used(rig, first, f'{name} {r} first run of all', 1)

                def edits(count=20):
                    for v in range(1, count + 1):
                        for k, t in enumerate(rig.trees):
                            (t / f'src/m{(v * 7 + k * 101) % N}.mjs').write_text(rig.source((v * 7 + k * 101) % N, v))
                        for k, t in enumerate(rig.trees):
                            p = rig.sq(t, 'status', '--wait', '60000', f'src/m{(v * 7 + k * 101) % N}.mjs')
                            if p.returncode:
                                print('  exit', p.returncode, p.stdout[-300:])
                used(rig, edits, f'{name} {r} edits in three worktrees', 60)

                def one(at={}):
                    at.clear(); end = told(rig, at, 'after one edit, told')
                    for v in range(8):
                        p = f'src/m{v + 400}.mjs'
                        (rig.trees[0] / p).write_text(rig.source(v + 400, 90, True)); at[p] = time.monotonic()
                        time.sleep(1.2)
                    time.sleep(1); end()
                used(rig, one, f'{name} {r} single edits', 8)

                def busy(at={}):
                    t = rig.trees[0]; at.clear(); clock = {}; end = told(rig, at, 'beside 500 files, told')
                    (t / 'src/shared.mjs').write_text('export const shared = 2;\n')
                    time.sleep(1)
                    for v in range(10):
                        p = f'src/m{v + 300}.mjs'
                        (t / p).write_text(rig.source(v + 300, v + 50, True)); at[p] = time.monotonic(); clock[v + 300] = time.time() * 1000
                        time.sleep(1)
                    said = rig.sq(t, 'run', '--all', '--wait', '200000').stdout.strip().splitlines()
                    print('  ', said[0][:160] if said else '-')
                    time.sleep(1); end()
                    with contextlib.closing(sqlite3.connect(rig.store)) as db:
                        for what in ('start', 'end'):
                            print(f'   runs of those files {what}:', *[db.execute(f'SELECT min({what}ed_at)-? FROM runs WHERE test_files LIKE ? AND started_at>=?', [at, f'%t{i}.test.mjs%', at]).fetchone()[0] for i, at in clock.items()], 'ms')
                used(rig, busy, f'{name} {r} edits while 500 files wait', 11)

                def waits():
                    t = rig.trees[0]; took = []
                    (t / 'src/shared.mjs').write_text('export const shared = 3;\n')
                    end = time.monotonic() + 25
                    while time.monotonic() < end:
                        i = 7 * len(took) % N; name = f'test/t{i}.test.mjs' if len(took) % 2 else f'src/m{i}.mjs'
                        at = time.monotonic(); p = rig.sq(t, 'status', '--wait', '30000', name)
                        took.append(f'{time.monotonic() - at:.1f}' + ('' if not p.returncode else f'!{p.returncode}'))
                    print('   waits for one file, s:', len(took), ' '.join(took[:60]))
                    rig.sq(t, 'run', '--all', '--wait', '200000')
                used(rig, waits, f'{name} {r} waits while 500 files run', 1)
                with contextlib.closing(sqlite3.connect(rig.code)) as db:
                    print('   at rest', db.execute('SELECT measure,outcome,count(*) FROM states GROUP BY 1,2').fetchall(), flush=True)
            finally:
                rig.stop()


measure([a.split('=') for a in sys.argv[1:]])
