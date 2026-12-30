//! 032-672: a pass that only learns that new paths do not exist changes
//! nothing that is known, and takes no key. What appears later still does.
use super::fixture::*;
use squeal_daemon::{inventory, journal::Journal};
use squeal_engine::assembly::Write;
use std::fs;

// Git ignores `out`, and does not look into `nest`.
const NEW: [&str; 2] = ["gone.txt", "out/gone.txt"];
const OLD: [&str; 2] = ["out/old.txt", "nest/old.txt"];

fn observe(repo: &Repo, reads: &str) {
    let stamp = repo.read(inventory::stamp);
    let db = repo.fault_db();
    for (key, value) in [
        ("observed.app", reads),
        ("dev.inventory.growth", &(stamp + 1).to_string()),
    ] {
        db.execute("INSERT OR REPLACE INTO meta VALUES (?,?)", [key, value])
            .unwrap();
    }
}
/// The key and the validity of the test file that read nothing new.
fn stored(repo: &Repo, id: &str) -> (Option<String>, String) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT k.key, s.validity FROM test_file_keys k, known_states s
             JOIN checks c ON c.id=s.check_id AND c.test_path=k.path AND c.kind='test'
             WHERE k.worktree_id=?1 AND s.worktree_id=?1 AND k.path='y.test.mjs'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
}
/// Both files pass, y once read the old paths, and x has read these since.
/// Stops at the pass that looks at them.
fn learned(repo: &Repo, new: &[&str]) -> (Journal, String, String) {
    let quoted = |paths: &[&str]| format!(r#"["{}"]"#, paths.join(r#"",""#));
    let old = format!(r#""y.test.mjs":{}"#, quoted(&OLD));
    fs::write(repo.root.join("y.test.mjs"), PASS).unwrap();
    fs::write(repo.root.join(".gitignore"), "node_modules\nout\n").unwrap();
    fs::create_dir_all(repo.root.join("nest/.git")).unwrap();
    fs::create_dir_all(repo.root.join("out")).unwrap();
    observe(repo, &format!("{{{old}}}"));
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == 2 && files.iter().all(|f| f.current)
    });
    let id = j.engine().worktree().to_owned();
    let (key, validity) = stored(repo, &id);
    assert_eq!(validity, "current");
    observe(repo, &format!(r#"{{{old},"x.test.mjs":{}}}"#, quoted(new)));
    assert!(j.refresh_shared().unwrap());
    drive(&mut j, |j| match j.engine().pending() {
        Some((_, Write::Revision(r))) => r.updates().iter().any(|u| u.record.is_none()),
        Some((_, Write::Inventory(_))) => panic!("published without a look"),
        _ => false,
    });
    let (_, Write::Revision(r)) = j.engine().pending().unwrap() else {
        unreachable!()
    };
    assert!(r.number().is_none() && r.touched().is_empty());
    (j, id, key.unwrap())
}
/// Every pass before the next keys.
fn passes(j: &mut Journal) {
    loop {
        drive(j, |j| j.engine().pending().is_some());
        match j.engine().pending().unwrap().1 {
            Write::Revision(_) => assert!(commit(j).is_empty()),
            Write::Inventory(_) => return,
            Write::Results(_) | Write::Kept(..) => panic!("a run before the keys"),
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_look_that_finds_nothing_known_changed_takes_no_key() {
    let repo = Repo::live(PASS, true);
    let (mut j, id, key) = learned(&repo, &NEW);
    assert!(!j.engine().pending_pass_changed());
    let kept = || assert_eq!(stored(&repo, &id), (Some(key.clone()), "current".into()));
    assert!(commit(&mut j).is_empty());
    kept();
    drive(&mut j, |j| j.engine().control().ready);
    kept();
    j.retire().unwrap();
}

/// The keys that such a pass left still rest on what is not there.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_path_that_appears_before_the_next_publication_takes_every_key() {
    for (path, stopped) in [
        (NEW[0], false),
        (NEW[1], false),
        (OLD[0], false),
        (OLD[1], false),
        (OLD[0], true),
        (OLD[1], true),
    ] {
        let repo = Repo::live(PASS, true);
        let (mut j, id, key) = learned(&repo, &NEW);
        assert!(commit(&mut j).is_empty());
        assert_eq!(stored(&repo, &id).0, Some(key));
        fs::write(repo.root.join(path), "now").unwrap();
        if stopped {
            j.retire().unwrap();
            j = repo.start("after");
        } else {
            j.engine_mut().reconcile();
        }
        passes(&mut j);
        let now = stored(&repo, &id);
        assert_eq!(now, (None, "stale".into()), "{path} stopped: {stopped}");
        j.retire().unwrap();
    }
}

/// Git says nothing of a nested checkout, but the listing looks for a name
/// there too (032-880). So it takes no key either, and what comes there does.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_look_into_a_nested_checkout_takes_no_key_until_the_path_is_there() {
    let repo = Repo::live(PASS, true);
    let (mut j, id, key) = learned(&repo, &["nest/new.txt"]);
    assert!(!j.engine().pending_pass_changed());
    assert!(commit(&mut j).is_empty());
    drive(&mut j, |j| j.engine().control().ready);
    assert_eq!(stored(&repo, &id), (Some(key), "current".into()));
    fs::write(repo.root.join("nest/new.txt"), "now").unwrap();
    j.engine_mut().reconcile();
    passes(&mut j);
    let current = |j: &Journal, path| {
        let files = j.engine().status().files;
        files.iter().any(|f| f.file.path == path && f.current)
    };
    drive(&mut j, |j| j.engine().control().ready);
    assert!(current(&j, "y.test.mjs"));
    j.retire().unwrap();
}
