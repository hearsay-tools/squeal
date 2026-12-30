"""python3 -B bench/beta-check/load/test_load.py: the counting and the verdict, without Squeal."""
import copy, json, sqlite3, tempfile, unittest
from pathlib import Path
import judge, processes, recorder, rows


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
                skip = to.tell()
                for sql in ("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000) INSERT INTO a SELECT i,'x'||i FROM n",
                            "INSERT INTO b SELECT x, id FROM a", "UPDATE b SET v=NULL WHERE k<'x2'", "UPDATE a SET x='y'||id WHERE id%7=0",
                            "DELETE FROM a WHERE id%50=0", "UPDATE b SET v='same'", "UPDATE b SET v='same'", "INSERT INTO b VALUES('long', hex(zeroblob(9000)))"):
                    before = db.total_changes
                    db.execute(sql)
                    want.append(db.total_changes - before)
                    log.follow(to)
            db.close()
            got = [x for x in rows.changes(Path(tmp), folder)]
            if skip:
                got = got[1:]
            want[6] = 0                         # the same bytes again are no change
            self.assertEqual([x[2].total() for x in got][-len(want):], want)
            self.assertEqual(sum(x[4] for x in got), 0)


class Processes(unittest.TestCase):
    def test_daemon_child_and_other_machine_apart(self):
        text = '\n'.join(['X 1 10 /p/bin/squeal start', 'E 1 10', 'F 2 10 20', 'X 3 20 /p/bin/squeal daemon /p/w1', 'E 3 20',
                          'F 4 20 21', 'X 5 21 /nowhere/git -c a=b status', 'X 5 21 git -c a=b status -z', 'E 5 21', 'Q 6 21 2000000000',
                          'F 6 20 22', 'X 7 22 ssh host node x', 'E 7 22', 'X 8 22 sh -c node x', 'E 8 22', 'F 9 22 23', 'X 9 23 node x.mjs', 'E 9 23',
                          'Q 10 23 5000000000', ''])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'p'
            path.write_text(text)
            cpu, starts = processes.between(*processes.read(path, '/p/'), (0, {}), (11, {20: 10 ** 9}))
        self.assertEqual(cpu, {'child': 2.0, 'remote': 5.0, 'daemon': 1.0})
        self.assertEqual(starts['child'], {'git status': 1, 'ssh': 1})


class Verdict(unittest.TestCase):
    """The recorded runs of beta.256 and stable 0.1.812 (recorded/). The check was made for these two faults."""
    def setUp(self):
        self.results = judge.load(Path(__file__).with_name('recorded'))

    def test_beta_256_is_red_for_the_edit_and_the_linter(self):
        word, why, red = judge.verdict(self.results)
        self.assertEqual(word, 'RED')
        self.assertTrue(any('rows' in x for x in red['edit']), why)
        self.assertTrue(any('oxlint' in x for x in red['lint']), why)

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

    def test_processor_time_needs_three_runs_that_agree(self):
        slow = copy.deepcopy(self.results['stable'][0])
        for s in slow['steps']:
            s['cpu']['daemon'] = 1000
        one = dict(self.results, candidate=[slow])
        three = dict(stable=self.results['stable'][:1] * 3, previous=[], candidate=[slow] * 3)
        self.assertEqual(judge.verdict(one)[0], 'GREEN')
        self.assertEqual(judge.verdict(three)[0], 'RED')


if __name__ == '__main__':
    unittest.main()
