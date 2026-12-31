//! 032-1256: between a new file and the listing after it, nothing of the worktree
//! is proven. One row says so, and no other row moves. The steps are held here: the
//! listing is saved only when a test says so.
use super::kept::{Work, repo_with_imports};
use super::*;
use rusqlite::types::Value;
use squeal_daemon::journal::Progress;

/// The two tables as they are, not as a reader sees them.
fn rows(repo: &Repo) -> Vec<Vec<Value>> {
    let db = repo.fault_db();
    let mut all = vec![];
    for sql in [
        "SELECT * FROM test_file_keys ORDER BY 1,2,3",
        "SELECT * FROM known_states ORDER BY 1,2",
    ] {
        let mut query = db.prepare(sql).unwrap();
        let width = query.column_count();
        let row = |r: &rusqlite::Row<'_>| (0..width).map(|i| r.get(i)).collect();
        let found = query.query_map([], row).unwrap();
        all.extend(found.map(Result::unwrap));
    }
    all
}

fn marked(repo: &Repo) -> bool {
    let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key GLOB 'dev.withdrawn.*')";
    let db = repo.fault_db();
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// What a reader finds for the test of `file`: its outcome, if that is proven.
fn told(tree: &Tree<'_>, file: &str) -> Option<String> {
    let found: Vec<(String, String, bool)> = tree.repo.read(|tx| {
        let sql = "SELECT s.outcome,s.validity,k.key IS NOT NULL
            FROM known_states s JOIN checks c ON c.id=s.check_id
            JOIN test_file_keys k ON k.worktree_id=s.worktree_id
                AND k.project=c.project AND k.path=c.test_path
            WHERE s.worktree_id=? AND c.test_path=? AND c.kind='test'";
        let mut query = tx.prepare(sql)?;
        query
            .query_map([tree.id(), file.into()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect()
    });
    let [(outcome, validity, keyed)] = &found[..] else {
        panic!("{found:?}")
    };
    assert!(*keyed || validity != "current", "{found:?}");
    (validity == "current").then(|| outcome.clone())
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_file_that_no_test_reads_writes_no_row_of_a_test() {
    let repo = repo();
    let mut w = Work::new(&repo);
    let keys = w.own.keys();
    let before = rows(&repo);
    let written = repo.writer.stats().committed_changes;
    for (name, step) in [
        ("new", (|w| w.write("unread.mjs", "1;")) as fn(&Work<'_>)),
        ("gone", |w| {
            fs::remove_file(w.own.root.join("unread.mjs")).unwrap()
        }),
        ("in a new folder", |w| w.write("deep/unread.mjs", "1;")),
    ] {
        step(&w);
        assert_eq!(w.withdrawn().len(), FILES, "{name}");
        assert!(marked(&repo));
        assert_eq!(told(&w.own, "1.test.mjs"), None, "{name}");
        w.own.proven();
        assert_eq!(rows(&repo), before, "{name}");
        w.own.current();
        assert!(!marked(&repo));
        assert_eq!(told(&w.own, "1.test.mjs").as_deref(), Some("pass"));
        w.own.proven();
        assert_eq!(rows(&repo), before, "{name}");
    }
    let written = repo.writer.stats().committed_changes - written;
    assert!(written < 100, "{written} rows for three steps");
    let (w, cold) = w.cold();
    assert_eq!(cold, keys);
    w.own.j.retire().unwrap();
}

/// `vx` comes before `vx.js`, so the pass of 1.test.mjs is an old one. Whatever
/// write is the last before the kill, no reader finds that pass as proven.
#[test]
#[ignore = "requires paired Node executables"]
fn a_kill_at_each_write_proves_no_old_pass() {
    let repo = repo_with_imports();
    let mut w = Work::new(&repo);
    for (i, last) in ["none", "revision", "listing asked", "listing saved"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(told(&w.own, "1.test.mjs").as_deref(), Some("pass"));
        w.write("vx", "module.exports = 5;");
        if last == "none" {
            w.own.j.sync_shared().unwrap();
            w.own.j.engine_mut().reconcile();
            w.own.j.engine_mut().step(1, 1000).unwrap();
            assert!(!marked(&repo));
        } else {
            assert_eq!(w.withdrawn().len(), FILES);
            assert!(marked(&repo));
        }
        if last.starts_with("listing") {
            drive(&mut w.own.j, |j| {
                matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
            });
        }
        if last == "listing saved" {
            commit(&mut w.own.j);
            assert!(!marked(&repo));
        }
        let id = w.own.id();
        drop(w.own.j);
        squeal_daemon::journal::fence(&repo.writer, &id).unwrap();
        w.own.j = repo.start(&format!("after{i}"));
        let old = |tree: &Tree<'_>| told(tree, "1.test.mjs").as_deref() == Some("pass");
        if last != "none" {
            assert!(!old(&w.own), "{last}");
        }
        let start = Instant::now();
        let mut listed = false;
        while !listed || !w.own.j.engine().status().files.iter().all(|f| f.current) {
            assert!(start.elapsed() < Duration::from_secs(12), "{last}");
            if w.own.j.engine().pending().is_none() {
                w.own.j.sync_shared().unwrap();
            }
            w.own.j.engine_mut().step(1, 1000).unwrap();
            w.own.j.poll(1000).unwrap();
            let control = w.own.j.engine().control();
            listed = control.ready && !w.own.j.engine().status().files.is_empty();
            if last != "none" {
                assert!(!old(&w.own), "{last}");
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert!(!marked(&repo), "{last}");
        assert_eq!(told(&w.own, "1.test.mjs").as_deref(), Some("fail"));
        w.own.proven();
        fs::remove_file(repo.root.join("vx")).unwrap();
        assert_eq!(w.withdrawn().len(), FILES);
        w.own.current();
    }
    w.own.j.retire().unwrap();
}

/// An older daemon and stable know only the rows. So a stop leaves them as they
/// would have written them.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_before_the_listing_puts_the_withdrawal_into_the_rows() {
    let repo = repo();
    let mut w = Work::new(&repo);
    let keys = w.own.keys();
    w.write("unread.mjs", "1;");
    assert_eq!(w.withdrawn().len(), FILES);
    let seen = |repo: &Repo, main: &str| -> Vec<(Option<String>, Option<String>, String)> {
        repo.read(|tx| {
            let sql = format!(
                "SELECT k.key,k.pending,s.validity FROM {main}test_file_keys k
                 JOIN checks c ON c.project=k.project AND c.test_path=k.path
                 JOIN {main}known_states s ON s.worktree_id=k.worktree_id AND s.check_id=c.id
                 ORDER BY c.id"
            );
            let mut query = tx.prepare(&sql)?;
            query
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect()
        })
    };
    assert_ne!(seen(&repo, ""), seen(&repo, "main."));
    w.own.j.retire().unwrap();
    assert!(!marked(&repo));
    let raw = seen(&repo, "main.");
    assert_eq!(seen(&repo, ""), raw);
    assert!(!raw.is_empty());
    assert!(
        raw.iter()
            .all(|(key, _, v)| key.is_none() && v != "current")
    );
    w.own.j = repo.start("again");
    w.own.current();
    w.own.proven();
    assert_eq!(w.own.keys(), keys);
    w.own.j.retire().unwrap();
}

/// The other worktree has the same tests at the same keys. A new file here takes
/// nothing from it, neither its results nor the lists that this one wrote.
#[test]
#[ignore = "requires paired Node executables"]
fn another_worktree_keeps_its_results_and_lists_meanwhile() {
    let repo = repo_with_imports();
    let peer = repo.linked();
    // Not in the first commit.
    for name in ["1.test.mjs", "dep.cjs", "vx.js"] {
        fs::copy(repo.root.join(name), peer.join(name)).unwrap();
    }
    fs::create_dir_all(peer.join("vy")).unwrap();
    fs::copy(repo.root.join("vy/index.js"), peer.join("vy/index.js")).unwrap();
    let mut w = Work::new(&repo);
    let mut other = Tree {
        repo: &repo,
        root: &peer,
        j: repo.at(&peer, "other"),
    };
    other.current();
    let (keys, lists) = (other.keys(), other.lists());
    assert_eq!((&keys, lists.len()), (&w.own.keys(), FILES));
    let check = |other: &Tree<'_>, when: &str| {
        assert!(other.without_key().is_empty(), "{when}");
        assert_eq!(other.lists(), lists, "{when}");
        assert_eq!(told(other, "1.test.mjs").as_deref(), Some("pass"), "{when}");
        other.proven();
    };
    // The first one moves no key here, the second one that of 1.test.mjs.
    for name in ["unread.mjs", "vx"] {
        w.write(name, "module.exports = 5;");
        assert_eq!(w.withdrawn().len(), FILES);
        check(&other, "withdrawn");
        // Its own edit and run in the meantime.
        assert_eq!(
            other.edit("2.test.mjs", &format!("{PASS}//{name}")),
            ["2.test.mjs"]
        );
        other.current();
        assert_eq!(w.own.without_key().len(), FILES);
        assert_eq!(told(&w.own, "2.test.mjs"), None);
        other.edit("2.test.mjs", PASS);
        other.current();
        check(&other, "after its own run");
        w.own.current();
        if name == "vx" {
            // What one worktree reads is an input in the other one as well.
            assert_eq!(other.without_key(), ["1.test.mjs"]);
            other.proven();
        } else {
            check(&other, "listed");
        }
    }
    assert_eq!(told(&w.own, "1.test.mjs").as_deref(), Some("fail"));
    other.current();
    assert_eq!(told(&other, "1.test.mjs").as_deref(), Some("pass"));
    assert_eq!(other.keys().len(), keys.len());
    w.own.proven();
    let warm = w.own.keys();
    let (w, cold) = w.cold();
    assert_eq!(warm, cold);
    other.j.retire().unwrap();
    w.own.j.retire().unwrap();
}

/// A run that began before the new file saves its result in between.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_that_comes_in_between_is_not_proven_before_the_listing() {
    let repo = repo_with_imports();
    let mut w = Work::new(&repo);
    let mut between = 0;
    for i in 0..2 {
        w.write(
            "2.test.mjs",
            &format!(
                "import test from 'node:test'; import {{setTimeout as wait}} from 'node:timers/promises';
                 test('works',async()=>{{await wait(400);}}); // {i}"
            ),
        );
        w.own.j.engine_mut().reconcile();
        drive(&mut w.own.j, |j| {
            j.engine().control().running && j.engine().pending().is_none()
        });
        w.write(&format!("new{i}.mjs"), "1;");
        assert_eq!(w.withdrawn().len(), FILES);
        // The run ends now, and the engine hears of it after the new file.
        thread::sleep(Duration::from_millis(900));
        let start = Instant::now();
        while !(w.own.j.engine().control().ready
            && w.own.j.engine().pending().is_none()
            && w.own.j.engine().status().files.iter().all(|f| f.current))
        {
            assert!(start.elapsed() < Duration::from_secs(12));
            if w.own.j.engine().pending().is_none() {
                w.own.j.sync_shared().unwrap();
            }
            w.own.j.engine_mut().step(1, 1000).unwrap();
            let result = matches!(w.own.j.engine().pending(), Some((_, Write::Results(_))));
            let gap = marked(&repo);
            if let Progress::Committed(_) = w.own.j.poll(1000).unwrap() {
                w.own.proven();
                if result && gap && marked(&repo) {
                    between += 1;
                    assert_eq!(told(&w.own, "2.test.mjs"), None);
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(told(&w.own, "2.test.mjs").as_deref(), Some("pass"));
    }
    eprintln!("{between} results came in between");
    let warm = w.own.keys();
    let (w, cold) = w.cold();
    assert_eq!(warm, cold);
    w.own.j.retire().unwrap();
}
