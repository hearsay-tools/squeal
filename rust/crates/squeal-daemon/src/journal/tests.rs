use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

thread_local! {
    pub(super) static SNAPSHOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn a_step_opens_the_store_only_after_growth_and_a_forced_refresh_always() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = writer::Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let temp = tempfile::tempdir().unwrap();
    let env = squeal_worktree::WorktreeEnv::new(
        root,
        temp.path().into(),
        temp.path().into(),
        "/usr/bin/git".into(),
        Some("/usr/bin/true".into()),
        Default::default(),
    )
    .unwrap();
    let reg = squeal_engine::assembly::Registration::new(env, "/unused".into(), "alpha".into());
    let mut journal = crate::journal::Journal::start(&scratch, &writer, reg, 0, 100).unwrap();
    let commit = |sql: &'static str| {
        let job = Job::new("a", Priority::Ledger, move |tx| tx.execute(sql, []));
        Request::new(job).wait(&writer).unwrap();
    };
    assert!(!journal.sync_shared().unwrap());
    SNAPSHOTS.set(0);
    // Each commit moves the writer's count, so each step has to look.
    for _ in 0..20 {
        commit("INSERT OR REPLACE INTO meta VALUES ('other',random())");
        assert!(!journal.sync_shared().unwrap());
    }
    assert_eq!(SNAPSHOTS.take(), 0);
    assert!(!journal.refresh_shared().unwrap());
    assert_eq!(SNAPSHOTS.take(), 1);
    commit("INSERT OR REPLACE INTO meta VALUES ('dev.inventory.growth','1')");
    journal.sync_shared().unwrap();
    assert_eq!(SNAPSHOTS.take(), 1);
    journal.sync_shared().unwrap();
    assert_eq!(SNAPSHOTS.take(), 0);
    journal.retire().unwrap();
    writers.close().unwrap();
}

mod made_up;
mod replay;
