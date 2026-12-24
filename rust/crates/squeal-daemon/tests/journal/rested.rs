//! 032-616: an edit after a pause. The writer cleans up when nobody writes,
//! and what it knew about the rows outlives that, unless another one wrote.
use super::fixture::*;
use squeal_daemon::journal::Journal;
use squeal_store::StoreKind;
use std::{fs, path::Path, process::Command};

struct Two {
    repo: Repo,
    own: Journal,
    other: Journal,
}

/// Two worktrees with eight current test files each, whose rows are trusted.
fn settled() -> Two {
    let repo = Repo::live(PASS, true);
    let peer = repo.linked();
    let worktrees = [(repo.root.clone(), "own"), (peer, "other")];
    let [own, other] = worktrees.map(|(root, name)| {
        for i in 0..7 {
            fs::write(root.join(format!("{i}.test.mjs")), PASS).unwrap();
        }
        let mut j = repo.at(&root, name);
        current(&mut j);
        j
    });
    let mut two = Two { repo, own, other };
    // The first listing of the other one was news for both. This edit checks
    // every row here again.
    two.edits(&two.repo.root.clone(), true);
    current(&mut two.own);
    two
}

fn current(j: &mut Journal) {
    drive(j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
}

impl Two {
    /// The clean-up has cut the log.
    fn rests(&self) {
        let before = self.repo.writer.stats().shrinks;
        until(|| self.repo.writer.stats().shrinks > before);
        let mut log = self.store().into_os_string();
        log.push("-wal");
        assert_eq!(fs::metadata(log).unwrap().len(), 0);
    }

    fn store(&self) -> std::path::PathBuf {
        self.repo.scratch.database(StoreKind::Main).unwrap()
    }

    fn edits(&mut self, root: &Path, own: bool) {
        let file = root.join("x.test.mjs");
        let text = fs::read_to_string(&file).unwrap() + "\n// edit";
        fs::write(file, text).unwrap();
        let j = if own { &mut self.own } else { &mut self.other };
        assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
        assert_eq!(j.engine().pending_withdrawal().unwrap().len(), 1);
        assert!(commit(j).is_empty());
    }

    /// The files without a key after one quiet edit, and how many are no
    /// longer current.
    fn withdrawn(mut self) -> (Vec<String>, i64) {
        self.edits(&self.repo.root.clone(), true);
        let id = self.own.engine().worktree().to_owned();
        let db = self.repo.fault_db();
        let sql = "SELECT path FROM test_file_keys
            WHERE worktree_id=? AND key IS NULL ORDER BY path";
        let mut rows = db.prepare(sql).unwrap();
        let paths = rows.query_map([&id], |r| r.get(0)).unwrap();
        let paths = paths.collect::<Result<_, _>>().unwrap();
        let sql = "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE worktree_id=? AND validity<>'current' AND c.kind='file'";
        let withdrawn = db.query_row(sql, [&id], |r| r.get(0)).unwrap();
        self.own.retire().unwrap();
        self.other.retire().unwrap();
        (paths, withdrawn)
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_quiet_edit_after_a_rest_withdraws_only_its_own_file() {
    let two = settled();
    two.rests();
    assert_eq!(two.withdrawn(), (vec!["x.test.mjs".to_owned()], 1));
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_foreign_write_in_the_rest_has_the_next_edit_check_every_file() {
    let two = settled();
    two.rests();
    // Any row, of another process: what it wrote is not known to the daemon.
    // It can also cut the log, so nothing of the daemon still reads.
    let run = "const db = new (require('node:sqlite').DatabaseSync)(process.argv[1]);
        db.exec(\"INSERT INTO meta VALUES ('foreign','1')\");
        console.log(db.prepare('PRAGMA wal_checkpoint(TRUNCATE)').get().busy)";
    let mut node = Command::new(std::env::var("SQUEAL_NODE").unwrap());
    let done = node.args(["-e", run]).arg(two.store()).output().unwrap();
    assert_eq!(done.stdout, b"0\n", "{done:?}");
    let (paths, withdrawn) = two.withdrawn();
    assert_eq!((paths.len(), withdrawn), (8, 8));
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_edit_of_the_other_worktree_in_the_rest_takes_no_key_here() {
    let mut two = settled();
    two.rests();
    let peer = two.repo.root.parent().unwrap().join("peer");
    two.edits(&peer, false);
    current(&mut two.other);
    two.rests();
    assert_eq!(two.withdrawn(), (vec!["x.test.mjs".to_owned()], 1));
}
