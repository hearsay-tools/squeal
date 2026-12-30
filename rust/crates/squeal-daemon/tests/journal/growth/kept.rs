//! 032-1214: a commit, a checkout or a new file withdraws the tests that read
//! what changed, and a listing writes only the rows that it changes.
use super::*;
use crate::common::git;

/// Another file comes before what the names in `dep.cjs` find now: `vx` before
/// `vx.js`, and `vy.js` before the folder `vy`.
fn repo_with_imports() -> Repo {
    let repo = repo();
    let one = "module.exports = 1;";
    for (name, text) in [
        (
            "1.test.mjs",
            "import test from 'node:test';
import sum from './dep.cjs';
test('sum', () => { if (sum !== 2) throw Error('shadowed'); });",
        ),
        (
            "dep.cjs",
            "module.exports = require('./vx') + require('./vy');",
        ),
        ("vx.js", one),
        ("vy/index.js", one),
    ] {
        let path = repo.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    repo
}

struct Work<'a> {
    own: Tree<'a>,
    starts: usize,
}

impl<'a> Work<'a> {
    fn new(repo: &'a Repo) -> Self {
        let mut own = Tree {
            repo,
            root: &repo.root,
            j: repo.start("own"),
        };
        own.current();
        Self { own, starts: 0 }
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.own.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn save(&self, message: &str) {
        git(self.own.root, &["add", "-A"]);
        git(
            self.own.root,
            &["commit", "-q", "--allow-empty", "-m", message],
        );
    }

    /// The files without a key once the pending Revision is saved.
    fn withdrawn(&mut self) -> Vec<String> {
        self.own.j.sync_shared().unwrap();
        self.own.j.engine_mut().reconcile();
        self.own.j.engine_mut().step(1, 1000).unwrap();
        assert!(matches!(
            self.own.j.engine().pending(),
            Some((_, Write::Revision(_)))
        ));
        assert!(commit(&mut self.own.j).is_empty());
        self.own.without_key()
    }

    fn keys(&self) -> BTreeMap<String, String> {
        let files = self.own.j.engine().status().files.into_iter();
        files.map(|f| (f.file.path, f.key)).collect()
    }

    /// The keys of an engine that knows nothing of the steps before.
    fn cold(mut self) -> (Self, BTreeMap<String, String>) {
        self.own.j.retire().unwrap();
        self.starts += 1;
        self.own.j = self.own.repo.start(&format!("cold{}", self.starts));
        self.own.current();
        self.own.proven();
        let keys = self.keys();
        (self, keys)
    }

    /// The projects that only the next listing confirms, while it is not there.
    fn asked(&self) -> Option<String> {
        self.own.repo.read(|tx| {
            let sql = "SELECT (SELECT value FROM meta WHERE key='dev.ledger.'||?1||'.asked')
                FROM (SELECT max(number) AS last FROM revisions WHERE worktree_id=?1)
                WHERE last>(SELECT CAST(value AS REAL) FROM meta WHERE key='refined.'||?1)";
            let mut rows = tx.prepare(sql)?;
            let mut rows = rows.query([self.own.id()])?;
            rows.next()?.map_or(Ok(None), |r| r.get(0))
        })
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_withdraws_nothing() {
    let repo = repo();
    let mut w = Work::new(&repo);
    let first = w.keys();
    w.save("empty");
    assert!(w.withdrawn().is_empty());
    w.own.current();
    // The edit is one, its commit is none.
    w.write("m0.cjs", "module.exports = 2;");
    assert_eq!(w.withdrawn(), ["x.test.mjs"]);
    w.own.current();
    let edited = w.keys();
    assert_ne!(first["x.test.mjs"], edited["x.test.mjs"]);
    w.save("edit");
    assert!(w.withdrawn().is_empty());
    w.own.proven();
    w.own.current();
    assert_eq!(w.keys(), edited);
    let (w, cold) = w.cold();
    assert_eq!(cold, edited);
    w.own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_checkout_and_a_merge_withdraw_the_readers_of_what_they_bring() {
    let repo = repo();
    let mut w = Work::new(&repo);
    git(&repo.root, &["branch", "-M", "one"]);
    git(&repo.root, &["checkout", "-qb", "two"]);
    w.write("m0.cjs", "module.exports = 2;");
    w.save("two");
    assert_eq!(w.withdrawn(), ["x.test.mjs"]);
    w.own.current();
    let two = w.keys();
    git(&repo.root, &["checkout", "-q", "one"]);
    assert_eq!(w.withdrawn(), ["x.test.mjs"]);
    w.own.current();
    w.write("1.test.mjs", &format!("{PASS}//"));
    w.save("one");
    assert_eq!(w.withdrawn(), ["1.test.mjs"]);
    w.own.current();
    git(&repo.root, &["merge", "-q", "--no-edit", "two"]);
    assert_eq!(w.withdrawn(), ["x.test.mjs"]);
    w.own.proven();
    w.own.current();
    let warm = w.keys();
    assert_eq!(warm["x.test.mjs"], two["x.test.mjs"]);
    let (w, cold) = w.cold();
    assert_eq!(cold, warm);
    w.own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_file_that_no_test_reads_withdraws_nothing() {
    let repo = repo();
    let mut w = Work::new(&repo);
    let first = w.keys();
    for name in ["unread.mjs", "deep/er/unread.mjs"] {
        w.write(name, "export default 1;");
        assert!(w.withdrawn().is_empty(), "{name}");
        // Nobody may still vouch for the rest before the listing.
        let asked = w.asked().unwrap();
        assert!(asked.contains(r#""projects":["app"]"#), "{asked}");
        w.own.proven();
        w.own.current();
        assert_eq!(w.asked(), None);
        assert_eq!(w.keys(), first, "{name}");
    }
    let (w, cold) = w.cold();
    assert_eq!(cold, first);
    w.own.j.retire().unwrap();
}

/// Only a listing resolves the import again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_file_that_shadows_an_import_has_its_reader_run_again() {
    let repo = repo_with_imports();
    let mut w = Work::new(&repo);
    let before = w.keys();
    w.write("vx", "module.exports = 2;");
    let withdrawn = w.withdrawn();
    // Also a listing for all would do, but nobody may vouch for the old pass.
    let reader = withdrawn.iter().any(|f| f == "1.test.mjs");
    assert!(reader || w.asked().is_some(), "{withdrawn:?}");
    w.own.current();
    let warm = w.keys();
    assert_ne!(before["1.test.mjs"], warm["1.test.mjs"]);
    let failed: i64 = repo.read(|tx| {
        let sql = "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE c.test_path='1.test.mjs' AND s.outcome='fail'";
        tx.query_row(sql, [], |r| r.get(0))
    });
    assert_eq!(failed, 1);
    w.own.j.retire().unwrap();
}

/// A name that decides what a file means, or a file that is gone.
#[test]
#[ignore = "requires paired Node executables"]
fn a_name_that_every_test_can_depend_on_still_withdraws_all() {
    let repo = repo();
    let mut w = Work::new(&repo);
    for name in ["package.json", "deep/package.json", ".env", "tsconfig.json"] {
        w.write(name, "{}");
        assert_eq!(w.withdrawn().len(), FILES, "{name}");
        w.own.current();
    }
    fs::remove_file(repo.root.join("m8.cjs")).unwrap();
    assert_eq!(w.withdrawn().len(), FILES);
    w.own.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_listing_writes_no_row_that_it_does_not_change() {
    let repo = repo();
    let mut w = Work::new(&repo);
    // A written row says the revision of its listing.
    let rows = |last: i64| -> Vec<String> {
        let sql = "SELECT path FROM test_file_keys WHERE revision=? ORDER BY path";
        repo.read(|tx| {
            let mut rows = tx.prepare(sql)?;
            rows.query_map([last], |r| r.get(0))?.collect()
        })
    };
    w.write("unread.mjs", "export default 1;");
    w.withdrawn();
    w.own.current();
    assert_eq!(rows(w.own.j.engine().status().revision), [""; 0]);
    w.write("m0.cjs", "module.exports = 2;");
    w.withdrawn();
    w.own.current();
    let last = w.own.j.engine().status().revision;
    assert_eq!(rows(last), ["x.test.mjs"]);
    // What a daemon before left to do waits in its row, and is settled at the
    // revision of that row. So a listing writes it again.
    let queued = || -> i64 {
        let sql = "SELECT count(*) FROM test_file_keys WHERE pending='queued'";
        repo.read(|tx| tx.query_row(sql, [], |r| r.get(0)))
    };
    let owed = squeal_store::repos::TestFileRef::new("app", "x.test.mjs");
    w.own.j.engine_mut().hold_until(Some(u64::MAX));
    w.own.j.engine_mut().owe([owed]);
    for (name, text) in [("m0.cjs", "module.exports = 3;"), ("other.mjs", "1;")] {
        w.write(name, text);
        w.withdrawn();
        drive(&mut w.own.j, |j| j.engine().control().ready);
        assert_eq!(
            rows(w.own.j.engine().status().revision),
            ["x.test.mjs"],
            "{name}"
        );
        assert_eq!(queued(), 1, "{name}");
    }
    w.own.j.engine_mut().hold_until(None);
    w.own.current();
    assert_eq!(queued(), 0);
    let last = w.own.j.engine().status().revision;
    // Each file still stands for the last revision.
    let id = w.own.id();
    let stand: Vec<i64> = repo.read(|tx| {
        let sql = format!(
            "SELECT {} FROM test_file_keys k WHERE worktree_id=?1",
            squeal_store::repos::KEY_REVISION
        );
        let mut rows = tx.prepare(&sql)?;
        rows.query_map([&id], |r| r.get(0))?.collect()
    });
    assert_eq!(stand, [last; FILES]);
    w.own.j.retire().unwrap();
}

/// Any order of edits, new files, commits, checkouts and merges. What a step
/// leaves has the key that an engine without a past gives it.
#[test]
#[ignore = "requires paired Node executables"]
fn no_order_of_steps_keeps_a_key_that_a_new_engine_does_not_confirm() {
    let repo = repo_with_imports();
    let mut w = Work::new(&repo);
    git(&repo.root, &["branch", "-M", "one"]);
    w.save("start");
    git(&repo.root, &["branch", "two"]);
    let mut r = Random::seeded(1214);
    let (mut kept, mut broad, mut on) = (0, 0, "one");
    for i in 0..24 {
        // Several of them can meet in one pass.
        for _ in 0..=r.below(2) {
            match r.below(7) {
                0 => w.write(&format!("m{}.cjs", r.below(4)), &format!("{i};")),
                1 => w.write("2.test.mjs", &format!("{PASS}//{i}")),
                2 => w.write(&format!("new/{i}.mjs"), "1;"),
                3 => {
                    let name = r.of(&["vx", "vy.js", "vx.cjs", "vy/other.js"]);
                    w.write(name, "module.exports = 1;");
                }
                4 => w.save("step"),
                _ => {
                    w.save("before");
                    let other = if on == "one" { "two" } else { "one" };
                    if r.below(2) == 0 {
                        git(&repo.root, &["checkout", "-q", other]);
                        on = other;
                    } else {
                        let ours = ["merge", "-q", "--no-edit", "-X", "ours", other];
                        git(&repo.root, &ours);
                    }
                }
            }
        }
        let before = w.keys();
        w.own.j.sync_shared().unwrap();
        w.own.j.engine_mut().reconcile();
        w.own.j.engine_mut().step(1, 1000).unwrap();
        if matches!(w.own.j.engine().pending(), Some((_, Write::Revision(_)))) {
            commit(&mut w.own.j);
        }
        let gone = w.own.without_key();
        let asked = w.asked().is_some();
        w.own.proven();
        w.own.rested();
        w.own.proven();
        let warm = w.keys();
        let cold;
        (w, cold) = w.cold();
        assert_eq!(warm, cold, "step {i}");
        broad += usize::from(gone.len() == before.len());
        for (file, key) in before {
            // Only a file that the marker names may still get another key.
            if !gone.contains(&file) && !asked {
                assert_eq!(warm.get(&file), Some(&key), "step {i}: {file}");
                kept += 1;
            }
        }
    }
    eprintln!("{kept} keys kept, {broad} broad steps");
    assert!(broad < 24);
    w.own.j.retire().unwrap();
}
