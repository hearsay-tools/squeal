use squeal_engine::{paths::PathId, revision::*};
use squeal_keys::files::{ObjectFormat, blob_hash};
use std::{collections::VecDeque, io};

fn batch(candidates: Vec<Candidate>) -> Batch {
    Batch {
        trigger: Trigger::Watch,
        created_at: 3000,
        head: HeadState {
            head: Some("abc".into()),
            dirty: true,
            unmerged: Some(vec![]),
        },
        candidates,
    }
}

fn stat(tick: i64) -> FileStat {
    FileStat {
        inode: 10,
        size: 1,
        mtime_ms: tick as f64,
        ctime_ms: tick as f64,
    }
}

fn hash(byte: u8) -> String {
    blob_hash(&[byte], ObjectFormat::Sha1)
}

struct Script {
    stats: VecDeque<Option<FileStat>>,
    reads: VecDeque<Option<u8>>,
    now: i64,
}

impl Script {
    fn new(ticks: &[i64], bytes: &[u8]) -> Self {
        Self {
            stats: ticks.iter().map(|&t| Some(stat(t))).collect(),
            reads: bytes.iter().copied().map(Some).collect(),
            now: 3000,
        }
    }
}

impl Source for Script {
    fn stat(&mut self, _: &[u8]) -> io::Result<Option<FileStat>> {
        Ok(self.stats.pop_front().unwrap())
    }
    fn hash(&mut self, _: &[u8]) -> io::Result<Option<String>> {
        Ok(self.reads.pop_front().unwrap().map(hash))
    }
    fn now(&mut self) -> i64 {
        self.now
    }
}

fn seeded(tick: i64) -> (Ledger, PathId) {
    let mut ledger = Ledger::default();
    let id = ledger.intern(b"file").unwrap();
    let staged = ledger
        .stage(
            &mut Script::new(&[tick, tick], b"a"),
            batch(vec![Candidate::seed(id)]),
        )
        .unwrap();
    assert!(staged.number().is_none());
    assert_eq!(ledger.hash(id), Content::Unknown);
    ledger.accept(staged).unwrap();
    assert_eq!(ledger.number(), 0);
    (ledger, id)
}

#[test]
fn equal_stat_is_racy_until_rehashed_outside_the_window() {
    let (mut ledger, id) = seeded(1001);
    let mut script = Script::new(&[1001, 1001, 1001], b"b");
    script.now = 3001;
    let staged = ledger
        .stage(&mut script, batch(vec![Candidate::file(id)]))
        .unwrap();
    assert_eq!(staged.number(), Some(1));
    assert_eq!(
        staged.changes()[0].old_hash.as_deref(),
        Some(hash(b'a').as_str())
    );
    ledger.accept(staged).unwrap();
    assert_eq!(ledger.hash(id), Content::Present(&hash(b'b')));
    let same = ledger
        .stage(&mut script, batch(vec![Candidate::file(id)]))
        .unwrap();
    assert!(same.updates().is_empty());
    assert!(same.changes().is_empty());
    assert!(script.stats.is_empty());
}

#[test]
fn moving_stat_retries_never_pair_old_bytes_with_new_stat() {
    let (mut ledger, id) = seeded(10);
    let staged = ledger
        .stage(
            &mut Script::new(&[11, 12, 12], b"bc"),
            batch(vec![Candidate::file(id)]),
        )
        .unwrap();
    ledger.accept(staged).unwrap();
    assert_eq!(ledger.hash(id), Content::Present(&hash(b'c')));
    assert_eq!(ledger.record(id).unwrap().stat, stat(12));
    let err = ledger
        .stage(
            &mut Script::new(&[13, 14, 15, 16], b"def"),
            batch(vec![Candidate::file(id)]),
        )
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::WouldBlock);
    assert!(err.to_string().contains("file"));
    assert_eq!(ledger.number(), 1);
    assert_eq!(ledger.hash(id), Content::Present(&hash(b'c')));
}

#[test]
fn gone_at_stat_read_or_after_read_is_absent_and_recreate_is_an_add() {
    for gone in 0..3 {
        let (mut ledger, id) = seeded(10);
        let mut script = Script::new(&[11, 11], b"b");
        match gone {
            0 => script.stats[0] = None,
            1 => script.reads[0] = None,
            _ => script.stats[1] = None,
        }
        let staged = ledger
            .stage(&mut script, batch(vec![Candidate::file(id)]))
            .unwrap();
        assert_eq!(staged.changes()[0].new_hash, None);
        ledger.accept(staged).unwrap();
        assert_eq!(ledger.hash(id), Content::Absent);
        assert_eq!(ledger.present().count(), 0);
        let staged = ledger
            .stage(
                &mut Script::new(&[10, 10], b"a"),
                batch(vec![Candidate::file(id)]),
            )
            .unwrap();
        assert_eq!(staged.number(), Some(2));
        assert_eq!(staged.changes()[0].old_hash, None);
    }
}

#[test]
fn last_candidate_wins_and_sorted_unique_deltas_keep_git_state() {
    let mut ledger = Ledger::default();
    let raw = ledger.intern(b"\xff").unwrap();
    let bmp = ledger.intern("\u{e000}".as_bytes()).unwrap();
    let astral = ledger.intern("😀".as_bytes()).unwrap();
    let absent = ledger.intern(b"missing").unwrap();
    let mut input = batch(vec![
        Candidate::file(raw),
        Candidate::absent(astral),
        Candidate::file(bmp),
        Candidate::file(astral).ignored(true),
        Candidate::absent(absent),
    ]);
    input.head.unmerged = Some(vec![bmp]);
    let staged = ledger
        .stage(&mut Script::new(&[10; 6], b"abc"), input)
        .unwrap();
    assert_eq!(
        staged.changes().iter().map(|c| c.path).collect::<Vec<_>>(),
        [astral, bmp, raw]
    );
    assert!(staged.changes()[0].ignored);
    assert_eq!(staged.trigger(), Trigger::Watch);
    assert_eq!(staged.created_at(), 3000);
    ledger.accept(staged).unwrap();
    assert_eq!(ledger.hash(absent), Content::Absent);
    assert_eq!(ledger.head().unwrap().unmerged, Some(vec![bmp]));
    assert!(ledger.head().unwrap().dirty);
    let mut moved = batch(vec![]);
    moved.head.head = Some("def".into());
    moved.head.dirty = false;
    let staged = ledger.stage(&mut Script::new(&[], b""), moved).unwrap();
    assert_eq!(staged.number(), None);
    ledger.accept(staged).unwrap();
    assert_eq!(ledger.number(), 1);
    assert_eq!(ledger.head().unwrap().head.as_deref(), Some("def"));
    assert_eq!(ledger.head().unwrap().unmerged, Some(vec![]));
}

#[test]
fn failed_writer_is_retryable_but_sibling_stages_conflict_even_after_touch() {
    let (mut ledger, id) = seeded(10);
    let stage = |ledger: &Ledger, bytes: &[u8]| {
        ledger
            .stage(
                &mut Script::new(&[11, 11], bytes),
                batch(vec![Candidate::file(id)]),
            )
            .unwrap()
    };
    let touch = stage(&ledger, b"a");
    let stale = stage(&ledger, b"b");
    assert_eq!(touch.touched(), &[id]);
    let (mut foreign, _) = seeded(10);
    assert!(foreign.apply(&touch, |_| panic!("wrong worktree")).is_err());
    assert!(
        ledger
            .apply(&touch, |_| Err(io::Error::other("rollback")))
            .is_err()
    );
    assert_eq!(ledger.record(id).unwrap().stat, stat(10));
    ledger.apply(&touch, |_| Ok(())).unwrap();
    assert_eq!(ledger.number(), 0);
    assert_eq!(ledger.record(id).unwrap().stat, stat(11));
    assert!(ledger.apply(&stale, |_| panic!("must not write")).is_err());
    let edit = ledger
        .stage(
            &mut Script::new(&[12, 12], b"b"),
            batch(vec![Candidate::file(id)]),
        )
        .unwrap();
    assert!(
        ledger
            .apply(&edit, |_| Err(io::Error::other("rollback")))
            .is_err()
    );
    assert_eq!(ledger.number(), 0);
    assert_eq!(ledger.hash(id), Content::Present(&hash(b'a')));
    ledger.accept(edit).unwrap();
    assert_eq!(ledger.number(), 1);
}

#[test]
fn restart_rechecks_even_matching_stat_and_never_resets_or_wraps() {
    let (ledger, id) = seeded(10);
    let row = (b"file", ledger.record(id).unwrap().clone());
    assert!(Ledger::restore(-1, [row.clone()]).is_err());
    assert!(Ledger::restore(9, [row.clone(), row.clone()]).is_err());
    let mut restored = Ledger::restore(9, [row.clone()]).unwrap();
    let id = restored.paths().lookup(b"file").unwrap();
    assert_eq!(restored.hash(id), Content::Unknown);
    let staged = restored
        .stage(
            &mut Script::new(&[10, 10], b"a"),
            batch(vec![Candidate::file(id)]),
        )
        .unwrap();
    assert_eq!(staged.number(), None);
    restored.accept(staged).unwrap();
    assert_eq!(restored.hash(id), Content::Present(&hash(b'a')));
    let staged = restored
        .stage(
            &mut Script::new(&[11, 11], b"b"),
            batch(vec![Candidate::seed(id)]),
        )
        .unwrap();
    assert_eq!(staged.number(), Some(10));
    let max = Ledger::restore(i64::MAX, [row]).unwrap();
    assert!(
        max.stage(
            &mut Script::new(&[10, 10], b"b"),
            batch(vec![Candidate::file(id)])
        )
        .is_err()
    );
}

#[test]
fn run_barrier_sees_reverted_bytes_but_not_unchanged_racy_reads() {
    let (mut ledger, id) = seeded(1001);
    let started = ledger.epoch();
    for (byte, moved) in [(b'a', false), (b'b', true), (b'a', true)] {
        let staged = ledger
            .stage(
                &mut Script::new(&[1001, 1001], &[byte]),
                batch(vec![Candidate::file(id)]),
            )
            .unwrap();
        assert!(staged.touched().is_empty());
        ledger.accept(staged).unwrap();
        assert_eq!(ledger.moved_at(id).unwrap() > started, moved);
    }
    assert_eq!(ledger.hash(id), Content::Present(&hash(b'a')));
    assert_eq!(ledger.number(), 2);
}

/// 032-1307. What a proof digests is asked for at each listing, and most
/// passes between two of them find nothing.
#[test]
fn only_a_record_that_moved_ends_the_kept_digest() {
    let (mut ledger, id) = seeded(1000);
    let made = std::cell::Cell::new(0);
    let ask = |ledger: &Ledger| {
        let next = made.get() + 1;
        let digest = ledger.rows_digest(|| {
            made.set(next);
            [next; 32]
        });
        assert_eq!(digest, [made.get(); 32]);
        made.get()
    };
    let pass = |ledger: &mut Ledger, script: &mut Script| {
        let staged = ledger.stage(script, batch(vec![Candidate::file(id)]));
        ledger.accept(staged.unwrap()).unwrap();
    };
    assert_eq!((ask(&ledger), ask(&ledger)), (1, 1));
    let epoch = ledger.epoch();
    pass(&mut ledger, &mut Script::new(&[1000], b""));
    assert_ne!(ledger.epoch(), epoch);
    assert_eq!(ask(&ledger), 1, "a quiet pass");
    pass(&mut ledger, &mut Script::new(&[1500, 1500], b"a"));
    assert_eq!(ask(&ledger), 2, "a touch");
    pass(&mut ledger, &mut Script::new(&[1600, 1600], b"b"));
    assert_eq!(ask(&ledger), 3, "an edit");
    // A write that fails leaves the ledger, and its digest.
    let mut gone = Script::new(&[], b"");
    gone.stats.push_back(None);
    let staged = ledger.stage(&mut gone, batch(vec![Candidate::file(id)]));
    let staged = staged.unwrap();
    let failed = ledger.apply(&staged, |_| Err(io::ErrorKind::Other.into()));
    assert!(failed.is_err());
    assert_eq!(ask(&ledger), 3);
    ledger.accept(staged).unwrap();
    assert_eq!(ask(&ledger), 4, "a removal");
}
