"""One store that stable, a beta and this one read and write in turn: ways.py <work> <label=package>... (in that order).
At each change of version no daemon runs, and the source changes meanwhile. No old result may be shown as current
then, none may stay out, and a file that nothing touched has its result at once."""
import json, re, sqlite3, sys, time, traceback
from pathlib import Path
import project, run
from project import FILES, TITLE

now, sleep = time.monotonic, time.sleep
ROWS = """select w.root, count(*), count(distinct k.revision), min(k.revision), max(k.revision),
  (select max(number) from revisions r where r.worktree_id=w.id), (select value from meta where key='refined.'||w.id),
  (select value from meta where key='dev.ledger.'||w.id||'.listed') from test_file_keys k join worktrees w on w.id=k.worktree_id group by 1"""


class Check(run.Check):
    bad = []

    def expect(self, what, right, more=''):
        print(('ok  ' if right else 'BAD ') + what, more, flush=True)
        if not right:
            self.bad.append(f'{self.label}: {what} {more}')

    def verdict(self, tree, path, want, what):
        start = now()
        text = self.p.sq(tree, 'status', '--wait', '60000', path, ok=False, wait=90)
        took = now() - start
        fails, last = 'FAIL' in text, text.strip().splitlines()[-1][:160] if text.strip() else ''
        self.expect(f'{what}: {want} {path}', fails == (want == 'FAIL') and 'imed out' not in text and took < 45, f'{took:.1f} s | {last}')
        if self.bad and self.bad[-1].startswith(f'{self.label}: {what}'):
            print(text[-1500:], flush=True)

    def states(self):
        """What the store shows for each worktree: validity, outcome, how many."""
        return sorted(self.sql('store', """select substr(w.root,-2),s.validity,s.outcome,count(*) from known_states s join worktrees w on w.id=s.worktree_id
            join checks c on c.id=s.check_id where c.kind='test' group by 1,2,3"""))

    def rows(self):
        return [(r[0][-2:], *r[1:]) for r in self.sql('store', ROWS)]

    def whole(self, broken, what):
        """Once nothing moves: no result is current that is not right. STATES is compared with the control by hand."""
        start, got, since = now(), None, now()
        while now() - start < 45 and now() - since < 6:
            new = self.states()
            if new != got:
                got, since = new, now()
            sleep(.3)
        fails = {t: sum(n for w, v, o, n in got if w == t and v == 'current' and o == 'fail') for t in ('w1', 'w2', 'w3')}
        own = self.sql('store', """select s.validity,s.outcome from known_states s join worktrees w on w.id=s.worktree_id join checks c on c.id=s.check_id
            where c.kind='test' and c.full_name like ? and w.root like '%w1'""", '%' + TITLE + '%')
        right = len(own) == 1 and (own[0][0] != 'current' or own[0][1] == ('fail' if broken else 'pass'))
        self.expect(f'{what}: no current result is wrong', right and fails['w1'] <= broken and not fails['w2'] and not fails['w3'], f'{own} {fails}')
        print('STATES', self.label, what, got, flush=True)
        print('    rows (files, revisions, lowest, highest, last, refined, listed)', self.rows(), flush=True)

    def flip(self, to):
        f = self.p.trees[0] / 'src/only.mjs'
        f.write_text(f.read_text().replace(f'only = {3 - to}', f'only = {to}'))

    def turn(self, label, package):
        self.label, self.package, self.native = label, package, (package / 'bundle.json').exists()
        self.p.squeal = [str(package / 'bin/squeal')]
        one, two, _ = self.p.trees
        print(f'\n==== {label} {self.p.sq(one, "--version", ok=False)}', flush=True)
        broken = 'only = 2' in (one / 'src/only.mjs').read_text()
        # The other version ended with all its results saved; its daemon is gone. Then somebody edits.
        said = self.p.sq(two, 'status', ok=False)
        self.expect('no daemon: status names no failure of w2', 'FAIL' not in said, said.splitlines()[0][:150] if said else '')
        self.flip(1 if broken else 2)
        broken = not broken
        for t in self.p.trees:
            self.p.sq(t, 'start')
            self.hook(t, 'SessionStart', source='startup')
        self.verdict(one, 'src/only.mjs', 'FAIL' if broken else 'PASS', 'edited while no daemon ran')
        self.verdict(two, 'test/f003.test.mjs', 'PASS', 'nothing touched it')
        self.whole(broken, 'after the start')
        # Listings that leave rows alone: a note has no reader, a module has some.
        for n in range(3):
            (one / 'src/m05.mjs').write_text(f'export const value = 5; // {label} {n}\n')
            self.verdict(one, 'src/m05.mjs', 'PASS', f'save {n}')
        self.flip(1 if broken else 2)
        broken = not broken
        self.verdict(one, 'src/only.mjs', 'FAIL' if broken else 'PASS', 'edited beside the daemon')
        extra = one / f'test/{label}.test.mjs'
        extra.write_text("import { it } from 'vitest';\nit('new', () => {});\n")
        self.verdict(one, f'test/{label}.test.mjs', 'PASS', 'a new file')
        extra.unlink()
        sleep(3)
        # The last list before the next version leaves the rows of the others alone.
        (one / 'src/m07.mjs').write_text(f'export const value = 7; // {label}\n')
        self.verdict(one, 'src/m07.mjs', 'PASS', 'the last save')
        self.whole(broken, 'at the end')
        w1 = next(r for r in self.rows() if r[0] == 'w1')
        print('LEFT', label, 'oldest row', w1[3], 'last revision', w1[5], flush=True)
        if label.startswith('new'):
            self.expect('rows of older revisions are left for the next version', w1[3] < w1[5] and str(w1[5]) == w1[7], w1)
        self.expect('hooks answered in time', not self.hooks['cut'], dict(self.hooks))
        for t in self.p.trees:
            self.p.sq(t, 'stop', ok=False)
        sleep(1)

    def main(self, turns):
        for said in self.p.make():
            print(said[:200], flush=True)
        self.state.mkdir(exist_ok=True)
        self.began = now()
        for label, package in turns:
            self.turn(label, package)
        print('\nBAD' if self.bad else '\nALL RIGHT', *self.bad, sep='\n  ')
        return 1 if self.bad else 0


class Local(project.Project):
    def make(self):
        said = super().make()
        (self.home / '.config/squeal/pools.json').unlink()      # no other machine
        for t in self.trees[1:]:
            self.git(t, 'reset', '-q', '--hard', 'main')
        return said


if __name__ == '__main__':
    run.Project = Local
    arms = [x.split('=') for x in sys.argv[2:]]
    check = Check(arms[0][0], Path(arms[0][1]).resolve(), Path(sys.argv[1]).resolve())
    try:
        rc = check.main([(a, Path(b).resolve()) for a, b in arms])
    except Exception:
        traceback.print_exc(); rc = 2
    for t in check.p.trees:
        check.p.sq(t, 'stop', ok=False)
    for log in (check.state / 'logs').glob('*'):
        if rc and log.is_file():
            print('LOG', log.name, log.read_text(errors='replace')[-2500:])
    sys.exit(rc)
