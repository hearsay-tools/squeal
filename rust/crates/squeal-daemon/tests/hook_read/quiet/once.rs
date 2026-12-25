//! 032-685: hooks beside results that land and files that are taken over, against
//! a plain rule. The mark of the first passes swallows no failure and no fix.
use super::first::{Name, tells, votes};
use super::*;
use squeal_engine::outcomes::Check;
use squeal_json::JsString;
use std::collections::BTreeSet;

/// What one session was told to fail, with its print, and whether it passed
/// since. All else it takes for passing.
type Told = BTreeMap<Name, (u8, bool)>;

/// The plain rule: each failure and each fix is told once.
#[derive(Default)]
struct Model {
    /// None for a skip.
    now: BTreeMap<Name, Option<Result<(), u8>>>,
    told: Vec<Told>,
}

impl Model {
    fn failing(&self) -> Told {
        let fails = self.now.iter().filter_map(|(name, now)| match now {
            Some(Err(print)) => Some((name.clone(), (*print, false))),
            _ => None,
        });
        fails.collect()
    }

    fn owed(&self, agent: usize) -> BTreeSet<(Name, bool)> {
        let told = &self.told[agent];
        let mut owed = BTreeSet::new();
        for (name, now) in &self.now {
            let last = told.get(name);
            match now {
                Some(Ok(())) if last.is_some() => owed.insert((name.clone(), true)),
                Some(Err(print)) if last != Some(&(*print, false)) => {
                    owed.insert((name.clone(), false))
                }
                _ => false,
            };
        }
        owed
    }

    /// What a session was told once it has heard all that it is owed.
    fn hears(&self, agent: usize) -> Told {
        let mut told = self.told[agent].clone();
        for (name, now) in &self.now {
            match now {
                Some(Ok(())) => drop(told.remove(name)),
                Some(Err(p)) => drop(told.insert(name.clone(), (*p, false))),
                None => {}
            }
        }
        told
    }
}

const NEW: [&str; 12] = [
    "t0.js", "t1.js", "t2.js", "t3.js", "t4.js", "t5.js", "t6.js", "t7.js", "t8.js", "t9.js",
    "ta.js", "tb.js",
];

struct Store {
    bed: Bed,
    model: Model,
    /// Files of this worktree. The rest of `NEW` is not taken over yet.
    files: Vec<&'static str>,
}

impl Store {
    /// A result of a file, as a run of this worktree or as the first one, with
    /// the step that a run records.
    fn lands(&mut self, r: &mut Random, path: &'static str, mostly: bool) {
        let mut known = bed::known(r);
        self.bed.at += 1;
        known.recorded_at = self.bed.at;
        let mut steps = vec![];
        let passes = mostly && r.below(8) != 0;
        for s in &mut known.states {
            if passes {
                (s.outcome, s.summary, s.fingerprint) = (Outcome::Pass, None, None);
            }
            let case = match &s.check {
                Check::Test(name) => name.to_string(),
                Check::File => String::new(),
            };
            let print = s.fingerprint.as_ref().map(JsString::to_string);
            let now = match s.outcome {
                Outcome::Pass => Some(Ok(())),
                Outcome::Fail => Some(Err(print.as_ref().unwrap().as_bytes()[6])),
                _ => None,
            };
            let name = (path.to_string(), case);
            let from = self.model.now.insert(name.clone(), now);
            let passed = now == Some(Ok(())) || from == Some(Some(Ok(())));
            let kind = match (from.flatten(), now) {
                (Some(Ok(())), Some(Err(_))) => Some(("pass-to-fail", Some("pass"), "fail")),
                (Some(Err(a)), Some(Err(b))) => {
                    (a != b).then_some(("fail-changed", Some("fail"), "fail"))
                }
                (None, Some(Err(_))) => Some(("first-seen-fail", None, "fail")),
                (Some(Err(_)), Some(Ok(()))) => Some(("fail-to-pass", Some("fail"), "pass")),
                _ => None,
            };
            if let Some(kind) = kind {
                steps.push((name.1.clone(), kind, print));
                for told in &mut self.model.told {
                    if let Some(last) = told.get_mut(&name) {
                        last.1 |= passed;
                    }
                }
            }
        }
        self.bed.record(path, known, r.below(4) != 0, false);
        let (wt, at) = (self.bed.r.root.clone(), self.bed.at);
        self.bed.r.write(move |tx| {
            for (case, (kind, from, to), print) in &steps {
                let sql = "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
                    SELECT ?1,id,?4,?5,?6,?7,1,?8 FROM checks WHERE test_path=?2 AND full_name=?3";
                let step = rusqlite::params![wt, path, case, kind, from, to, print, at];
                assert_eq!(tx.execute(sql, step)?, 1);
            }
            Ok(())
        });
    }

    /// Four test files more, with results that are almost all passes.
    fn takes_over(&mut self, r: &mut Random) {
        let first = self.files.len() - FILES.len();
        for path in NEW.iter().skip(first).take(4) {
            let wt = self.bed.r.root.clone();
            self.bed.r.write(move |tx| {
                let sql = "INSERT INTO test_file_keys VALUES(?1,'p',?2,'K',1,NULL)";
                tx.execute(sql, [&wt, *path])
            });
            self.files.push(path);
            self.lands(r, path, true);
        }
    }

    /// The hook before an edit, which only looks at the store (032-634). It asks
    /// the engine beside a failure alone, and it claims nothing: what is owed
    /// stays so, first passes too.
    fn before_an_edit(&mut self, r: &mut Random, count: &mut Count) {
        let agent = r.below(self.model.told.len());
        let owed = self.model.owed(agent);
        let a = &self.bed.agents[agent];
        let (scratch, env) = (&self.bed.r.scratch, &self.bed.r.env);
        let quiet = (self.bed).request(a, |r| r.no_regression(scratch, env, None).unwrap());
        let Some(bundle) = quiet else {
            assert!(owed.iter().any(|(_, fix)| !fix), "a doubt: {owed:?}");
            return;
        };
        let mark = first::mark(&self.bed, agent);
        assert!(bundle.tests.is_none() && bundle.passes.is_none());
        self.bed.settle(agent, bundle);
        assert_eq!(first::mark(&self.bed, agent), mark);
        count.edits += usize::from(!owed.is_empty());
        count.edits_beside_passes += usize::from(mark < first::newest(&self.bed));
    }

    /// Whether the store alone says that all news of an edited hook are fixes.
    /// Then this hook proves and tells them by itself (032-640).
    fn only_fixes(&self, agent: usize) -> bool {
        let (scratch, env) = (&self.bed.r.scratch, &self.bed.r.env);
        let presence = self.bed.presence();
        let asked = self.bed.request(&self.bed.agents[agent], |r| {
            r.quiet(scratch, env, presence, (true, false), None)
        });
        matches!(asked.unwrap(), Asked::Fixes(_))
    }

    /// A tool hook. A result can land between its look and its vote.
    fn hook(&mut self, r: &mut Random, count: &mut Count) {
        let agent = r.below(self.model.told.len());
        let owed = self.model.owed(agent);
        // Not where the last edit is newer than the last hook of the session.
        let fixes = self.only_fixes(agent);
        assert!(!fixes || !owed.is_empty() && owed.iter().all(|(_, fix)| *fix));
        let passes = first::mark(&self.bed, agent) < first::newest(&self.bed);
        count.fixes_beside_passes += usize::from(fixes && passes);
        let lands = (r.below(3) == 0).then(|| r.of(&self.files));
        if let Some(quiet) = self.bed.ask(&self.bed.agents[agent], false, false) {
            assert!(owed.is_empty(), "{owed:?}");
            count.marks += usize::from(quiet.bundle.passes.is_some());
            if let Some(path) = lands {
                self.lands(r, path, false);
            }
            return self.bed.settle(agent, quiet.bundle);
        }
        let (told, prepared) = tells(&self.bed, agent);
        assert_eq!(told, owed);
        let hears = self.model.hears(agent);
        if let Some(path) = lands {
            self.lands(r, path, false);
        }
        if votes(&self.bed, prepared) {
            count.told += told.len();
            self.model.told[agent] = hears;
        } else {
            assert!(lands.is_some());
            count.refused += 1;
        }
    }
}

#[derive(Default, Debug)]
struct Count {
    marks: usize,
    told: usize,
    refused: usize,
    /// Hooks before an edit that are silent beside a failure or a fix to tell.
    edits: usize,
    edits_beside_passes: usize,
    fixes_beside_passes: usize,
}

#[test]
fn each_failure_and_each_fix_is_told_once_beside_first_passes() {
    let mut count = Count::default();
    for seed in 1..=10 {
        let mut r = Random::seeded(seed);
        let mut s = Store {
            bed: Bed::new(),
            model: Model::default(),
            files: FILES.to_vec(),
        };
        s.bed.answers = true;
        s.model.told = vec![Told::new(); 2];
        for step in 0..80 {
            match r.below(11) {
                0..3 => {
                    let (path, mostly) = (r.of(&s.files), r.below(2) == 0);
                    s.lands(&mut r, path, mostly);
                }
                3 => s.takes_over(&mut r),
                // All cases of a file are new ones, and pass.
                4 => {
                    let path = r.of(&s.files);
                    let known = |told: &Told| told.keys().any(|(p, _)| p == path);
                    if !s.model.told.iter().any(known) {
                        let wt = s.bed.r.root.clone();
                        s.bed.r.write(move |tx| {
                            let sql = "DELETE FROM known_states WHERE worktree_id=? AND check_id IN (SELECT id FROM checks WHERE test_path=?)";
                            tx.execute(sql, [&wt, path])
                        });
                        s.model.now.retain(|(p, _), _| p != path);
                        s.lands(&mut r, path, true);
                    }
                }
                5 | 6 => s.before_an_edit(&mut r, &mut count),
                _ => s.hook(&mut r, &mut count),
            }
            if step == 40 {
                s.bed.start("late", true);
                // The rig starts every session at 5.
                let at = s.bed.at;
                s.bed.r.write(move |tx| {
                    let sql = "UPDATE consumer_views SET told_at=? WHERE session_id='late'";
                    tx.execute(sql, [at])
                });
                s.model.told.push(s.model.failing());
            }
        }
        // In the end every session has heard of all, each by one hook.
        for agent in 0..3 {
            let (told, prepared) = tells(&s.bed, agent);
            assert_eq!(told, s.model.owed(agent));
            assert!(votes(&s.bed, prepared));
            assert!(tells(&s.bed, agent).0.is_empty());
            let quiet = s.bed.ask(&s.bed.agents[agent], false, false);
            assert!(quiet.is_none_or(|q| q.bundle.passes.is_none()));
        }
        s.bed.r.writers.close().unwrap();
    }
    assert!(
        count.marks > 20 && count.told > 100 && count.refused > 10,
        "{count:?}"
    );
    assert!(
        count.edits > 20 && count.edits_beside_passes > 20 && count.fixes_beside_passes > 10,
        "{count:?}"
    );
}
