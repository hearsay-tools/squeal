"""Ten edits of a file that no test reads, on a store that stable made: edits.py <stable> <work> <label=package>...
Rows by statement of the native writer, as `Cost per edit` of the beta check counts them."""
import collections, json, os, subprocess as sp, sys, time, traceback
from pathlib import Path
import project, run, scale
from project import CHECKS, FILES

INPUT = 'beta-load.mts'
LOOSE = 24


class Project(project.Project):
    def write(self):
        super().write()
        for i in range(LOOSE):                  # Squeal withdraws these at each edit: what they load is not known for sure
            f = self.donor / f'test/f{i:03}.test.mjs'
            more = ("export const a = import.meta.glob('../absent/**/*.json');\n", "export const a = import.meta.glob('/absent/*.json');\n",
                    "export const a = import.meta.glob(['../src/none-*.mjs', '../../outside/*.mjs']);\n")[i % 3]
            f.write_text(f.read_text() + more)
        (self.donor / 'src/lazy.mjs').write_text('export const lazy = 1;\n')
        (self.donor / 'data/a').mkdir(parents=True)
        (self.donor / 'data/a/one.json').write_text('{}\n')

    def make(self):
        said = super().make()
        (self.home / '.config/squeal/pools.json').unlink()      # no other machine
        for t in self.trees[1:]:                # and nothing left to run
            self.git(t, 'reset', '-q', '--hard', 'main')
        return said


class Check(scale.Check):
    def start(self):
        for t in self.p.trees:
            self.p.sq(t, 'start')
            self.hook(t, 'SessionStart', source='startup')

    def keyed(self):
        return dict(self.sql('store', 'select worktree_id,count(key) from test_file_keys group by 1'))

    def edits(self, label):
        p = self.p
        for t in p.trees:
            (t / INPUT).write_text("export const title = 'initial'\n")
        run.sleep(5)
        print(label, 'at rest after', self.rest(), 'keyed', self.keyed(), flush=True)
        out, tests = [], self.sql('store', 'select count(*) from results')
        for i in range(10):
            before, wrote, begin = self.keyed(), self.sample()[3], time.time()
            (p.trees[i % 3] / INPUT).write_text(f'export const n = {i}\n')
            lost, start = 0, run.now()
            while run.now() - start < 4 or (run.now() - start < 60 and not self.listed()):
                got = self.keyed()
                lost = max(lost, max(before[k] - got.get(k, 0) for k in before))
                run.sleep(.05)
            run.sleep(3)
            out.append(dict(begin=begin, end=time.time(), withdrawn=lost, wrote_mb=round((self.sample()[3] - wrote) / 1e6, 1)))
        print('EDITS', json.dumps(dict(label=label, checks=CHECKS, files=FILES, withdrawn=[x['withdrawn'] for x in out], wrote_mb=[x['wrote_mb'] for x in out],
              results=[tests, self.sql('store', 'select count(*) from results')])), flush=True)
        self.report(label, out)

    def report(self, label, windows):
        found = sp.run(['sudo', 'find', str(self.p.base), '/tmp', '-name', 'rows_probe.txt', '-not', '-path', '*/node_modules/*'], capture_output=True, text=True).stdout.split()
        if not found:
            print('NO PROBE FILE', label, flush=True)
            return
        text = ''.join(Path(f).read_text() for f in found)
        by, txs, total = collections.defaultdict(lambda: [0, 0, 0]), [], 0
        for line in text.splitlines():
            kind, at, *rest = line.split('\t')
            hit = next((i for i, w in enumerate(windows) if w['begin'] <= float(at) < w['end']), None)
            if hit is None:
                continue
            if kind == 'TX':
                if rest[1].startswith('Main'):
                    total += int(rest[2])
                txs.append((hit, round(float(at) - windows[hit]['begin'], 2), rest[1], int(rest[2])))
            else:
                e = by[rest[3]]
                for k in range(3):
                    e[k] += int(rest[k])
        print('ROWS', label, 'per edit, Main', total / 10, flush=True)
        for sql, (n, direct, rows) in sorted(by.items(), key=lambda x: -x[1][2])[:40]:
            print(f'STATEMENT {label} runs {n / 10:.1f} direct {direct / 10:.1f} with triggers {rows / 10:.1f} | {sql}')
        for tx in [t for t in txs if t[0] in (4, 5) and t[3] > 5]:
            print('TX', label, tx)

    def main(self, arms):
        for said in self.p.make():
            print(said[:200], flush=True)
        self.state.mkdir(exist_ok=True)
        self.began = run.now()
        self.start()
        end = run.now() + 1200
        while not self.known():
            if run.now() > end:
                print(self.sql('store', 'select worktree_id,validity,outcome,count(*) from known_states group by 1,2,3'), self.keyed())
                raise RuntimeError('the results never came')
            run.sleep(1)
        print('stable has all after', round(run.now() - self.began), 's', flush=True)
        self.edits('stable')
        for label, package in arms:
            for t in self.p.trees:
                self.p.sq(t, 'stop', ok=False)
            run.sleep(3)
            self.package, self.native = package, True
            self.p.squeal = [str(package / 'bin/squeal')]
            self.start()
            end = run.now() + 90
            while not self.known() and run.now() < end:
                run.sleep(1)
            print(label, self.p.sq(self.p.trees[0], '--version', ok=False), 'known', self.known(), self.sql('store', 'select worktree_id,validity,outcome,count(*) from known_states group by 1,2,3'), flush=True)
            self.edits(label)


if __name__ == '__main__':
    run.Project = Project
    stable, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    check, rc = Check('stable', stable, work), 0
    try:
        check.main([(a, Path(b).resolve()) for a, b in (x.split('=') for x in sys.argv[3:])])
    except Exception:
        traceback.print_exc(); rc = 2
    for t in check.p.trees:
        check.p.sq(t, 'stop', ok=False)
    for log in (check.state / 'logs').glob('*'):
        if rc and log.is_file():
            print('LOG', log.name, log.read_text(errors='replace')[-3000:])
    sys.exit(rc)
