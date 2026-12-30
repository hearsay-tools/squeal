"""python3 -B bench/beta-check/load/test_load.py: the counting and the verdict, without Squeal."""
import contextlib, copy, io, json, sqlite3, tempfile, unittest
from pathlib import Path
from unittest import mock
import dispatch, judge, processes, recorder, rows


FILL = ("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000) INSERT INTO a SELECT i,'x'||i FROM n",
        'INSERT INTO b SELECT x, id FROM a')


class Rows(unittest.TestCase):
    def counted(self, statements):
        """(what SQLite says each statement changed, the counters of the last transactions)"""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'state'
            folder.mkdir()
            db = sqlite3.connect(folder / 'store.sqlite', isolation_level=None)
            db.executescript('PRAGMA auto_vacuum=2; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=50;'
                             'CREATE TABLE a(id INTEGER PRIMARY KEY, x TEXT); CREATE INDEX ax ON a(x);'
                             'CREATE TABLE b(k TEXT PRIMARY KEY, v TEXT) WITHOUT ROWID')
            log = recorder.Log(folder, Path(tmp), 0, 'store')
            said = []
            with open(Path(tmp) / 'frames.bin', 'wb') as to:
                log.follow(to)
                for sql in statements:
                    before = db.total_changes
                    db.executescript(sql)
                    said.append(db.total_changes - before)
                    log.follow(to)
            db.close()
            got = list(rows.changes(Path(tmp), folder))
        self.assertEqual(sum(x[4] for x in got), 0)
        return said, [x[2] for x in got]

    def test_counts_what_sqlite_counts(self):
        said, got = self.counted([
            *FILL, "UPDATE b SET v=NULL WHERE k<'x2'", "UPDATE a SET x='y'||id WHERE id%7=0", 'DELETE FROM a WHERE id%50=0',
            "UPDATE b SET v='same'", "UPDATE b SET v='same'", "INSERT INTO b VALUES('long', hex(zeroblob(9000)))"])
        del said[6]                             # SQLite commits nothing when it writes the same bytes again
        self.assertEqual([x.total() for x in got][-len(said):], said)

    def test_other_rows_in_one_transaction_are_not_the_same_rows(self):
        def both(*statements):
            return 'BEGIN;' + ';'.join(statements) + ';COMMIT'
        said, got = self.counted([
            *FILL, both('DELETE FROM a WHERE id>500', 'INSERT INTO a SELECT CAST(v AS INT)+5000,k FROM b WHERE CAST(v AS INT)>500'),
            both("DELETE FROM b WHERE k LIKE 'x1%'", "INSERT INTO b SELECT 'z'||id, id FROM a WHERE id<=500", "UPDATE b SET v='n' WHERE k LIKE 'x2%'")])
        self.assertEqual(said[2], 5000)         # 2,500 go and 2,500 others come
        self.assertEqual([got[-2]['a'], got[-1]['b']], said[2:])


class Processes(unittest.TestCase):
    def test_daemon_child_and_other_machine_apart(self):
        start = lambda at, pid, *words: f'E {at} {pid} 0 {len(chr(0).join(words)) + 1} ' + '\\x00'.join(words) + '\\x00PATH=/x'
        lines = [start(1, 10, '/p/bin/squeal', 'start'), 'F 2 10 20', start(3, 20, '/p/bin/squeal', 'daemon', '/p/w1'),
                 'F 4 20 21', start(5, 21, '/usr/bin/env', 'node', 'oxlint'), start(6, 21, 'node', '/p/oxlint', '-c'), 'Q 7 21 2000000000',
                 'F 6 20 22', start(7, 22, '/bin/sh', '/p/home/ssh', 'host', 'node x'), start(8, 22, 'sh', '-c', 'node x'), 'F 9 22 23',
                 start(9, 23, 'node', 'x.mjs'), 'Q 10 23 5000000000',
                 'F 10 20 24', start(10, 24, '/bin/sh', '-c', 'umask 077; exec "$@"', 'stop-git', 'git', 'status'), start(11, 24, 'git', 'status')]
        text = '\n'.join(reversed(lines[:4])) + '\n' + '\n'.join(lines[4:])   # the processors report in any order
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'p'
            path.write_text(text)
            cpu, starts = processes.between(*processes.read(path, '/p/'), (0, {}), (11, {20: 10 ** 9}))
        self.assertEqual(cpu, {'child': 2.0, 'remote': 5.0, 'daemon': 1.0})
        self.assertEqual(starts['child'], {'node oxlint': 1, 'ssh': 1, 'git status': 1})


def thrice(run):
    return [dict(copy.deepcopy(run), run=i) for i in (1, 2, 3)]


class Verdict(unittest.TestCase):
    """The recorded runs of beta.256 and stable 0.1.812 (recorded/). The check was made for these two faults."""
    def setUp(self):
        self.results = judge.load(Path(__file__).with_name('recorded'))
        self.results['previous'] = copy.deepcopy(self.results['candidate'])

    def test_beta_256_is_red_for_the_edit_and_the_linter(self):
        word, why, red = judge.verdict(self.results)
        self.assertEqual(word, 'RED')
        self.assertTrue(any('rows' in x for x in red['edit']), why)
        # The backlog starts again at each save and never ends. How many linters that starts depends on the machine: 67 to 130.
        self.assertTrue(any('not done' in x for x in red['lint']), why)

    def test_stable_against_itself_is_green(self):
        same = copy.deepcopy(self.results['stable'])
        self.assertEqual(judge.verdict(dict(self.results, candidate=same))[0], 'GREEN')

    def test_a_message_that_never_came_or_a_wrong_one_is_red(self):
        for key in ('missing', 'wrong'):
            bad = copy.deepcopy(self.results['stable'])
            next(s for s in bad[0]['steps'] if s['name'] == 'break')[key] = ['f255 reads only']
            self.assertEqual(list(judge.verdict(dict(self.results, candidate=bad))[2]), ['break'])

    def test_a_run_that_ended_early_gives_no_verdict(self):
        bad = copy.deepcopy(self.results['stable'])
        bad[0]['error'] = 'x'
        self.assertEqual(judge.verdict(dict(self.results, candidate=bad))[0], 'NO VERDICT')

    def lint(self, **changes):
        run = copy.deepcopy(self.results['stable'][0])
        next(s for s in run['steps'] if s['name'] == 'lint').update(changes)
        return run

    def test_more_saved_files_on_a_slow_machine_are_not_a_fault(self):
        git = lambda saves, n, linter=24: self.lint(saves=saves, rows=1600, children=n + linter, starts=dict(child={'git status': n, 'node oxlint': linter}))
        judged = lambda run: judge.verdict(dict(stable=thrice(git(60, 61)), previous=thrice(git(60, 61)), candidate=thrice(run)), 3)[2]
        self.assertEqual(judged(git(104, 215)), {})
        self.assertEqual(list(judged(git(60, 215))), ['lint'])
        self.assertEqual(list(judged(git(300, 305, linter=83))), ['lint'])          # the backlog starts again at each save

    def damaged(self, change):
        """The verdict on a green candidate after `change`."""
        run = copy.deepcopy(self.results['stable'][0])
        change(run)
        return judge.verdict(dict(self.results, candidate=[run]))[0]

    def test_a_candidate_that_measured_nothing_has_no_verdict(self):
        step = lambda run, name: next(s for s in run['steps'] if s['name'] == name)
        def zero(run):
            for s in run['steps']:
                s['rows'] = 0
        damages = dict(
            nothing=lambda run: None,
            dropped=lambda run: run['steps'].remove(step(run, 'break')),
            twice=lambda run: run['steps'].append(copy.deepcopy(step(run, 'break'))),
            empty=lambda run: run['steps'].clear(),
            no_rows=zero,
            no_daemon=lambda run: step(run, 'start')['cpu'].pop('daemon'),
            no_linter=lambda run: step(run, 'lint')['starts'].clear(),
            no_tests=lambda run: step(run, 'edit')['cpu'].pop('remote'),
            no_ear=lambda run: step(run, 'break').update(told={}),
            no_count=lambda run: step(run, 'commit').pop('rows'),
            skipped=lambda run: step(run, 'import').update(skipped=True))
        self.assertEqual({k: self.damaged(v) for k, v in damages.items()}, {k: 'GREEN' if k == 'nothing' else 'NO VERDICT' for k in damages})
        both = [dict(self.results['stable'][0], steps=[])]
        self.assertEqual(judge.verdict(dict(stable=both, previous=both, candidate=both))[0], 'NO VERDICT')

    def test_green_needs_every_run_and_red_stays_red(self):
        green = {x: thrice(self.results['stable'][0]) for x in judge.LABELS}
        self.assertEqual(judge.verdict(green, 3)[0], 'GREEN')
        for label in judge.LABELS:
            for lost in (green[label][:2], green[label][1:], green[label][:2] + green[label][:1]):
                self.assertEqual(judge.verdict(dict(green, **{label: lost}), 3)[0], 'NO VERDICT')
        red = dict(green, candidate=thrice(self.results['candidate'][0])[:2], previous=[])
        word, why, _ = judge.verdict(red, 3)
        self.assertEqual(word, 'RED')
        self.assertIn('INCOMPLETE previous: results of the runs [], not of 1 to 3', why)
        crashed = dict(green, previous=[dict(r, error='x') for r in green['previous']])
        self.assertEqual(judge.verdict(crashed, 3)[0], 'NO VERDICT')

    def three(self, name, field, stable, candidate):
        """The verdict on three pairs that differ only in one count of one step."""
        arms = dict(stable=thrice(self.results['stable'][0]), previous=thrice(self.results['stable'][0]), candidate=thrice(self.results['stable'][0]))
        for label, values in (('stable', stable), ('candidate', candidate)):
            for r, v in zip(arms[label], values):
                next(s for s in r['steps'] if s['name'] == name)[field] = v
        word, why, red = judge.verdict(arms, 3)
        return word, list(red)

    def test_each_run_is_judged_against_the_one_of_its_number(self):
        self.assertEqual(self.three('edit', 'rows', [858, 2000, 2100], [4000] * 3), ('RED', ['edit']))
        self.assertEqual(self.three('repair', 'rows', [119] * 3, [357] * 3), ('GREEN', []))
        self.assertEqual(self.three('repair', 'rows', [119] * 3, [358] * 3), ('RED', ['repair']))
        self.assertEqual(self.three('repair', 'rows', [119] * 3, [119, 600, 119]), ('RED', ['repair']))

    def test_child_processes_are_red_in_three_pairs_and_uneven_in_fewer(self):
        six = ('git check-ignore', 'git ls-files', 'git merge-base', 'git remote', 'git rev-parse', 'git status')
        def judged(name, counts, runs=3):
            stable = [thrice(self.results['stable'][0]) for _ in range(3)]
            for r, n in zip(stable[2], counts):
                next(s for s in r['steps'] if s['name'] == name).update(children=n, starts=dict(child={c: n // 6 for c in six}))
            arms = {k: v[:runs] for k, v in zip(judge.LABELS, stable)}
            for k in ('stable', 'previous'):
                for r in arms[k]:
                    s = next(s for s in r['steps'] if s['name'] == name)
                    s['starts'] = dict(child={c: 1 for c in six})
            word, why, red = judge.verdict(arms, runs)
            return word, list(red), sum('uneven, look: ' + name in x and 'child processes' in x for x in why)
        self.assertEqual(judged('repair', [60] * 3), ('RED', ['repair'], 0))           # each of six commands 10 times instead of once
        self.assertEqual(judged('repair', [24] * 3), ('RED', ['repair'], 0))
        self.assertEqual(judged('edit', [50] * 3), ('RED', ['edit'], 0))
        self.assertEqual(judged('repair', [60, 60, 6]), ('NO VERDICT', [], 2))
        self.assertEqual(judged('repair', [6, 60, 6]), ('NO VERDICT', [], 1))
        self.assertEqual(judged('repair', [60], runs=1), ('NO VERDICT', [], 1))
        self.assertEqual(judged('repair', [18] * 3), ('GREEN', [], 0))

    def test_a_version_that_does_not_come_to_rest(self):
        self.assertEqual(self.three('commit', 'settled', [True] * 3, [True, False, True]), ('RED', ['commit']))
        self.assertEqual(self.three('commit', 'settled', [False] * 3, [False] * 3), ('NO VERDICT', []))

    def test_the_exit_codes(self):
        def code(results, *more):
            with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
                for label, runs in results.items():
                    for i, r in enumerate(runs):
                        Path(tmp, f'result-{label}-{i + 1}').mkdir()
                        Path(tmp, f'result-{label}-{i + 1}', 'r.json').write_text(r if isinstance(r, str) else json.dumps(dict(r, label=label)))
                return judge.main([tmp, *more])
        same = dict(self.results, candidate=self.results['stable'])
        self.assertEqual(code(same), 0)
        self.assertEqual(code(self.results), 1)
        self.assertEqual(code(self.results, '--expect', 'edit,break,repair,lint,commit,import'), 0)
        self.assertEqual(code(self.results, '--expect', 'edit'), 1)
        self.assertEqual(code(dict(self.results, previous=[]), '--expect', 'edit,break,repair,lint,commit,import'), 2)
        self.assertEqual([code(x) for x in (dict(same, previous=[]), dict(same, candidate=['{']), dict(same, candidate=['[]']), {})], [2] * 4)

    def test_a_failed_workflow_gives_no_green(self):
        def finish(word, conclusion):
            def gh(*args):
                if args[1] == 'download':
                    Path(args[-1], 'verdict.md').write_text(word and f'## Load check: {word}\n')
                return json.dumps(dict(status='completed', conclusion=conclusion))
            with tempfile.TemporaryDirectory() as tmp, mock.patch.object(dispatch, 'gh', gh):
                return dispatch.finish(1, tmp)[0]
        self.assertEqual(finish('GREEN', 'success'), 0)
        self.assertEqual([finish('GREEN', x) for x in ('failure', 'cancelled', 'timed_out')], [2] * 3)
        self.assertEqual(finish('RED', 'failure'), 1)
        self.assertEqual([finish('NO VERDICT', 'failure'), finish('', 'failure')], [2, 2])

    def test_a_step_that_never_comes_to_rest_is_red(self):
        self.assertIn('not done', str(judge.verdict(dict(self.results, candidate=[self.lint(settled=False)]))[2]['lint']))

    def test_processor_time_needs_three_runs_that_agree(self):
        slow = copy.deepcopy(self.results['stable'][0])
        for s in slow['steps']:
            s['cpu']['daemon'] = 1000
        one = dict(self.results, candidate=[slow])
        three = {k: thrice(v) for k, v in dict(stable=self.results['stable'][0], previous=self.results['previous'][0], candidate=slow).items()}
        self.assertEqual(judge.verdict(one)[0], 'GREEN')
        self.assertEqual(judge.verdict(three, 3)[0], 'RED')


if __name__ == '__main__':
    unittest.main()
