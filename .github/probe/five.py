"""PROBE ONLY (032-1256): five worktrees of the big project, each with one new file at the same time.
five.py <label> <package folder> <new work folder> <result.json>"""
import json, sys
from pathlib import Path
from big import Big, project, now, sleep


class Five(Big):
    def make(self):
        p, said = self.p, super().make()
        p.trees = [p.donor] + [p.base / f'l{n}' for n in range(4)]
        for n, t in enumerate(p.trees[1:]):
            p.git(p.donor, 'worktree', 'add', '-q', '--detach', t)
            p.packages(t)
            self.sessions[t] = f'{n + 2}1111111-1111-4111-8111-111111111111'
            p.sq(t, 'start')
            self.hook(t, 'SessionStart', source='startup')
        end = now() + 400
        while not self.rested():
            if now() > end:
                raise RuntimeError('the worktrees have no results: ' + str(self.sql('store', 'select worktree_id,count(*),count(key),sum(pending is not null) from test_file_keys group by 1')))
            sleep(1)
        self.idle(now() + 60)
        return said

    def rested(self):
        n = self.sql('store', 'select count(*),count(key),sum(pending is not null) from test_file_keys')
        bad = self.sql('store', "select count(*) from known_states where validity<>'current' or outcome<>'pass'")
        mark = self.sql('store', "select count(*) from meta where key like 'dev.withdrawn.%'")
        return bool(n and bad and mark) and n[0][0] == n[0][1] >= len(self.p.trees) * project.FILES and not n[0][2] and not bad[0][0] and not mark[0][0]

    def all(self):
        done = self.rested
        self.step('rest', None, 20, 20)
        def every(n):
            for t in self.p.trees:
                (t / f'note{n}.txt').write_text('x\n')
        for n in range(4):
            self.step(f'new file in each {n}', lambda: every(n), 15, 90, done)
        for n in range(3):
            self.step(f'new file in one {n}', lambda: (self.p.donor / f'one{n}.txt').write_text('x\n'), 12, 90, done)
        self.step('rest after', None, 30, 30)


label, package, work, result = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:5])
c = Five(label, package, work)
got = c.main() | dict(used=getattr(c, 'used', []))
result.write_text(json.dumps(got, indent=1) + '\n')
for s in got['steps']:
    if 'rows' in s:
        print(f"{label:8} {s['name']:22} rows {s['rows']:7} log {s['log_bytes'] / 1e6:8.2f} MB wrote {s['daemon_wrote'] / 1e6:8.2f} MB cpu {s['cpu']} {s['seconds']}s settled {s['settled']} lock {s['longest_lock']} unseen {s['unseen']} {s['tables']}")
for u in got['used']:
    print('USED', label, *u)
print('error', got['error'])
sys.exit(2 if got['error'] else 0)
