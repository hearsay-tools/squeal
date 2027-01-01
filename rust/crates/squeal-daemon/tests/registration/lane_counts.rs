//! An edit during a long count replaces the pass. What it counted stays (032-1314).
use super::*;
use squeal_code_pass::pass::{Pass, Policy, Read, Source};

const FILES: usize = 100;
const CUT: usize = 40;

fn text(n: usize) -> String {
    format!("function f(){{ return {n} }}")
}

#[test]
fn a_superseded_count_is_stored_and_the_next_pass_goes_on_from_there() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("repo");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let db = Backend {
        pids: Default::default(),
        kind: StoreKind::Code,
        scratch,
        permits: None,
        id: "root".into(),
        writer: writers.writer(StoreKind::Code),
        shared: Default::default(),
        active: Default::default(),
        broken: Default::default(),
        bell: crate::bell::Bell::new().unwrap().0,
    };
    let mut pass = Pass::new("root", ObjectFormat::Sha1);
    pass.part_files = 8;
    for n in 0..FILES {
        let source = Source::bytes(text(n).as_bytes(), ObjectFormat::Sha1);
        pass.update(&format!("{n}.ts"), Some(source), 1);
    }
    let policy = Policy::default();
    let mut run = |cut: Option<usize>| {
        let cursor = db.read(|tx| pass.read(tx)).unwrap();
        let plan = pass.plan(cursor, &policy, 1, 1).unwrap();
        let snapshot = db.read(|tx| plan.read(tx)).unwrap();
        let mut read = 0;
        let mut counts = code::Counts::new(&db);
        let batch = snapshot.compute(
            |path| {
                if db.stale() {
                    return Read::Moved;
                }
                read += 1;
                if cut == Some(read) {
                    db.shared.generation.fetch_add(1, Ordering::AcqRel);
                }
                let n = path.split('.').next().unwrap().parse().unwrap();
                Read::Bytes(text(n).into_bytes())
            },
            &mut counts,
        );
        counts.settle().unwrap();
        (read, batch.is_ok())
    };
    assert_eq!(run(Some(CUT)), (CUT, false));
    let stored = |tx: &rusqlite::Transaction| {
        tx.query_row("SELECT count(*) FROM counts", [], |r| r.get::<_, i64>(0))
    };
    assert_eq!(db.read(stored).unwrap(), CUT as i64);
    db.active.store(1, Ordering::Release);
    assert_eq!(run(None), (FILES - CUT, true));
    assert!(!db.broken.load(Ordering::Acquire));
    writers.close().unwrap();
}
