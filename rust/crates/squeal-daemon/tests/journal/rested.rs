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
        squeal_store::withdrawn::hide(&db, false).unwrap();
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

/// 032-1183. Measure just the Revision transaction, not the subsequent
/// inventory (which still advances every membership revision). One tracked
/// edit plus ledger and marker rows fits in 20 changes and 12 WAL frames.
/// Even one row per glob reader would break that budget.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn unrelated_bytes_leave_glob_keys_in_place() {
    let repo = Repo::init(|root| {
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        put("package.json", r#"{"type":"module"}"#);
        put(".gitignore", "node_modules/\n");
        fs::create_dir(root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        put(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs']}};",
        );
        put("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
        put("other.mts", "export default 1;");
        put("a.part.mjs", "export default 1;");
        put(
            "via.mjs",
            "export default import.meta.glob('./*.part.mjs',{eager:true});",
        );
        for n in 0..256 {
            put(&format!("{n}.test.mjs"), "import './via.mjs';");
        }
    });
    let mut j = repo.start("owner");
    ready(&mut j);
    j.engine_mut().hold_until(None);
    let keyed = || {
        repo.read(|tx| {
            tx.query_row("SELECT count(key) FROM test_file_keys", [], |r| {
                r.get::<_, i64>(0)
            })
        })
    };
    assert_eq!(keyed(), 256);
    fs::write(repo.root.join("other.mts"), "export default 2;").unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    // A foreign checkpoint can itself end the writer's lineage. Wait for
    // its own idle checkpoint instead, exactly as in the other rest cases.
    let shrinks = repo.writer.stats().shrinks;
    until(|| repo.writer.stats().shrinks > shrinks);
    assert_eq!(j.engine().pending_withdrawal().map(|v| v.len()), Some(0));
    let mut log = repo
        .scratch
        .database(StoreKind::Main)
        .unwrap()
        .into_os_string();
    log.push("-wal");
    assert_eq!(fs::metadata(&log).unwrap().len(), 0);
    let before = repo.writer.stats().committed_changes;
    assert!(commit(&mut j).is_empty());
    let rows = repo.writer.stats().committed_changes - before;
    let bytes = fs::metadata(log).unwrap().len();
    let withdrawn = 256 - keyed();
    eprintln!("{rows} rows, {bytes} WAL bytes, {withdrawn} withdrawn");
    assert!(rows <= 20 && bytes <= 32 + 12 * (4096 + 24) && withdrawn == 0);
    j.retire().unwrap();
}
