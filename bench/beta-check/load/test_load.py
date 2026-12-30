"""python3 -B bench/beta-check/load/test_load.py: the counting and the verdict, without Squeal."""
import contextlib, copy, io, json, sqlite3, tempfile, unittest
from pathlib import Path
from unittest import mock
import dispatch, judge, processes, recorder, rows


class Rows(unittest.TestCase):
    def test_counts_what_sqlite_counts(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / 'state'
            folder.mkdir()
            db = sqlite3.connect(folder / 'store.sqlite', isolation_level=None)
            db.executescript('PRAGMA auto_vacuum=2; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=50;'
                             'CREATE TABLE a(id INTEGER PRIMARY KEY, x TEXT); CREATE INDEX ax ON a(x);'
                             'CREATE TABLE b(k TEXT PRIMARY KEY, v TEXT) WITHOUT ROWID')
            log = recorder.Log(folder, Path(tmp), 0, 'store')
            want = []
            with open(Path(tmp) / 'frames.bin', 'wb') as to:
                log.follow(to)
                for sql in ("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000) INSERT INTO a SELECT i,'x'||i FROM n",
                            "INSERT INTO b SELECT x, id FROM a", "UPDATE b SET v=NULL WHERE k<'x2'", "UPDATE a SET x='y'||id WHERE id%7=0",
                            "DELETE FROM a WHERE id%50=0", "UPDATE b SET v='same'", "UPDATE b SET v='same'", "INSERT INTO b VALUES('long', hex(zeroblob(9000)))"):
                    before = db.total_changes
                    db.execute(sql)
                    want.append(db.total_changes - before)
                    log.follow(to)
            db.close()
            got = [x for x in rows.changes(Path(tmp), folder)]
            del want[6]                         # SQLite commits nothing when it writes the same bytes again
            self.assertEqual([x[2].total() for x in got][-len(want):], want)
            self.assertEqual(sum(x[4] for x in got), 0)


class Processes(unittest.TestCase):
    def test_daemon_child_and_other_machine_apart(self):
        start = lambda at, pid, *words: f'E {at} {pid} 0 {len(chr(0).join(words)) + 1} ' + '\\x00'.join(words) + '\\x00PATH=/x'
        lines = [start(1, 10, '/p/bin/squeal', 'start'), 'F 2 10 20', start(3, 20, '/p/bin/squeal', 'daemon', '/p/w1'),
                 'F 4 20 21', start(5, 21, '/usr/bin/env', 'node', 'oxlint'), start(6, 21, 'node', '/p/oxlint', '-c'), 'Q 7 21 2000000000',
                 'F 6 20 22', start(7, 22, '/bin/sh', '/p/home/ssh', 'host', 'node x'), start(8, 22, 'sh', '-c', 'node x'), 'F 9 22 23',
                 start(9, 23, 'node', 'x.mjs'), 'Q 10 23 5000000000']
        text = '\n'.join(reversed(lines[:4])) + '\n' + '\n'.join(lines[4:])   # the processors report in any order
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'p'
            path.write_text(text)
            cpu, starts = processes.between(*processes.read(path, '/p/'), (0, {}), (11, {20: 10 ** 9}))
        self.assertEqual(cpu, {'child': 2.0, 'remote': 5.0, 'daemon': 1.0})
        self.assertEqual(starts['child'], {'node oxlint': 1, 'ssh': 1})


class Verdict(unittest.TestCase):
    """The recorded runs of beta.256 and stable 0.1.812 (recorded/). The check was made for these two faults."""
    def setUp(self):
        self.results = judge.load(Path(__file__).with_name('recorded'))
        self.results['previous'] = copy.deepcopy(self.results['candidate'])

    def test_beta_256_is_red_for_the_edit_and_the_linter(self):
        word, why, red = judge.verdict(self.results)
        self.assertEqual(word, 'RED')
        self.assertTrue(any('rows' in x for x in red['edit']), why)
        for sign in ('node oxlint', 'not done'):      # the backlog starts again at each save, and never ends
            self.assertTrue(any(sign in x for x in red['lint']), why)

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
        judged = lambda run: judge.verdict(dict(self.results, stable=[git(60, 61)], candidate=[run]))[2]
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
        green = {x: copy.deepcopy(self.results['stable']) * 3 for x in judge.LABELS}
        self.assertEqual(judge.verdict(green, 3)[0], 'GREEN')
        for label in judge.LABELS:
            self.assertEqual(judge.verdict(dict(green, **{label: green[label][:2]}), 3)[0], 'NO VERDICT')
        red = dict(green, candidate=self.results['candidate'] * 2, previous=[])
        word, why, _ = judge.verdict(red, 3)
        self.assertEqual(word, 'RED')
        self.assertIn('INCOMPLETE previous: 0 results, not 3', why)

    def test_the_exit_codes(self):
        def code(results, *more):
            with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
                for label, runs in results.items():
                    for i, r in enumerate(runs):
                        (Path(tmp) / f'{label}-{i}.json').write_text(r if isinstance(r, str) else json.dumps(dict(r, label=label)))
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
        three = dict(stable=self.results['stable'] * 3, previous=self.results['previous'] * 3, candidate=[slow] * 3)
        self.assertEqual(judge.verdict(one)[0], 'GREEN')
        self.assertEqual(judge.verdict(three, 3)[0], 'RED')


if __name__ == '__main__':
    unittest.main()
