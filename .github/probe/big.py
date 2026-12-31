"""PROBE ONLY (032-1256): what one new file costs in a project of 2,555 test files and 43,435 tests.
big.py <label> <package folder> <new work folder> <result.json>"""
import contextlib, json, os, re, sqlite3, sys, threading, time
from pathlib import Path
sys.path.insert(0, 'bench/beta-check/load')
import processes, project, run
from run import now, sleep

project.FILES, project.TESTS = 2555, 17
project.CHECKS = project.FILES * project.TESTS
run.LIMIT = 1500


class Big(run.Check):
    def __init__(self, *a):
        super().__init__(*a)
        p = self.p
        p.trees, p.make = [p.donor], self.make
        self.state = p.donor / '.git/squeal'
        self.sessions = {p.donor: '11111111-1111-4111-8111-111111111111'}
        self.answers, self.seen, self.said = [], [], []

    def make(self):
        p, d = self.p, self.p.donor
        p.write()
        (d / 'data').mkdir()
        for n in range(3):
            (d / f'data/d{n}.txt').write_text(f'{n}\n')
        for n in range(4):
            how = "import { readdirSync } from 'node:fs';\nconst names = readdirSync(new URL('../data/', import.meta.url));\n" if n < 2 else \
                "const names = Object.keys(import.meta.glob('../data/*.txt'));\n"
            (d / f'test/lists{n}.test.mjs').write_text(f"import {{ expect, it }} from 'vitest';\n{how}for (let i = 0; i < 17; i++) it(`lists{n} case ${{i}}`, () => expect(names.length).toBeGreaterThan(2));\n".replace('${i}', '${i}'))
        (d / 'squeal.config.json').write_text(json.dumps(dict(coverage=dict(enabled=False), lint=dict(enabled=False))))
        p.run(d, 'npm', 'install', '--no-audit', '--no-fund', '--ignore-scripts')
        p.git(d, 'init', '-q', '-b', 'main')
        p.git(d, 'add', '.')
        p.git(d, 'commit', '-qm', 'first')
        other = p.base / 'other'
        p.git(p.base, 'clone', '-q', d, other)
        for n in range(3):
            for k in range(3):
                (other / f'came{n}-{k}.txt').write_text(f'{n} {k}\n')
            p.git(other, 'add', '.')
            p.git(other, 'commit', '-qm', f'three files {n}')
            p.git(d, 'fetch', '-q', other, f'main:in{n}')
        sleep(3)
        p.sq(d, 'start')
        end = now() + 900
        while now() < end:
            sleep(3)
            if p.listed(self.state / 'store.sqlite') < project.FILES:
                continue
            said = p.sq(d, 'run', '--all', '--wait', '100000', ok=False)
            print(round(now() - self.began), said[-300:].replace('\n', ' | '), flush=True)
            if self.rested():
                break
        else:
            raise RuntimeError('no complete run: ' + p.sq(d, 'status', '--full', ok=False)[-1500:])
        self.hook(d, 'SessionStart', source='startup')
        self.idle(now() + 60)
        return [p.sq(d, 'status', ok=False)]

    def rested(self):
        """Each listed test file has its key and its passes, and no test waits."""
        keys = self.sql('store', 'select count(*),count(key),sum(pending is not null) from test_file_keys')
        bad = self.sql('store', "select count(*) from known_states where validity<>'current' or outcome<>'pass'")
        n = self.sql('store', "select count(*) from known_states where validity='current'")
        return bool(keys and bad and n) and keys[0][0] == keys[0][1] >= project.FILES and not keys[0][2] and not bad[0][0] and n[0][0] >= project.CHECKS

    def wrote(self, name, text='x\n'):
        f = self.p.donor / name
        f.write_text(text)
        self.hook(self.p.donor, 'PostToolBatch', tool_calls=[dict(tool_name='Write', tool_use_id='t' + name, tool_input=dict(file_path=str(f), content=text))])

    def answer(self, name, n, new):
        d = self.p.donor
        if new:
            (d / f'beside{n}.txt').write_text('x\n')
        (d / 'src/only.mjs').write_text(f'export const only = 1; // {name} {n}\n')
        t = now()
        said = self.p.sq(d, 'status', '--wait', '60000', 'src/only.mjs', ok=False)
        self.answers.append((name, n, round(now() - t, 2), said[:700]))
        print(self.answers[-1], flush=True)

    def tree_cpu(self):
        """Processor seconds of the daemon with its ended threads, and of all it started, ended ones too (ticks of 10 ms)."""
        stat, below = {}, {}
        for d in os.scandir('/proc'):
            if d.name.isdigit():
                with contextlib.suppress(OSError):
                    x = Path(d.path, 'stat').read_text().rsplit(')', 1)[1].split()
                    stat[int(d.name)] = [int(v) / 100 for v in x[11:15]]
                    below.setdefault(int(x[1]), []).append(int(d.name))
        roots = []
        for pid in stat:
            with contextlib.suppress(OSError):
                line = Path(f'/proc/{pid}/cmdline').read_bytes().replace(b'\0', b' ').decode(errors='replace')
                if str(self.p.base) in line and processes.DAEMON.search(line):
                    roots.append(pid)
        own = sum(sum(stat[r][:2]) for r in roots)
        todo, seen, total = list(roots), set(), 0
        while todo:
            x = todo.pop()
            if x not in seen:
                seen.add(x); total += sum(stat[x]); todo += below.get(x, [])
        return own, total - own, sorted(roots)

    def step(self, name, *a, **k):
        x = self.tree_cpu()
        super().step(name, *a, **k)
        y = self.tree_cpu()
        self.used = getattr(self, 'used', []) + [(name, round(y[0] - x[0], 2), round(y[1] - x[1], 2), x[2] == y[2])]
        print('USED', self.used[-1], flush=True)

    def watch(self, name, path, text, *asked):
        """What the store and `squeal status` say between a new file and its listing."""
        d, stop, t0 = self.p.donor, threading.Event(), now()
        seen, said = [], []
        def store():
            last = None
            with contextlib.closing(sqlite3.connect(f'file:{self.state}/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
                while not stop.is_set():
                    with contextlib.suppress(sqlite3.OperationalError):
                        db.execute('begin')
                        got = dict(revision=db.execute('select max(number) from revisions').fetchone()[0],
                                   refined=[(k.split('.')[0] if 'refined' in k else k.split('.')[-1], str(v)[:60]) for k, v in db.execute("select key,value from meta where key like 'refined.%' or key like '%.asked'")],
                                   keys=db.execute('select count(key),max(revision),sum(pending is not null) from test_file_keys').fetchone(),
                                   listing=db.execute("select path,key is not null,revision,pending from test_file_keys where path like 'test/lists%' order by 1").fetchall(),
                                   states=db.execute("select validity,outcome,count(*) from known_states group by 1,2").fetchall(),
                                   lists=db.execute("select s.validity,s.outcome,count(*) from checks c join known_states s on s.check_id=c.id where test_path like 'test/lists%' group by 1,2").fetchall())
                        db.execute('commit')
                        if got != last:
                            seen.append((round(now() - t0, 3), got)); last = got
                    stop.wait(.005)
        def ask(at, args):
            sleep(max(0, t0 + at - now()))
            a = now(); text = self.p.sq(d, *args, ok=False)
            said.append((round(a - t0, 3), round(now() - t0, 3), ' '.join(args), text[:1100]))
        t = threading.Thread(target=store); t.start()
        ts = [threading.Thread(target=ask, args=(.3 + .06 * i, args)) for i, args in enumerate(asked * 6)]
        for x in ts: x.start()
        sleep(.3)
        seen.append((round(now() - t0, 3), 'the file is written'))
        (d / path).write_text(text)
        for x in ts: x.join()
        sleep(6)
        stop.set(); t.join()
        self.seen += [(name, *x) for x in seen]; self.said += [(name, *x) for x in sorted(said)]
        for x in seen: print('SEEN', name, *x, flush=True)
        for x in sorted(said): print('SAID', name, *x, flush=True)

    def all(self):
        d, done = self.p.donor, self.rested
        print(self.sql('store', 'select validity,outcome,count(*) from known_states group by 1,2'), flush=True)
        self.step('rest', None, 20, 20)
        for n in range(3):
            self.step(f'edit {n}', lambda: self.edit(d, 'src/only.mjs', 'only = 1', f'only = 1 + 0') if not n % 2 else self.edit(d, 'src/only.mjs', 'only = 1 + 0', 'only = 1'), 12, 90, done)
        for n in range(3):
            self.step(f'new file {n}', lambda: self.wrote(f'note{n}.txt'), 12, 90, done)
        for n in range(3):
            self.step(f'deleted file {n}', lambda: (d / f'note{n}.txt').unlink(), 12, 90, done)
        for n in range(3):
            self.step(f'commit {n}', lambda: self.p.git(d, 'merge', '-q', '--ff-only', f'in{n}'), 12, 90, done)
        for n in range(2):
            body = f"import {{ it }} from 'vitest';\nfor (let i = 0; i < 17; i++) it(`new{n} case ${{i}}`, () => {{}});\n"
            self.step(f'new test {n}', lambda: self.wrote(f'test/new{n}.test.mjs', body), 12, 90, lambda: done() and self.sql('store', "select count(*) from checks c join known_states s on s.check_id=c.id where test_path=?", f'test/new{n}.test.mjs')[0][0] >= 17)
        for n in range(3):
            self.step(f'answer alone {n}', lambda: self.answer('alone', n, False), 12, 90, done)
            self.step(f'answer beside {n}', lambda: self.answer('beside', n, True), 12, 90, done)
        for n in range(3):
            self.step(f'listed file {n}', lambda: self.wrote(f'data/new{n}.txt'), 12, 90, done)
        one, other, new = ('status', 'test/f000.test.mjs'), ('status', 'test/lists0.test.mjs'), ('status', 'test/lists2.test.mjs')
        self.step('watch plain', lambda: self.watch('plain', 'watched.txt', 'x\n', one, other, ('status',)), 12, 90, done)
        self.step('watch listed', lambda: self.watch('listed', 'data/watched.txt', 'x\n', one, other, new, ('status',)), 12, 90, done)
        body = "import { it } from 'vitest';\nit('watched', () => {});\n"
        self.step('watch test', lambda: self.watch('test', 'test/watched.test.mjs', body, one, other, ('status',)), 12, 90, done)
        self.step('rest after', None, 60, 60)


if __name__ == '__main__':
    label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
    c = Big(label, package, work)
    got = c.main() | dict(answers=c.answers, seen=c.seen, said=c.said, used=c.used)
    result.write_text(json.dumps(got, indent=1) + '\n')
    for s in got['steps']:
        if 'rows' in s:
            print(f"{label:8} {s['name']:18} rows {s['rows']:7} log {s['log_bytes'] / 1e6:8.2f} MB wrote {s['daemon_wrote'] / 1e6:8.2f} MB cpu {s['cpu']} {s['seconds']}s settled {s['settled']} lock {s['longest_lock']} unseen {s['unseen']} {s['tables']}")
    for u in got['used']:
        print('USED', label, *u)
    print('error', got['error'])
    sys.exit(2 if got['error'] else 0)
