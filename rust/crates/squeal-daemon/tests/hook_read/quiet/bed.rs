//! A random store of one worktree with several agents, as an engine and other
//! releases leave it.
use super::*;
use crate::{random::in_place, results};
use rusqlite::params;
use squeal_engine::outcomes::{Check, Known, Outcome, Provenance, State};
use squeal_json::{Value, array, object, to_string};
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;

const REKEYED: &str = "INSERT OR REPLACE INTO meta VALUES('rekeyed.'||?1,?2)";
pub(super) const FILES: [&str; 5] = ["a.js", "b.js", "c.js", "d.js", "e.js"];

pub(super) struct Agent {
    pub pin: super::rig::Pin,
    pub consumer: consumers::Pin,
    /// Its start message had no vote, so a tool call registers it.
    pub owed: bool,
}

pub(super) struct Bed {
    pub r: Rig,
    pub agents: Vec<Agent>,
    pub at: i64,
    pub revision: i64,
    /// Per test file the edit it is owed to, if any, and the last that moved it.
    moved: BTreeMap<&'static str, (Option<i64>, i64)>,
    /// The engine has listed the test files of the newest revision.
    pub listed: bool,
    /// It answers the hook that is asked now.
    pub answers: bool,
    /// A merge holds the runs back.
    pub held: bool,
    pub log: Vec<String>,
}

pub(super) fn known(r: &mut Random) -> Known {
    let run = Provenance {
        worktree: "third".into(),
        run_id: "run".into(),
        revision: 1,
        commit: None,
        dirty: false,
    };
    let states = [
        Check::File,
        Check::Test("case".into()),
        Check::Test("two".into()),
    ];
    let states = states.into_iter().map(|check| {
        let outcome = r.of(&[Outcome::Pass, Outcome::Pass, Outcome::Fail, Outcome::Skip]);
        let fails = outcome == Outcome::Fail;
        State {
            check,
            outcome,
            duration_ms: None,
            summary: fails.then(|| "broken".into()),
            location: None,
            fingerprint: fails.then(|| format!("print {}", r.below(2)).into()),
        }
    });
    Known {
        run,
        recorded_at: 10,
        key: None,
        remote: None,
        states: states.collect(),
    }
}

impl Bed {
    pub fn new() -> Self {
        let r = Rig::new();
        let config = r.env.root().join("squeal.config.json");
        fs::write(config, r#"{"lint":{"enabled":true}}"#).unwrap();
        r.write(|tx| {
            tx.execute_batch(
                "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES('third','/third','/git',0,1);
                 INSERT INTO runs VALUES('run','third',1,'[]',NULL,'logs',1,2,'completed');",
            )
        });
        let mut bed = Self {
            r,
            agents: vec![],
            at: 1000,
            revision: 0,
            moved: BTreeMap::new(),
            listed: false,
            answers: false,
            held: false,
            log: vec![],
        };
        bed.revise("start", &[]);
        bed.list(&mut Random::seeded(1), &FILES);
        for name in ["one", "two"] {
            bed.start(name, true);
        }
        bed
    }

    pub fn start(&mut self, session: &str, delivered: bool) {
        let (pin, consumer) = self.r.start(session, Harness::ClaudeCode, "startup");
        self.r
            .header(&pin, &consumer, Harness::ClaudeCode, delivered);
        let writer = consumer.clone();
        let before = self.revision;
        self.r.write(move |tx| {
            let patch = writer.patch(tx, consumers::Change::MayWrite(before))?;
            consumers::apply(tx, &[patch]).map(drop)
        });
        self.agents.push(Agent {
            pin,
            consumer,
            owed: !delivered,
        });
    }

    /// A revision as the engine records it, before it lists the test files.
    fn revise(&mut self, trigger: &'static str, paths: &[&str]) {
        // This rig models agents editing, not read-only neighbours. Record
        // their tool boundary before recording the corresponding watch event.
        for agent in &self.agents {
            let pin = agent.consumer.clone();
            let before = self.revision;
            self.r.write(move |tx| {
                let patch = pin.patch(tx, consumers::Change::MayWrite(before))?;
                consumers::apply(tx, &[patch]).map(drop)
            });
        }
        self.revision += 1;
        self.listed = false;
        let (wt, n, at) = (self.r.root.clone(), self.revision, self.at);
        let changes = paths.iter().map(|p| object! {"path"=>*p}).collect();
        let changes = to_string(&Value::Array(changes));
        self.r.write(move |tx| {
            let sql = "INSERT INTO revisions VALUES(?,?,?,NULL,0,?,?)";
            tx.execute(sql, params![wt, n, at, trigger, changes])
        });
    }

    /// Lists the test files at the newest revision. Those of `moved` have a new
    /// key and are owed to the edit. The store learns of their run at once or
    /// later than the engine.
    fn list(&mut self, r: &mut Random, moved: &[&'static str]) {
        let (wt, n) = (self.r.root.clone(), self.revision);
        for path in moved {
            let entry = self.moved.entry(path).or_insert((None, n));
            *entry = (Some(entry.0.unwrap_or(n)), n);
        }
        self.listed = true;
        let (moved, rekeyed) = (moved.to_vec(), self.rekeyed());
        let pending = r.of(&[Some("queued"), Some("running"), None]);
        self.r.write(move |tx| {
            let files: Vec<_> = moved.iter().map(|f| TestFileRef::new("p", *f)).collect();
            results::invalidate_files(tx, &wt, &files)?;
            for path in &moved {
                tx.execute(
                    "INSERT INTO test_file_keys VALUES(?1,'p',?2,'K'||?3,?3,?4)
                     ON CONFLICT DO UPDATE SET key=excluded.key,pending=excluded.pending",
                    params![wt, path, n, pending],
                )?;
                tx.execute(
                    "INSERT OR REPLACE INTO test_files VALUES('p',?1,json_array(?1,'src.js'),1,'walk',1,?2)",
                    params![path, wt],
                )?;
            }
            let all = "UPDATE test_file_keys SET revision=?2 WHERE worktree_id=?1";
            tx.execute(all, params![wt, n])?;
            let refined = "INSERT OR REPLACE INTO meta VALUES('refined.'||?1,?2)";
            tx.execute(refined, params![wt, n.to_string()])?;
            tx.execute(REKEYED, [&wt, &rekeyed])
        });
    }

    fn rekeyed(&self) -> String {
        let mut o = squeal_json::Object::new();
        for (path, (from, last)) in &self.moved {
            o.insert(TestFileRef::new("p", *path).id(), array![*from, *last]);
        }
        to_string(&Value::Object(o))
    }

    /// A run ended: its results stand, and the edit is owed nothing of it.
    fn result(&mut self, r: &mut Random, path: &'static str, again: bool) {
        let (known, own) = (known(r), again || r.of(&[true, false]));
        self.record(path, known, own, again);
    }

    /// A run of this worktree, whose one case ended so.
    pub fn runs(&mut self, path: &'static str, outcome: Outcome) {
        let mut known = known(&mut Random::seeded(1));
        known.states.truncate(2);
        for state in &mut known.states {
            state.outcome = outcome;
            state.fingerprint = (outcome == Outcome::Fail).then(|| "print".into());
            state.summary = (outcome == Outcome::Fail).then(|| "broken".into());
        }
        self.at += 1000;
        self.record(path, known, true, false);
    }

    pub fn record(&mut self, path: &'static str, known: Known, own: bool, again: bool) {
        let wt = self.r.root.clone();
        if let Some(owed) = self.moved.get_mut(path) {
            owed.0 = None;
        }
        let rekeyed = self.rekeyed();
        self.r.write(move |tx| {
            let file = TestFileRef::new("p", path);
            let sql = "UPDATE test_file_keys SET pending=NULL WHERE worktree_id=? AND path=? RETURNING key";
            let mut known = known.clone();
            if again && let Some((_, last)) = results::load(tx, &wt)?.into_iter().find(|(f, _)| *f == file) {
                known.states = last.states;
            }
            known.key = Some(tx.query_row(sql, [&wt, path], |row| row.get(0))?);
            let record = || {
                results::reclassify_files(tx, &wt, std::slice::from_ref(&file), &[])?;
                results::dormant::adopt(tx, &wt, &[(file.clone(), known)].into(), 1, 1)
            };
            if own {
                in_place(tx, &wt, record)?;
            } else {
                record()?;
            }
            // As the engine stores it. It is no result of any key.
            let sql = "UPDATE known_states SET validity='unknown' WHERE worktree_id=? AND outcome='unknown'";
            tx.execute(sql, [&wt])?;
            tx.execute(REKEYED, [&wt, &rekeyed])
        });
    }

    fn meta(&self, key: &str, value: Option<Value>) {
        let key = format!("{key}{}", self.r.root);
        let value = value.map(|v| to_string(&v));
        self.r.write(move |tx| {
            tx.execute("DELETE FROM meta WHERE key=?", [&key])?;
            match &value {
                Some(v) => tx.execute("INSERT INTO meta VALUES(?,?)", [&key, v]),
                None => Ok(0),
            }
        });
    }

    /// The checks of a file are gone.
    pub fn forget(&self, path: &'static str) {
        let wt = self.r.root.clone();
        self.r.write(move |tx| {
            let sql = "DELETE FROM known_states WHERE worktree_id=? AND check_id IN (SELECT id FROM checks WHERE test_path=?)";
            tx.execute(sql, [&wt, path])
        });
    }

    pub fn change(&mut self, r: &mut Random) {
        self.at += r.of(&[1, 400, 5_000, 70_000]);
        let what = r.below(30);
        self.log.push(format!("{} {what}", self.at));
        match what {
            0..3 => {
                if self.listed {
                    let path = r.of(&FILES);
                    self.result(r, path, false);
                }
            }
            // All that is owed to an edit ends, as it did before.
            3..6 if self.listed => {
                let owed = self.moved.iter().filter(|(_, (from, _))| from.is_some());
                let owed: Vec<_> = owed.map(|(path, _)| *path).collect();
                for path in owed {
                    self.result(r, path, true);
                }
            }
            // An edit, of code that tests read or of code that none reads. Its
            // test files are listed now or at a later step.
            6..10 => {
                let path = r.of(&["src.js", "other.js", "gone.js", "notes.md"]);
                self.revise("watch", &[path]);
                if !r.of(&[true, false, false]) {
                    self.list(r, if path == "src.js" { &FILES[..2] } else { &[] });
                }
            }
            10 | 11 => {
                if !self.listed {
                    self.list(r, &FILES[1..3]);
                }
            }
            // Another branch: all of it moved.
            12 => {
                self.revise("watch", &["src.js", "a.js", "b.js"]);
                self.list(r, &FILES);
            }
            13 => {
                let path = self.r.env.root().join(r.of(&["other.js", "gone.js"]));
                if fs::remove_file(&path).is_err() {
                    fs::write(&path, "").unwrap();
                }
            }
            14 => {
                let hold =
                    object! {"v"=>1,"since"=>5,"revision"=>1,"count"=>1,"paths"=>array!["x"]};
                self.held = r.of(&[true, false, false]);
                self.meta("merge-hold:", self.held.then_some(hold));
            }
            15 => {
                let commit = format!("abcdef{}", r.below(3));
                let report = object! {"commit"=>&commit,"revision"=>1,"at"=>8,"failed"=>"unknown"};
                let reports = object! {"seen"=>&commit,"reports"=>array![report]};
                self.meta("commit-reports:", Some(reports));
            }
            16 => {
                let widths = object! {"tierSize"=>1,"widths"=>object!{},"firsts"=>array![object!{"revision"=>1,"delayMs"=>300}]};
                self.meta("edit-timings:", r.of(&[true, false]).then_some(widths));
            }
            // A session of a release that wrote no marks.
            17 => self.meta("view-mark:", None),
            // The linter fails or works again.
            18 => {
                let failed = "INSERT OR REPLACE INTO meta VALUES('lint-failed:@wt','config failed'),('lint-failures:@wt','1')";
                let works = "DELETE FROM meta WHERE key IN('lint-failed:@wt','lint-failures:@wt')";
                self.r.sql(StoreKind::Lint, r.of(&[failed, works]));
            }
            // An agent heard last that the daemon was gone.
            19 => {
                let agent = &self.agents[r.below(self.agents.len())];
                let pin = agent.consumer.clone();
                self.r.write(move |tx| {
                    let gone = object! {"state"=>"gone","notes"=>Vec::<Value>::new()};
                    let told = pin.patch(tx, consumers::Change::Liveness(gone))?;
                    consumers::apply(tx, &[told])
                });
            }
            // The cases of a file are new ones, and all pass.
            22 | 23 => {
                if self.listed {
                    let path = r.of(&FILES);
                    self.forget(path);
                    self.runs(path, Outcome::Pass);
                }
            }
            // They are new ones that say nothing.
            24 | 25 => {
                if self.listed {
                    let path = r.of(&FILES);
                    self.forget(path);
                    self.runs(path, Outcome::Skip);
                }
            }
            // A run without an answer.
            26 | 27 => {
                if self.listed {
                    self.runs(r.of(&FILES), Outcome::Unknown);
                }
            }
            // One that passed breaks.
            28 | 29 => {
                if self.listed {
                    let path = r.of(&FILES);
                    self.runs(path, Outcome::Pass);
                    self.runs(path, Outcome::Fail);
                }
            }
            // A session more, or one whose start had no vote.
            _ if self.agents.len() < 6 => {
                let name = format!("s{}", self.agents.len());
                self.start(&name, r.of(&[true, false]));
            }
            _ => {}
        }
    }
}

/// The ordinary read proved a native edit's deadline and close sequence. A
/// silent hook must not reopen the file map, but expiry, a result or a restart
/// must send it back to the full proof. The malformed map detects that read.
#[test]
fn native_progress_skips_the_file_map_only_until_its_proof_changes() {
    let mut bed = Bed::new();
    bed.answers = true;
    bed.revise("watch", &["src.js"]);
    bed.list(&mut Random::seeded(3), &FILES);
    let pin = bed.agents[0].consumer.clone();
    let revision = bed.revision;
    bed.r.write(move |tx| {
        let patches = [
            pin.patch(
                tx,
                consumers::Change::Edits {
                    since: 1,
                    said: true,
                },
            )?,
            pin.patch(
                tx,
                consumers::Change::EditProgress(object! {
                    "engine"=>"native", "revision"=>revision, "closed"=>7, "next"=>2000
                }),
            )?,
        ];
        assert!(consumers::apply(tx, &patches)?);
        Ok(())
    });
    bed.meta("rekeyed.", Some("must not be read".into()));
    let quiet = |at, engine: &str, closed| {
        let external = bed.r.inputs(at, true);
        writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
            external.quiet(
                tx,
                &bed.agents[0].consumer,
                false,
                true,
                Some((engine, closed)),
            )
        })
    };
    assert!(quiet(1999, "native", 7).unwrap().is_ok());
    assert!(quiet(2000, "native", 7).unwrap().is_ok());
    assert!(quiet(2001, "native", 7).is_err());
    assert!(quiet(1999, "restarted", 7).is_err());
    assert!(quiet(1999, "native", 8).is_err());
    let pin = bed.agents[0].consumer.clone();
    bed.r.write(move |tx| {
        let patch = pin.patch(tx, consumers::Change::Late(revision))?;
        assert!(consumers::apply(tx, &[patch])?);
        Ok(())
    });
    assert!(quiet(9000, "native", 7).unwrap().is_ok());
    assert!(quiet(9000, "native", 8).is_err());
    bed.r.writers.close().unwrap();
}

#[test]
fn a_silent_native_edit_caches_no_owed_files_until_work_starts() {
    let mut bed = Bed::new();
    bed.answers = true;
    bed.revise("watch", &["src.js"]);
    bed.list(&mut Random::seeded(3), &FILES);
    bed.meta(
        "rekeyed.",
        Some(object! {"native"=>array![Value::Null,bed.revision]}),
    );
    let read = |busy| {
        let external = bed.r.inputs(bed.at, true);
        writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
            external.quiet(
                tx,
                &bed.agents[0].consumer,
                false,
                busy,
                Some(("native", 7)),
            )
        })
    };
    let quiet = read(false).unwrap().unwrap_or_else(|d| panic!("{d}"));
    let patch = quiet
        .progress
        .expect("cache this quiet edit without consuming its cursor");
    bed.r
        .write(move |tx| consumers::apply(tx, std::slice::from_ref(&patch)));
    bed.meta("rekeyed.", Some("must not be read".into()));
    assert!(read(false).unwrap().is_ok());
    assert!(read(true).is_err());
    // A prior queued line does not let the resting proof survive new work.
    bed.meta(
        "rekeyed.",
        Some(object! {"native"=>array![Value::Null,bed.revision]}),
    );
    let pin = bed.agents[0].consumer.clone();
    bed.r.write(move |tx| {
        let patch = pin.patch(
            tx,
            consumers::Change::Edits {
                since: 1,
                said: true,
            },
        )?;
        consumers::apply(tx, &[patch])
    });
    bed.meta("rekeyed.", Some("must not be read".into()));
    assert!(read(true).is_err());
    bed.r.writers.close().unwrap();
}

/// A silent boundary in an older runtime may have cached the resolved edit
/// without delivering its closure. Even that mark cannot suppress the tool.
#[test]
fn a_completed_progress_proof_cannot_hide_an_owed_caught_up_line() {
    let mut bed = Bed::new();
    bed.answers = true;
    bed.revise("watch", &["src.js"]);
    bed.list(&mut Random::seeded(3), &FILES);
    for path in FILES {
        bed.runs(path, Outcome::Pass);
    }
    let pin = bed.agents[0].consumer.clone();
    let revision = bed.revision;
    bed.r.write(move |tx| {
        let patches = [
            pin.patch(
                tx,
                consumers::Change::Edits {
                    since: 1,
                    said: true,
                },
            )?,
            pin.patch(tx, consumers::Change::Late(revision))?,
            pin.patch(
                tx,
                consumers::Change::EditProgress(object! {
                    "engine"=>"native", "revision"=>revision, "closed"=>7, "next"=>Value::Null
                }),
            )?,
        ];
        assert!(consumers::apply(tx, &patches)?);
        Ok(())
    });
    let external = bed.r.inputs(bed.at, true);
    let quiet = writer::snapshot(&bed.r.scratch, StoreKind::Main, |tx| {
        external.quiet(
            tx,
            &bed.agents[0].consumer,
            false,
            false,
            Some(("native", 7)),
        )
    })
    .unwrap();
    assert!(
        quiet.is_err(),
        "owed caught-up line must reach full delivery"
    );
    bed.r.writers.close().unwrap();
}
