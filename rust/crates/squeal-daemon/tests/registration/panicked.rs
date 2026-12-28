//! 032-1093: a panic in the thread of an engine ends that engine, and with the
//! last one the daemon. The daemon's log names it.
use super::*;
use squeal_store::StoreKind;
use std::os::unix::fs::DirBuilderExt;

fn live() -> (tempfile::TempDir, PathBuf, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    fs::create_dir(&root).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::ensure_live(&root).unwrap();
    (tmp, root, scratch)
}

#[test]
fn an_engine_that_a_panic_ends_names_it_in_the_log_once() {
    let (tmp, root, scratch) = live();
    let _panics = crate::panics::watch(&scratch);
    let writers = crate::writer::Writers::open(&scratch).unwrap();
    let capacity = Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let owned = tmp.path().canonicalize().unwrap().join("owners");
    fs::DirBuilder::new().mode(0o700).create(&owned).unwrap();
    let mut pool = Owners::new(
        scratch.clone(),
        writers.writer(StoreKind::Main),
        capacity,
        owned,
        Duration::from_secs(1),
    )
    .unwrap();
    let id = layout::worktree_id_for(&root).unwrap();
    let log = || {
        let log = root.join(format!(".git/squeal/logs/daemon-{id}.log"));
        fs::read_to_string(log).unwrap_or_default()
    };
    let h = pool.start(settings(&root)).unwrap();
    wait(|| h.last().is_ok());
    assert!(!h.retire(end()).unwrap().failed);
    assert!(!log().contains("ended"), "{}", log());
    install(&mut pool, |cut, _| {
        if matches!(cut, Cut::BeforePoll) {
            panic!("on purpose");
        }
    });
    let h = pool.start(settings(&root)).unwrap();
    wait(|| h.finished());
    assert!(h.retire(end()).unwrap().failed);
    let log = log();
    let place = "it panicked at crates/squeal-daemon/";
    assert_eq!(log.matches(place).count(), 1, "{log}");
    assert_eq!(log.matches(" panicked at ").count(), 1, "{log}");
    assert!(log.trim_end().ends_with(": on purpose"), "{log}");
}

/// The engine gets the panic of its own write as an error.
#[test]
fn a_write_that_panics_names_it_to_its_engine() {
    use crate::writer::{Completion, Job, Priority};
    let (_tmp, _root, scratch) = live();
    let _panics = crate::panics::watch(&scratch);
    let writers = crate::writer::Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let job = Job::new("w", Priority::Edit, |_| -> rusqlite::Result<()> {
        panic!("on purpose at /home/me/a.rs")
    });
    let Completion::RolledBack { error: e, .. } = writer.submit(job).unwrap().wait_until(end())
    else {
        panic!("the write was not refused")
    };
    let why = crate::panics::of_engine(&Ok(Err::<(), _>(io::Error::other(e)))).unwrap();
    let place = "writer job panicked at crates/squeal-daemon/";
    assert!(why.starts_with(place), "{why}");
    assert!(why.ends_with(": on purpose at <path>"), "{why}");
    let other = io::Error::other("the store is locked");
    assert_eq!(crate::panics::of_engine(&Ok(Err::<(), _>(other))), None);
}
