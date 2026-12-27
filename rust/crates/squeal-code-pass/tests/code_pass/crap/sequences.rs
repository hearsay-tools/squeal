//! 032-552. Random sequences on two equal stores with two worktrees each. One
//! judges with the memory of its earlier steps, the other with an empty one.
//! After each step both must hold the same rows in all tables.
use super::*;
use crate::code_pass::store::rows;
use squeal_json::JsString;
use std::{collections::BTreeSet, io::Write as _, sync::Arc};

const SOURCES: usize = 5;
const TESTS: usize = 9;
const WORKTREES: [&str; 2] = ["w", "peer"];

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}
fn source_path(i: usize) -> String {
    format!("src/{i}.ts")
}
/// Two of them share a path, in different projects.
fn test_path(t: usize) -> String {
    format!("test/{}.test.ts", t.min(TESTS - 2))
}
fn project(t: usize) -> &'static str {
    ["app", "lib"][t % 2]
}
fn functions(version: usize) -> usize {
    1 + version % 3
}
fn text(i: usize, version: usize) -> String {
    let body = |f| format!("function f{f}(a){{\n if (a) return {i}\n return a || {version}\n}}\n");
    (0..functions(version)).map(body).collect()
}

#[derive(Clone)]
struct Test {
    walk: Vec<usize>,
    /// Its state beside the key: a waiting or a blocked one.
    other: Option<Condition<'static>>,
    salt: usize,
    runner: usize,
}
struct Tree {
    w: &'static str,
    versions: [usize; SOURCES],
    tests: Vec<Option<Test>>,
    revision: i64,
    threshold: f64,
    crap: bool,
    uncovered: bool,
    children: bool,
    listed: bool,
    reseed: bool,
    exclude: Vec<JsString>,
    passes: [Pass; 2],
    memory: Memory,
}
impl Tree {
    fn blob(&self, i: usize) -> String {
        Source::bytes(text(i, self.versions[i]).as_bytes(), ObjectFormat::Sha1).blob
    }
    /// Equal inputs have an equal key, also in the other worktree.
    fn key(&self, t: usize) -> String {
        let test = self.tests[t].as_ref().unwrap();
        let inputs = test.walk.iter().map(|&i| (i, self.versions[i]));
        format!("k{t} {:?} {}", inputs.collect::<Vec<_>>(), test.salt)
    }
    fn count(&mut self, dbs: &[Store; 2], at: i64) {
        let policy = Policy::default();
        for (pass, db) in self.passes.iter_mut().zip(dbs) {
            for (i, &version) in self.versions.iter().enumerate() {
                let source = Source::bytes(text(i, version).as_bytes(), ObjectFormat::Sha1);
                pass.update(&source_path(i), Some(source), self.revision);
            }
            let read = |path: &str| {
                let i = path[4..5].parse().unwrap();
                Read::Bytes(text(i, self.versions[i]).into_bytes())
            };
            pass.run(db, &policy, self.revision, at, read).unwrap();
        }
    }
    fn judge(&mut self, dbs: &[Store; 2], at: i64, dropped: Option<bool>) -> [StepReport; 2] {
        let mut names = Names::default();
        for i in 0..SOURCES {
            names.set(i, &source_path(i));
        }
        let paths: Vec<_> = (0..TESTS).map(test_path).collect();
        let keys: Vec<_> = (0..TESTS)
            .map(|t| self.tests[t].as_ref().map(|_| self.key(t)))
            .collect();
        let mut step = Step::new(self.w, self.revision, at, self.threshold);
        step.names = names.into();
        step.listed = self.listed;
        step.without_imports = i64::from(!self.listed);
        step.crap = self.crap;
        step.uncovered = self.uncovered;
        step.children = self.children;
        step.reseed = std::mem::take(&mut self.reseed);
        step.exclude = self.exclude.clone();
        for (t, test) in self.tests.iter().enumerate() {
            if let Some(test) = test {
                step.tests.push(Loader {
                    project: project(t),
                    test_path: &paths[t],
                    condition: (test.other)
                        .unwrap_or_else(|| Condition::Ready(keys[t].as_ref().unwrap())),
                    // Some records are no longer waited for as time goes on.
                    until: (t % 2 == 1).then_some(1010 + 40 * t as i64),
                    runner: Some(["vitest", "pytest"][test.runner]),
                    walk: Arc::new(test.walk.clone()),
                });
            }
        }
        // A replaced pass learned something and wrote nothing.
        if let Some(whole) = dropped {
            let tx = dbs[0].connection().unchecked_transaction().unwrap();
            let cursor = step.read(&mut self.memory, &tx).unwrap();
            if whole {
                let plan = cursor.plan(&mut self.memory);
                plan.read(&tx).unwrap().compute().unwrap();
            }
        }
        let kept = step.run_with(&mut self.memory, &dbs[0]).unwrap();
        [kept, step.run(&dbs[1]).unwrap()]
    }
    /// The main store has a result at this key, and so has the code store.
    fn record(&self, dbs: &[Store; 2], rng: &mut Rng, t: usize, at: i64) {
        let test = self.tests[t].as_ref().unwrap();
        let mut record = CoverageRecord::default();
        for &i in &test.walk {
            if rng.one_in(10) {
                record.unread.push(source_path(i));
            } else if !rng.one_in(8) {
                let count = functions(self.versions[i]);
                let hits = rng.below(1 << count);
                let mut covered = vec![0; 2];
                for line in (0..4 * count).filter(|l| hits >> (l / 4) & 1 == 1) {
                    covered[line / 8] |= 1 << (line % 8);
                }
                let span = |f: usize| {
                    let at = 4 * f as i64;
                    [at + 1, 0, at + 4, 0, (hits >> f & 1) as i64]
                };
                record.sources.push(CoverageSource {
                    path: source_path(i),
                    blob: if rng.one_in(12) {
                        "old".into()
                    } else {
                        self.blob(i)
                    },
                    lines: vec![255; 2],
                    covered,
                    functions: (0..count).map(span).collect(),
                });
            }
        }
        let (whole, broken) = (rng.one_in(6), rng.one_in(30));
        for db in dbs {
            let key = self.key(t);
            if broken {
                db.put_coverage(&key, COVERAGE_RECORD_VERSION, b"broken", at)
            } else if whole {
                db.put_coverage(&key, COVERAGE_RECORD_VERSION, &record.encode(), at)
            } else {
                db.put_parts(&key, COVERAGE_RECORD_VERSION, &record, at)
            }
            .unwrap();
        }
    }
}
fn walk(rng: &mut Rng) -> Vec<usize> {
    (0..SOURCES).filter(|_| !rng.one_in(3)).collect()
}
fn sequence(seed: u64, steps: usize, seen: &mut BTreeSet<String>, log: &mut Vec<String>) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let dirs = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let dbs = (dirs.each_ref()).map(|d| Store::create_scratch(d.path()).unwrap());
    let mut trees = WORKTREES.map(|w| Tree {
        w,
        versions: [0; SOURCES],
        tests: vec![None; TESTS],
        revision: 1,
        threshold: 6.,
        crap: true,
        uncovered: true,
        children: false,
        listed: true,
        reseed: false,
        exclude: vec![],
        passes: [(); 2].map(|()| Pass::new(w, ObjectFormat::Sha1)),
        memory: Memory::default(),
    });
    let mut at = 1000;
    for tree in &mut trees {
        tree.count(&dbs, at);
    }
    for step in 0..steps {
        // Two steps can share a millisecond.
        at += rng.below(3) as i64;
        let tree = &mut trees[rng.below(2)];
        for _ in 0..=rng.below(3) {
            let t = rng.below(TESTS);
            match rng.below(20) {
                0..=2 => {
                    tree.versions[rng.below(SOURCES)] = rng.below(5);
                    tree.revision += 1;
                    tree.count(&dbs, at);
                }
                // A batch of the tests that wait.
                3..=9 => {
                    for t in 0..TESTS {
                        if tree.tests[t].is_none() {
                            continue;
                        }
                        let had = dbs[0].stored_at(&tree.key(t), COVERAGE_RECORD_VERSION);
                        if had.unwrap().is_none() && !rng.one_in(4) {
                            tree.record(&dbs, &mut rng, t, at);
                        }
                    }
                }
                // It ran again at the same key.
                10 if tree.tests[t].is_some() => tree.record(&dbs, &mut rng, t, at),
                11 | 12 => {
                    let walk = walk(&mut rng);
                    let salt = rng.below(2);
                    tree.tests[t] = (!rng.one_in(6)).then_some(Test {
                        walk,
                        other: None,
                        salt,
                        runner: rng.below(2),
                    });
                }
                13 | 14 => {
                    if let Some(test) = &mut tree.tests[t] {
                        test.runner = rng.below(2);
                        test.other = match rng.below(12) {
                            0 => Some(Condition::Pending(Pending::Run)),
                            1 => Some(Condition::Pending(Pending::Imports)),
                            2 => Some(Condition::Unknown(Unknown::Skipped)),
                            3 => Some(Condition::Unknown(Unknown::Unkeyed)),
                            4 => Some(Condition::Unknown(Unknown::NoRecord)),
                            5..=7 => test.other,
                            _ => None,
                        };
                    }
                }
                15 => match rng.below(7) {
                    0 | 1 => tree.threshold = [3., 6., 12.][rng.below(3)],
                    2 => tree.crap = !tree.crap,
                    3 => tree.uncovered = !tree.uncovered,
                    4 => tree.children = !tree.children,
                    5 => {
                        tree.crap = !tree.crap;
                        tree.uncovered = !tree.crap;
                    }
                    _ => {
                        let all = [vec![], vec!["src/1.ts".into()], vec!["src/[23].ts".into()]];
                        tree.exclude = all[rng.below(3)].clone();
                    }
                },
                16 => tree.listed = !tree.listed || !rng.one_in(3),
                17 => tree.reseed = true,
                // A prune of records, or of parts that a record still names.
                18 => {
                    let (n, of) = (rng.below(3), 3);
                    let sql = if rng.one_in(3) {
                        "DELETE FROM coverage_parts WHERE id%?2=?1"
                    } else {
                        "DELETE FROM coverage WHERE length(result_key||recorded_at)%?2=?1"
                    };
                    for db in &dbs {
                        db.connection().execute(sql, (n as i64, of)).unwrap();
                    }
                    // A key that comes back ran again, which takes time.
                    at += 100;
                }
                // A restart, or a quiet time.
                19 => tree.memory = Memory::default(),
                _ => (),
            }
        }
        let dropped = rng.one_in(6).then(|| rng.one_in(2));
        let [report, full] = tree.judge(&dbs, at, dropped);
        assert_eq!(report, full, "seed {seed} step {step}");
        let [kept, fresh] = dbs.each_ref().map(|db| rows(db.connection()));
        assert!(kept == fresh, "seed {seed} step {step}: {report:?}");
        seen.insert(format!("judged {}", report.judged > 0));
        seen.insert(format!("transitions {}", report.transitions > 0));
        let summary = dbs[0].meta(&format!("coverage:{}", tree.w)).unwrap();
        for word in WORDS {
            if summary.as_ref().is_some_and(|s| s.contains(word)) {
                seen.insert(word.into());
            }
        }
        let text = format!("{kept:?}");
        let sum = squeal_keys::digest::sha256_hex(&[text.as_bytes()]);
        log.push(format!("{seed} {step} {report:?} {sum}"));
    }
}
const WORDS: [&str; 12] = [
    "\"judged\"",
    "\"imports\"",
    "\"run\"",
    "\"record\"",
    "\"skipped\"",
    "\"unkeyed\"",
    "\"no-record\"",
    "\"unread\"",
    "\"no-loader\"",
    "\"early\"",
    "\"quiet\"",
    "\"exclude\"",
];

/// `SEQUENCES=<n>` for more of them, `SEQUENCES_LOG=<file>` for a digest of
/// each step, to compare with another version of this code.
#[test]
fn a_kept_memory_leaves_the_rows_of_a_full_judgement() {
    let from = std::env::var("SEQUENCES_FROM").map_or(1, |n| n.parse().unwrap());
    let count: u64 = std::env::var("SEQUENCES").map_or(24, |n| n.parse().unwrap());
    let mut seen = BTreeSet::new();
    let mut log = vec![];
    for seed in from..from + count {
        sequence(seed, 60, &mut seen, &mut log);
    }
    assert_eq!(seen.len(), WORDS.len() + 4, "{seen:?}");
    if let Ok(path) = std::env::var("SEQUENCES_LOG") {
        let mut file = std::fs::File::create(path).unwrap();
        writeln!(file, "{}", log.join("\n")).unwrap();
    }
}
