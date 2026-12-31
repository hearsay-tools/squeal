//! Random commits of two worktrees, with reads between them and across them:
//! an image must read as the store does, and fetch only what was touched.
use super::*;
use crate::{
    random::Random,
    results,
    service::removal::{Removal, Worktree},
    writer::Effect,
};
use squeal_engine::outcomes::{Check, Known, State};
use squeal_hooks::news::Origin;
use std::collections::{BTreeMap, BTreeSet};

mod concerned;

const THIRD: &str =
    "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('third',?,'/git',0,1)";
const ROOTS: [&str; 2] = ["w", "peer"];
const FILES: [&str; 6] = ["a.js", "b.js", "c.js", "d.js", "new.js", "x.js"];

/// What the next read of a worktree may fetch. `None` is every file.
type Touched = BTreeMap<&'static str, Option<BTreeSet<&'static str>>>;

struct Bed {
    s: Scratch,
    writers: Writers,
    db: Connection,
    pins: Vec<Pin>,
    guards: Vec<Guard>,
    touched: Touched,
    revision: i64,
    /// Also first parts of a listing.
    parts: bool,
    /// Files fetched, and files that whole reads would have.
    fetched: (usize, usize),
    /// The same of files counted.
    counted: (usize, usize),
    kept: usize,
    /// Read inherited results of an ended worktree.
    ended: usize,
    /// Of a third worktree, whose results the two inherited.
    removal: Removal,
    _tmp: tempfile::TempDir,
}

fn known(r: &mut Random, key: &str) -> Known {
    let mut known = witnesses::peer();
    known.run.worktree = "third".into();
    known.recorded_at = r.below(1000) as i64;
    known.key = Some(key.into());
    let cases = ["case", "other", "third"];
    known.states = [Check::File]
        .into_iter()
        .chain((cases[..1 + r.below(3)].iter()).map(|name| Check::Test((*name).into())))
        .map(|check| {
            let fails = r.below(4) == 0;
            State {
                check,
                outcome: if fails { Outcome::Fail } else { Outcome::Pass },
                duration_ms: None,
                summary: fails.then(|| format!("summary {}", r.below(3)).into()),
                location: None,
                fingerprint: fails.then(|| format!("print {}", r.below(3)).into()),
            }
        })
        .collect();
    known
}

impl Bed {
    fn new() -> Self {
        let (tmp, s, writers, mut db, a, b) = fixture();
        let tx = db.transaction().unwrap();
        tx.execute_batch(
            "INSERT INTO runs VALUES ('run','third',1,'[]',NULL,'logs',1,2,'completed');",
        )
        .unwrap();
        let third = Worktree {
            id: "third".into(),
            root: tmp.path().join("third").to_str().unwrap().into(),
        };
        tx.execute(THIRD, [&third.root]).unwrap();
        for (root, file) in ROOTS.iter().flat_map(|r| FILES.map(|f| (r, f))) {
            tx.execute(
                "INSERT OR IGNORE INTO main.test_file_keys VALUES (?,'p',?,'A',1,NULL)",
                [root, &file],
            )
            .unwrap();
        }
        let open = |root, agent| {
            let key = consumers::Key::new(root, "a", agent).unwrap();
            let facts = consumers::Facts::new(1, Harness::OpenCode);
            let origin = squeal_hooks::Origin::InTurn { primed: false };
            consumers::open(&tx, &key, &origin, &facts)
                .unwrap()
                .consumer
        };
        let pins = vec![a, b, open("w", "sub"), open("peer", "main")];
        tx.commit().unwrap();
        Self {
            s,
            writers,
            db,
            pins,
            guards: vec![],
            touched: ROOTS.map(|r| (r, None)).into(),
            revision: 1,
            parts: false,
            fetched: (0, 0),
            counted: (0, 0),
            kept: 0,
            ended: 0,
            removal: Removal::new(third),
            _tmp: tmp,
        }
    }

    fn touch(&mut self, root: &str, files: &[&'static str]) {
        if let Some(touched) = self.touched.get_mut(root).unwrap() {
            touched.extend(files);
        }
    }

    fn forget(&mut self) {
        self.touched = ROOTS.map(|r| (r, None)).into();
    }

    fn submit(
        &self,
        root: &str,
        apply: impl Fn(&Transaction<'_>) -> Result<Effect> + Send + 'static,
    ) {
        let job = Job::journal(root, Priority::Edit, move |tx, _| Ok(((), apply(tx)?)));
        let ticket = self.writers.writer(Main).submit(job).unwrap();
        let done = ticket.wait_until(Instant::now() + Duration::from_secs(5));
        assert!(matches!(done, Completion::Committed(())), "{done:?}");
    }

    /// Its files alone have the new revision.
    fn first_part(&mut self, r: &mut Random) {
        self.revision += 1;
        let (root, path, key) = (r.of(&ROOTS), r.of(&FILES), r.of(&["A", "B"]));
        let revision = self.revision;
        self.submit(root, move |tx| {
            results::settle(tx, root)?;
            let row = "INSERT OR REPLACE INTO main.test_file_keys VALUES (?,'p',?,?,?,NULL)";
            tx.execute(row, rusqlite::params![root, path, key, revision])?;
            let dirty = vec![TestFileRef::new("p", path)];
            results::reclassify_files(tx, root, &[], &dirty)?;
            let inventory = None;
            Ok(Effect::Files { dirty, inventory })
        });
        self.touch(root, &[path]);
    }

    fn commit(&mut self, r: &mut Random) {
        if self.parts && r.below(8) == 0 {
            return self.first_part(r);
        }
        let root = r.of(&ROOTS);
        let path = r.of(&FILES);
        let file = TestFileRef::new("p", path);
        let files = |dirty: &[&str], inventory| Effect::Files {
            dirty: dirty.iter().map(|f| TestFileRef::new("p", *f)).collect(),
            inventory,
        };
        match r.below(19) {
            // A result, also of a renamed or grown test file.
            0..4 => {
                let key = r.of(&["A", "B"]);
                let known = known(r, key);
                self.submit(root, move |tx| {
                    results::settle(tx, root)?;
                    results::reclassify_files(tx, root, std::slice::from_ref(&file), &[])?;
                    let keys = "UPDATE main.test_file_keys SET key=?1,pending=NULL";
                    let one = format!("{keys} WHERE worktree_id=?2 AND path=?3");
                    if tx.execute(&one, [key, root, path])? != 0 {
                        let hits = [(file.clone(), known.clone())].into();
                        assert!(results::dormant::adopt(tx, root, &hits, 1, 1)?.0.is_empty());
                    }
                    // Another worktree reads this row too.
                    let flaky = format!("{{\"{path}\":{}}}", known.recorded_at);
                    tx.execute(
                        "INSERT OR REPLACE INTO meta VALUES ('flaky-checks',?)",
                        [flaky],
                    )?;
                    Ok(files(&[path], None))
                });
                self.touch(root, &[path]);
            }
            4 => {
                self.submit(root, move |tx| {
                    let sql = "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=? AND path=?";
                    tx.execute(sql, [root, path])?;
                    Ok(files(&[path], None))
                });
                self.touch(root, &[path]);
            }
            5 => {
                self.submit(root, move |tx| {
                    results::invalidate_files(tx, root, std::slice::from_ref(&file))?;
                    Ok(files(&[path], None))
                });
                self.touch(root, &[path]);
            }
            // An edit or a branch switch withdraws every key.
            6 => {
                self.submit(root, move |tx| {
                    results::invalidate(tx, root, None)?;
                    Ok(Effect::Worktree)
                });
                self.touched.insert(root, None);
            }
            // An inventory: a new revision, one file gone and one keyed anew.
            7 | 8 => {
                self.revision += 1;
                let (revision, gone, all) = (self.revision, r.of(&FILES), r.below(4) == 0);
                self.submit(root, move |tx| {
                    results::settle(tx, root)?;
                    let delete = "DELETE FROM main.test_file_keys WHERE worktree_id=? AND path=?";
                    tx.execute(delete, [root, gone])?;
                    let list = "INSERT OR REPLACE INTO main.test_file_keys VALUES (?,'p',?,'B',0,NULL)";
                    tx.execute(list, [root, path])?;
                    let number = "INSERT INTO revisions VALUES (?,?,1,NULL,0,'watch','[]')";
                    tx.execute(number, rusqlite::params![root, revision])?;
                    if all {
                        tx.execute(
                            "UPDATE main.test_file_keys SET revision=?2 WHERE worktree_id=?1",
                            rusqlite::params![root, revision],
                        )?;
                    } else {
                        // As it does now: the rows that it changes, and one more.
                        let row = "UPDATE main.test_file_keys SET revision=?3 WHERE worktree_id=?1 AND path=?2";
                        tx.execute(row, rusqlite::params![root, path, revision])?;
                        crate::ledger::listed(tx, root, revision)?;
                    }
                    let gone_file = TestFileRef::new("p", gone);
                    results::reclassify_files(tx, root, &[gone_file], std::slice::from_ref(&file))?;
                    Ok(files(&[path, gone], Some(revision)))
                });
                self.touch(root, &[path, gone]);
            }
            9 => {
                // Alone, or it also takes keys of the other one: all, or of a file.
                let other = if root == "w" { "peer" } else { "w" };
                let (some, all) = (r.below(3) != 0, r.below(2) == 0);
                self.submit(root, move |tx| {
                    squeal_store::withdrawn::end(tx, root)?;
                    tx.execute(
                        "UPDATE main.test_file_keys SET key='A' WHERE worktree_id=?",
                        [root],
                    )?;
                    results::reclassify(tx, root, &[])?;
                    let mut taken = vec![];
                    if some && all {
                        results::invalidate(tx, other, None)?;
                        taken.push((other.into(), None));
                    } else if some {
                        let files = vec![file.clone()];
                        results::invalidate_files(tx, other, &files)?;
                        taken.push((other.into(), Some(files)));
                    }
                    Ok(Effect::Verified.and_taken(taken, None))
                });
                self.touched.insert(root, None);
                if some && all {
                    self.touched.insert(other, None);
                } else if some {
                    self.touch(other, &[path]);
                }
            }
            10 => {
                let (pin, id) = (r.of(&["a", "b"]), 1 + r.below(4) as i64);
                self.submit("w", move |tx| {
                    let told = "INSERT OR REPLACE INTO consumer_views
                        SELECT 'w',?,'main',id,'fail','print 1',2 FROM checks WHERE id=?";
                    tx.execute(told, rusqlite::params![pin, id])?;
                    Ok(Effect::Settlement)
                });
            }
            // Some steps of the end of a worktree. After it, it is there again.
            13 | 14 => {
                for step in 0..1 + r.below(40) {
                    let Some((kind, job)) = self.removal.next(&self.s, || false).unwrap() else {
                        if step == 0 {
                            let worktree = self.removal.worktree.clone();
                            self.db.execute(THIRD, [&worktree.root]).unwrap();
                            self.removal = Removal::new(worktree);
                            self.forget();
                        }
                        break;
                    };
                    let ticket = self.writers.writer(kind).submit(job).unwrap();
                    let done = ticket.wait_until(Instant::now() + Duration::from_secs(5));
                    let Completion::Committed(done) = done else {
                        panic!("{done:?}")
                    };
                    assert!(self.removal.wrote(done));
                }
            }
            // A peer's result of a check that fails here too, and its end by age.
            15 | 16 => {
                let (id, key, at) = (1 + r.below(4) as i64, r.of(&["old", "older"]), r.below(9));
                self.submit("third", move |tx| {
                    let errors = format!(r#"[{{"loadAverage":{at}}}]"#);
                    let text = "INSERT OR REPLACE INTO failure_texts VALUES (?,NULL,?)";
                    tx.execute(text, [key, &errors])?;
                    let result = "INSERT OR REPLACE INTO results VALUES
                        (?1,?2,'fail',1,NULL,NULL,NULL,NULL,?2,'third',1,NULL,0,'run',?3,1)";
                    tx.execute(result, rusqlite::params![id, key, at as i64])?;
                    Ok(files(&[], None))
                });
            }
            17 => {
                let key = r.of(&["old", "older"]);
                self.submit("cleaner", move |tx| {
                    tx.execute("DELETE FROM results WHERE key=?", [key])?;
                    tx.execute("DELETE FROM failure_texts WHERE id=?", [key])?;
                    Ok(Effect::no_result())
                });
            }
            // Not declared, not committed, or not by this writer.
            11 => {
                self.submit("peer", move |tx| {
                    tx.execute(
                        "UPDATE main.test_file_keys SET key='C' WHERE path=?",
                        [path],
                    )?;
                    Ok(Effect::Unknown)
                });
                self.forget();
            }
            12 => {
                let job = Job::new(root, Priority::Edit, |tx| -> Result<()> {
                    tx.execute("DELETE FROM main.known_states", [])?;
                    Err(Error::InvalidQuery)
                });
                let ticket = self.writers.writer(Main).submit(job).unwrap();
                let done = ticket.wait_until(Instant::now() + Duration::from_secs(5));
                assert!(matches!(done, Completion::RolledBack { .. }), "{done:?}");
                self.forget();
            }
            18.. => {
                self.revision += 1;
                let sql = "UPDATE main.known_states SET summary='outside' WHERE worktree_id=?";
                self.db.execute(sql, [root]).unwrap();
                self.db
                    .execute("UPDATE main.test_file_keys SET revision=revision+1", [])
                    .unwrap();
                self.forget();
            }
        }
    }

    /// What the status keeps of a worktree over the commits that spare it.
    fn facts(&mut self, tx: &Transaction<'_>, root: &str) {
        let epoch = writer::epoch(tx).unwrap();
        let store = squeal_store::Snapshot::borrowed(tx, Main);
        let cold = |wt: &str| crate::context::facts(&store, wt).unwrap();
        let text = |(s, keys): &crate::context::Inventory| {
            format!("{:?} {:?} {:?} {keys:?}", s.groups, s.files, s.notable)
        };
        if let Some((wt, kept)) = epoch.context.get() {
            assert_eq!(text(kept), text(&cold(wt)));
            self.kept += 1;
        }
        cache::COUNTED.take();
        let carried = epoch.facts(&store, root).unwrap();
        assert_eq!(text(&carried), text(&cold(root)));
        let files = carried.0.files.len();
        self.counted.0 += cache::COUNTED.take();
        self.counted.1 += files;
        let _ = epoch.context.set((root.into(), carried.into()));
    }

    /// The decode beside the hooks, also one that commits pass.
    fn decode(&mut self, r: &mut Random, overtaken: usize) {
        let pin = self.pins[r.below(self.pins.len())].clone();
        writer::snapshot(&self.s.clone(), Main, |tx| {
            for _ in 0..overtaken {
                self.commit(r);
            }
            cache::decode(tx, pin.key())
        })
        .unwrap();
    }

    /// A read whose snapshot `overtaken` commits pass before it reads.
    fn read(&mut self, r: &mut Random, overtaken: usize) {
        let pin = self.pins[r.below(self.pins.len())].clone();
        let root = r_of(&pin);
        let s = self.s.clone();
        writer::snapshot(&s, Main, |tx| {
            // What overtakes this read is still to be fetched by the next.
            let before = self.touched.insert(root, Some(BTreeSet::new()));
            let before = before.unwrap();
            for _ in 0..overtaken {
                self.commit(r);
            }
            // A read of a newer snapshot may end before this one.
            let newer = overtaken > 0 && r.below(2) == 0;
            if newer {
                writer::snapshot(&s, Main, |tx| read(tx, &pin, 5, None)).unwrap();
                self.touched.insert(root, Some(BTreeSet::new()));
            }
            cache::FETCHED.take();
            let digest = cache::digest(tx, &guard(&pin))?;
            let warm = read(tx, &pin, 5, None)?;
            let fetched = cache::FETCHED.take();
            let (_, cold) = cache::scan(tx, &pin, None)?;
            assert_eq!(digest, cold.guard.digest);
            assert_eq!(proof::digest(tx, &pin, None, false)?, cold.guard.digest);
            self.facts(tx, root);
            same(&warm.rows, &cold);
            let mut origins = cold.states.iter().filter_map(|s| from(&s.evidence.origin));
            self.ended += usize::from(origins.any(|(_, root)| root.is_none()));
            for guard in self.guards.iter().filter(|g| g.pin == pin) {
                assert_eq!(
                    guard.clone().revalidate(tx)?,
                    guard.digest == cold.guard.digest
                );
            }
            self.guards.push(warm.guard().clone());

            let whole = cold.history_keys.len();
            self.fetched.0 += fetched;
            self.fetched.1 += whole;
            // A file that a commit passed in the meantime is fetched as well.
            if let (Some(before), Some(since)) = (before, &self.touched[root])
                && !newer
            {
                let touched = before.union(since).count();
                assert!(fetched <= touched, "{fetched} of {touched}");
            }
            Ok(())
        })
        .unwrap();
    }
}

fn r_of(pin: &Pin) -> &'static str {
    let root = &pin.key().identity().worktree_id;
    ROOTS.into_iter().find(|r| r == root).unwrap()
}

fn from(origin: &Origin) -> Option<(String, Option<String>)> {
    match origin {
        Origin::Inherited { worktree, root, .. } => Some((
            format!("{worktree:?}"),
            root.as_ref().map(|r| format!("{r:?}")),
        )),
        _ => None,
    }
}

fn same(warm: &Collected, cold: &Collected) {
    assert_eq!(warm.guard.digest, cold.guard.digest);
    assert_eq!(warm.view, cold.view);
    assert_eq!(warm.mark, cold.mark);
    assert_eq!(warm.revision, cold.revision);
    assert_eq!(warm.stored, cold.stored);
    let keys = |c: &Collected| c.history_keys.iter().cloned().collect::<HashSet<_>>();
    assert_eq!(keys(warm), keys(cold));
    assert_eq!(warm.states.len(), cold.states.len());
    for (a, b) in warm.states.iter().zip(&cold.states) {
        assert_eq!(
            (&a.check, &a.seen, a.validity),
            (&b.check, &b.seen, b.validity)
        );
        assert_eq!(
            (&a.summary, a.born, a.observed_at),
            (&b.summary, b.born, b.observed_at)
        );
        let (e, f) = (&a.evidence, &b.evidence);
        assert_eq!((e.unproved, &e.result_key), (f.unproved, &f.result_key));
        // It names the folder of another worktree, which can end.
        assert_eq!(from(&e.origin), from(&f.origin));
    }
}

#[test]
fn an_image_reads_as_the_store_after_any_commits() {
    let (mut total, mut counted, mut kept, mut ended) = ((0, 0), (0, 0), 0, 0);
    for seed in 1..=30u64 {
        let mut r = Random::seeded(seed);
        let mut bed = Bed::new();
        bed.parts = true;
        for _ in 0..40 {
            for _ in 0..r.below(3) {
                bed.commit(&mut r);
            }
            if r.below(3) == 0 {
                let overtaken = r.below(3);
                bed.decode(&mut r, overtaken);
            }
            let overtaken = r.below(3).saturating_sub(1);
            bed.read(&mut r, overtaken);
        }
        total.0 += bed.fetched.0;
        total.1 += bed.fetched.1;
        counted.0 += bed.counted.0;
        counted.1 += bed.counted.1;
        kept += bed.kept;
        ended += bed.ended;
    }
    // Every other file or so: many of these commits withdraw a whole worktree.
    assert!(total.0 * 3 < total.1 * 2, "{total:?}");
    // Two of its six files are more than a quarter, and so a whole count.
    assert!(counted.0 * 4 < counted.1 * 3, "{counted:?}");
    assert!(kept > 100, "{kept}");
    assert!(ended > 20, "{ended}");
}

/// Of a whole read. Its digest is not known yet.
fn guard(pin: &Pin) -> Guard {
    Guard::new(pin, false)
}
