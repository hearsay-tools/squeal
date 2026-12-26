//! 032-552. What one judgement of coverage costs with many test files over the
//! same modules. A measurement, not a limit. Run it alone:
//!
//! cargo test --release -p squeal-code-pass crap::cost -- --ignored --nocapture
use super::*;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const W: &str = "0123456789abcdef";
const FUNCTIONS: usize = 12;

struct Test {
    path: String,
    key: Option<String>,
    walk: Arc<dyn Walk>,
}
struct Repo {
    db: Store,
    blobs: Vec<String>,
    names: Arc<Names>,
    memory: Memory,
    tests: Vec<Test>,
    rev: i64,
    at: i64,
    stored: i64,
    _dir: tempfile::TempDir,
}
fn size(name: &str, default: usize) -> usize {
    std::env::var(name).map_or(default, |v| v.parse().unwrap())
}
fn module(i: usize) -> String {
    format!("src/shared/library/module-{i:04}.ts")
}
fn text(i: usize) -> String {
    (0..FUNCTIONS)
        .map(|f| format!("function f{f}(a){{\n if (a > {i}) {{\n  return 1\n }}\n return 2\n}}\n"))
        .collect()
}
impl Repo {
    fn new(tests: usize, modules: usize) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(dir.path()).unwrap();
        let mut pass = Pass::new(W, ObjectFormat::Sha1);
        let mut texts = std::collections::HashMap::new();
        let mut blobs = vec![];
        for i in 0..modules {
            let source = Source::bytes(text(i).as_bytes(), ObjectFormat::Sha1);
            blobs.push(source.blob.clone());
            pass.update(&module(i), Some(source), 1);
            texts.insert(module(i), text(i));
        }
        let test = |i: usize| format!("tests/feature/suite-{i:04}.test.ts");
        for i in 0..tests {
            let text = format!("// {i}\n");
            let source = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
            pass.update(&test(i), Some(source), 1);
            texts.insert(test(i), text);
        }
        let read = |p: &str| Read::Bytes(texts[p].clone().into_bytes());
        pass.run(&db, &Policy::default(), 1, 1, read).unwrap();
        let mut names = Names::default();
        for i in 0..modules {
            names.set(i, &module(i));
        }
        for i in 0..tests {
            names.set(modules + i, &test(i));
        }
        Self {
            db,
            blobs,
            names: names.into(),
            memory: Memory::default(),
            tests: (0..tests)
                .map(|i| Test {
                    path: test(i),
                    key: None,
                    walk: Arc::new((0..modules).chain([modules + i]).collect::<Vec<_>>()),
                })
                .collect(),
            rev: 1,
            at: 1,
            stored: 0,
            _dir: dir,
        }
    }
    /// A run of these tests: a new key and its record. Each module has a few
    /// different coverages, as the functions that a test calls differ.
    fn ran(&mut self, tests: std::ops::Range<usize>) {
        for t in tests {
            self.stored += 1;
            let sources = (0..self.blobs.len())
                .map(|m| {
                    let hit = |f: usize| (t + m + f).is_multiple_of(5) || f == 0;
                    let lines = FUNCTIONS * 6;
                    let mut covered = vec![0u8; lines.div_ceil(8)];
                    for line in (0..lines).filter(|l| hit(l / 6)) {
                        covered[line / 8] |= 1 << (line % 8);
                    }
                    CoverageSource {
                        path: module(m),
                        blob: self.blobs[m].clone(),
                        lines: vec![255; lines.div_ceil(8)],
                        covered,
                        functions: (0..FUNCTIONS)
                            .map(|f| {
                                let at = 6 * f as i64;
                                [at + 1, 0, at + 6, 0, i64::from(hit(f))]
                            })
                            .collect(),
                    }
                })
                .collect();
            let record = CoverageRecord {
                sources,
                unread: vec![],
            };
            let key = format!("{:064x}", self.stored);
            (self.db)
                .put_parts(&key, COVERAGE_RECORD_VERSION, &record, self.stored)
                .unwrap();
            self.tests[t].key = Some(key);
        }
    }
    fn judge(&mut self, label: &str) {
        self.at += 1;
        let mut times = vec![];
        let mut at = Instant::now();
        let mut lap = |name: &'static str| {
            times.push((name, at.elapsed()));
            at = Instant::now();
        };
        let mut step = Step::new(W, self.rev, self.at, 6.);
        step.names = self.names.clone();
        step.tests = (self.tests.iter())
            .map(|test| Loader {
                project: "app",
                test_path: &test.path,
                condition: (test.key.as_deref())
                    .map_or(Condition::Pending(Pending::Run), Condition::Ready),
                until: None,
                runner: Some("vitest"),
                walk: test.walk.clone(),
            })
            .collect();
        lap("loaders");
        let tx = self.db.connection().unchecked_transaction().unwrap();
        let cursor = step.read(&mut self.memory, &tx).unwrap();
        lap("read keys");
        let plan = cursor.plan(&mut self.memory);
        lap("plan");
        let snapshot = plan.read(&tx).unwrap();
        lap("read parts");
        tx.commit().unwrap();
        let batch = snapshot.compute().unwrap();
        lap("compute");
        let changes = self.db.connection().total_changes();
        for i in 0..batch.stages() {
            let tx = self.db.connection().unchecked_transaction().unwrap();
            batch.stage(&tx, i).unwrap();
            tx.commit().unwrap();
        }
        lap("stage");
        let tx = self.db.connection().unchecked_transaction().unwrap();
        batch.publish(&tx).unwrap();
        tx.commit().unwrap();
        lap("publish");
        for _ in 0..batch.cleanups() {
            let tx = self.db.connection().unchecked_transaction().unwrap();
            batch.cleanup(&tx).unwrap();
            tx.commit().unwrap();
        }
        lap("cleanup");
        let all: Duration = times.iter().map(|t| t.1).sum();
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let parts: Vec<_> = (times.iter())
            .map(|(n, d)| format!("{n} {:.0}", ms(*d)))
            .collect();
        eprintln!(
            "{label:<30} {:>6.0} ms = {}; judged {} rows {}, {:?}, memory {:.1} MB",
            ms(all),
            parts.join(", "),
            batch.report().judged,
            self.db.connection().total_changes() - changes,
            batch.work(),
            self.memory.bytes() as f64 / 1e6,
        );
    }
}

#[test]
#[ignore = "a measurement: run it alone in a release build"]
fn judgements() {
    let tests = size("COST_FILES", 2500);
    let mut repo = Repo::new(tests, size("COST_MODULES", 570));
    repo.judge("no test ran");
    repo.ran(0..4);
    repo.judge("first batch");
    repo.ran(4..tests / 2);
    repo.judge("half ran");
    for i in 0..2 {
        let at = tests / 2 + 4 * i;
        repo.ran(at..at + 4);
        repo.judge("a batch, half still to run");
    }
    repo.ran(tests / 2 + 8..tests);
    repo.judge("all ran");
    repo.judge("nothing changed");
    for i in 0..2 {
        repo.ran(4 * i..4 * i + 4);
        repo.judge("a batch of tests ran again");
    }
    repo.rev += 1;
    repo.ran(8..12);
    repo.judge("a batch after an edit");
}
