//! 032-552. A judgement costs what moved since the last one, and what it
//! learned about a record does not outlive that record.
use super::*;

const TESTS: [(&str, &str); 4] = [
    ("1.ts", "k1"),
    ("2.ts", "k2"),
    ("3.ts", "k3"),
    ("4.ts", "k4"),
];

struct Repo {
    db: Store,
    blob: String,
    memory: Memory,
    step: Step<'static>,
    /// The files whose rows the last judgement read.
    files: usize,
    _dir: tempfile::TempDir,
}
impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(dir.path()).unwrap();
        let mut pass = Pass::new("w", ObjectFormat::Sha1);
        let blob = Source::bytes(TEXT.as_bytes(), ObjectFormat::Sha1);
        for path in ["a.ts", "b.ts"] {
            pass.update(path, Some(blob.clone()), 1);
        }
        pass.run(&db, &Policy::default(), 1, 1, |_| Read::Bytes(TEXT.into()))
            .unwrap();
        let mut step = Step::new("w", 1, 100, 3.);
        load(&mut step, &["a.ts", "b.ts"], &TESTS);
        Self {
            db,
            blob: blob.blob,
            memory: Memory::default(),
            step,
            files: 0,
            _dir: dir,
        }
    }
    fn put(&self, key: &str, hit: i64, at: i64) {
        let record = CoverageRecord {
            sources: (["a.ts", "b.ts"].iter())
                .map(|path| CoverageSource {
                    path: (*path).into(),
                    ..source(&self.blob, hit)
                })
                .collect(),
            unread: vec![],
        };
        self.db.put_parts(key, 4, &record, at).unwrap();
    }
    /// What this judgement did, and the rows it wrote.
    fn judge(&mut self) -> (Work, u64) {
        let tx = self.db.connection().unchecked_transaction().unwrap();
        let cursor = self.step.read(&mut self.memory, &tx).unwrap();
        let plan = cursor.plan(&mut self.memory);
        let batch = plan.read(&tx).unwrap().compute().unwrap();
        let before = self.db.connection().total_changes();
        batch.apply(&tx).unwrap();
        tx.commit().unwrap();
        let rows = self.db.connection().total_changes() - before;
        let work = batch.work();
        self.files = work.files;
        (Work { files: 0, ..work }, rows)
    }
    fn outcome(&self) -> Outcome {
        self.db.states("w", "a.ts").unwrap()[2].outcome
    }
}
fn work(records: usize, signatures: usize, parts: usize) -> Work {
    Work {
        records,
        signatures,
        parts,
        files: 0,
    }
}

#[test]
fn a_judgement_reads_and_writes_what_moved() {
    let mut r = Repo::new();
    for (i, (_, key)) in TESTS.iter().enumerate() {
        r.put(key, i64::from(i == 0), 10);
    }
    // Two files, each with two different coverages from four tests.
    let (first, rows) = r.judge();
    assert_eq!(first, work(4, 2, 4));
    assert!(rows > 0);
    assert_eq!(r.judge(), (work(0, 0, 0), 0));
    // One test ran again with the same coverage: a new signature, and only
    // the summary that holds it is written.
    r.put("k2", 0, 20);
    assert_eq!(r.judge(), (work(1, 2, 4), 1));
    assert_eq!(r.judge(), (work(0, 0, 0), 0));
    // A new threshold signs and judges again, from what is known.
    r.step.threshold = 7.;
    assert_eq!(r.judge().0, work(0, 2, 4));
    // An empty memory signs again, but unchanged files need no record.
    r.memory = Memory::default();
    assert_eq!(r.judge(), (work(0, 2, 0), 0));
}

#[test]
fn a_file_that_still_waits_reads_no_record_unless_it_fails() {
    let mut r = Repo::new();
    r.put("k1", 1, 10);
    assert_eq!(r.judge().0, work(0, 2, 0));
    r.put("k2", 0, 20);
    assert_eq!(r.judge().0, work(0, 2, 0));
    for key in ["k1", "k2", "k3", "k4"] {
        r.put(key, 0, 30);
    }
    r.judge();
    assert_eq!(r.outcome(), Outcome::Fail);
    // It fails, and a new key waits: a record can still bring it back.
    r.step.tests[3].condition = Condition::Ready("k5");
    r.put("k3", 1, 40);
    assert_eq!(r.judge().0, work(1, 2, 4));
    assert_eq!(r.outcome(), Outcome::Pass);
}

/// 032-1305. While tests run, most files wait at each judgement. One that has
/// nothing to say yet costs no look at its functions, as in stable.
#[test]
fn a_file_that_waits_reads_no_state_unless_it_fails_or_its_tests_changed() {
    let mut r = Repo::new();
    r.judge();
    assert_eq!(r.files, 2, "the first states are made for both");
    r.put("k1", 1, 10);
    r.judge();
    assert_eq!(r.files, 0, "three records are missing");
    for key in ["k2", "k3", "k4"] {
        r.put(key, 0, 20);
    }
    r.judge();
    assert_eq!((r.files, r.outcome()), (2, Outcome::Pass));
    r.judge();
    assert_eq!(r.files, 0, "nothing moved");
    r.step.tests[3].condition = Condition::Pending(Pending::Run);
    r.judge();
    assert_eq!((r.files, r.outcome()), (0, Outcome::Pass));
    // Another test loads them, and one cannot be judged: what the others said
    // is of other tests now.
    r.step.tests[3].condition = Condition::Unknown(Unknown::NoRecord);
    r.step.tests[3].test_path = "5.ts";
    r.judge();
    assert_eq!((r.files, r.outcome()), (2, Outcome::Unknown));
    r.judge();
    assert_eq!(r.files, 0);
}

/// Stable and this daemon store over a record at a later time, also within a
/// millisecond.
#[test]
fn a_record_stored_over_another_is_read_again() {
    let mut r = Repo::new();
    TESTS.iter().for_each(|(_, key)| r.put(key, 0, 10));
    r.judge();
    assert_eq!(r.outcome(), Outcome::Fail);
    r.put("k1", 1, 10);
    assert_eq!(r.judge().0, work(1, 2, 4));
    assert_eq!(r.outcome(), Outcome::Pass);
}

#[test]
fn a_pruned_record_is_forgotten() {
    let mut r = Repo::new();
    TESTS.iter().for_each(|(_, key)| r.put(key, 0, 10));
    r.judge();
    let prune = |sql: &str| r.db.connection().execute(sql, []).unwrap();
    assert_eq!(prune("DELETE FROM coverage WHERE result_key='k1'"), 1);
    r.judge();
    let summary = r.db.meta("coverage:w").unwrap().unwrap();
    assert!(summary.contains(r#""reason":"record""#), "{summary}");
    // Even the same time cannot bring the old facts back.
    r.put("k1", 1, 10);
    r.step.threshold = 7.;
    assert_eq!(r.judge().0, work(1, 2, 4));
    assert_eq!(r.outcome(), Outcome::Pass);
    // A part goes, while its record stays. It proves no line now.
    r.db.connection()
        .execute("DELETE FROM coverage_parts", [])
        .unwrap();
    r.step.threshold = 8.;
    r.judge();
    let summary = r.db.meta("coverage:w").unwrap().unwrap();
    assert!(summary.contains(r#""cause":"unread""#), "{summary}");
}

/// Then a pruned key can come back at the very time it had.
#[test]
fn a_clock_set_back_forgets_all() {
    let mut r = Repo::new();
    TESTS.iter().for_each(|(_, key)| r.put(key, 0, 10));
    r.judge();
    r.db.connection()
        .execute("DELETE FROM coverage WHERE result_key='k1'", [])
        .unwrap();
    r.put("k1", 1, 10);
    r.step.at = 10;
    r.step.threshold = 7.;
    assert_eq!(r.judge().0, work(4, 2, 4));
    assert_eq!(r.outcome(), Outcome::Pass);
}

#[test]
fn a_project_with_another_runner_moves_its_files() {
    let mut r = Repo::new();
    for runner in ["pytest", "nodeTest"] {
        r.step.tests[0].condition = Condition::Unknown(Unknown::NoRecord);
        r.step.tests[0].runner = Some(runner);
        r.judge();
        let summary = r.db.meta("coverage:w").unwrap().unwrap();
        let expected = format!(r#""runners":["{runner}"]"#);
        assert!(summary.contains(&expected), "{summary}");
    }
}

/// 032-726. `at` of a step is its clock.
#[test]
fn a_missing_record_is_waited_for_until_its_time() {
    let mut r = Repo::new();
    TESTS[1..].iter().for_each(|(_, key)| r.put(key, 0, 10));
    let summary = |r: &Repo| r.db.meta("coverage:w").unwrap().unwrap();
    for (test, until) in r.step.tests.iter_mut().zip([500, 300, 700, 900]) {
        test.runner = Some("Vitest");
        test.until = Some(until);
    }
    // Only the time of the missing one counts.
    r.step.at = 499;
    assert_eq!(r.step.run(&r.db).unwrap().wait, Some(500));
    r.judge();
    assert!(
        summary(&r).contains(r#""reason":"record""#),
        "{}",
        summary(&r)
    );
    r.step.at = 500;
    assert_eq!(r.step.run(&r.db).unwrap().wait, None);
    assert_eq!(r.judge().0, work(0, 2, 0));
    let late = summary(&r);
    assert!(late.contains(r#""cause":"no-record""#), "{late}");
    assert!(!late.contains("runners"), "{late}");
    assert_eq!(r.judge(), (work(0, 0, 0), 0));
    // It comes after all.
    r.put("k1", 0, 600);
    r.step.at = 601;
    assert_eq!(r.judge().0.signatures, 2);
    assert_eq!(r.outcome(), Outcome::Fail);
    // Later steps learn nothing new, also past the time of the others.
    r.step.at = 1000;
    assert_eq!(r.judge(), (work(0, 0, 0), 0));
}

/// The switch takes the evidence of the old measure, and the new one leaves
/// the same text.
#[test]
fn a_switch_of_measures_writes_equal_evidence_again() {
    let mut r = Repo::new();
    TESTS.iter().for_each(|(_, key)| r.put(key, 1, 10));
    r.step.uncovered = false;
    r.judge();
    let before = r.db.meta("coverage:w:a.ts").unwrap();
    assert!(before.is_some());
    (r.step.crap, r.step.uncovered) = (false, true);
    r.judge();
    assert_eq!(r.db.meta("coverage:w:a.ts").unwrap(), before);
}

/// Many worktrees each hold one: four bytes for each path of each test.
#[test]
fn the_memory_is_small() {
    let (tests, paths) = (200, 100);
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    let sources: Vec<_> = (0..paths).map(|i| format!("src/{i}.ts")).collect();
    let blob = Source::bytes(TEXT.as_bytes(), ObjectFormat::Sha1);
    for path in &sources {
        pass.update(path, Some(blob.clone()), 1);
    }
    pass.run(&db, &Policy::default(), 1, 1, |_| Read::Bytes(TEXT.into()))
        .unwrap();
    let names: Vec<_> = (0..tests)
        .map(|t| (format!("{t}.test.ts"), format!("{t:064}")))
        .collect();
    let record = CoverageRecord {
        sources: (sources.iter())
            .map(|path| CoverageSource {
                path: path.clone(),
                ..source(&blob.blob, 1)
            })
            .collect(),
        unread: vec![],
    };
    for (_, key) in &names {
        db.put_parts(key, 4, &record, 1).unwrap();
    }
    let sources: Vec<_> = sources.iter().map(String::as_str).collect();
    let pairs: Vec<_> = (names.iter())
        .map(|(path, key)| (path.as_str(), key.as_str()))
        .collect();
    let mut step = Step::new("w", 1, 1, 3.);
    load(&mut step, &sources, &pairs);
    let mut memory = Memory::default();
    assert_eq!(step.run_with(&mut memory, &db).unwrap().judged, paths);
    let bytes = memory.bytes();
    assert!(bytes >= 4 * tests * paths, "{bytes}");
    assert!(
        bytes <= 4 * tests * paths + 400 * (tests + paths),
        "{bytes}"
    );
}
