"""PROBE ONLY (032-1256): what one new file costs in a project of 2,555 test files and 43,435 tests.
big.py <label> <package folder> <new work folder> <result.json>"""
import contextlib, json, re, sqlite3, sys, threading, time
from pathlib import Path
sys.path.insert(0, 'bench/beta-check/load')
import project, run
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

    def watch(self):
        """What the store and `squeal status` say between a new file and its listing."""
        d, stop, t0 = self.p.donor, threading.Event(), now()
        def store():
            last = None
            with contextlib.closing(sqlite3.connect(f'file:{self.state}/store.sqlite?mode=ro', uri=True, timeout=5)) as db:
                while not stop.is_set():
                    with contextlib.suppress(sqlite3.OperationalError):
                        db.execute('begin')
                        got = (db.execute('select validity,pending_phase,count(*) from known_states group by 1,2').fetchall(),
                               db.execute('select count(key),max(revision),min(revision),sum(pending is not null) from test_file_keys').fetchone(),
                               db.execute('select max(number) from revisions').fetchone())
                        db.execute('commit')
                        if got != last:
                            self.seen.append((round(now() - t0, 3), got)); last = got
                    stop.wait(.015)
        t = threading.Thread(target=store); t.start()
        sleep(.3)
        self.seen.append((round(now() - t0, 3), 'the file is written'))
        (d / 'watched.txt').write_text('x\n')
        last = {}
        while now() - t0 < 14:
            for args in (('status', 'test/f000.test.mjs'), ('status',)):
                a = now(); said = self.p.sq(d, *args, ok=False); b = now()
                if said != last.get(args):
                    self.said.append((round(a - t0, 3), round(b - t0, 3), ' '.join(args), said[:900])); last[args] = said
        stop.set(); t.join()
        for x in self.seen + self.said:
            print(x, flush=True)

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
        self.step('watch', self.watch, 12, 90, done)
        self.step('rest after', None, 60, 60)


if __name__ == '__main__':
    label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
    c = Big(label, package, work)
    got = c.main() | dict(answers=c.answers, seen=c.seen, said=c.said)
    result.write_text(json.dumps(got, indent=1) + '\n')
    for s in got['steps']:
        if 'rows' in s:
            print(f"{label:8} {s['name']:18} rows {s['rows']:7} log {s['log_bytes'] / 1e6:8.2f} MB wrote {s['daemon_wrote'] / 1e6:8.2f} MB cpu {s['cpu']} {s['seconds']}s settled {s['settled']} lock {s['longest_lock']} unseen {s['unseen']} {s['tables']}")
    print('error', got['error'])
    sys.exit(2 if got['error'] else 0)
