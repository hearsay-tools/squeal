//! 032-577: a read of only the concerned files plans what the whole read
//! plans, over random stores, commits and marks.
use super::*;
use crate::{random::in_place, test_news::concerned};

#[derive(Default)]
struct Count {
    nothing: usize,
    news: usize,
    /// Of `news`, marks alone: with first passes, or only others.
    passes: usize,
    others: usize,
    skips: usize,
    /// News, all of it an UNKNOWN.
    unknown: usize,
    gone: usize,
    /// Nothing by the whole read, and a doubt here.
    doubts: usize,
    unmarked: usize,
    files: usize,
    whole: usize,
    /// Guards of a part that still held after the next commit.
    held: usize,
    refused: usize,
    /// Before an edit: none by the store alone, one, and a doubt for none.
    fixes: usize,
    no_regression: usize,
    regressions: usize,
    unsure: usize,
}

/// A read for a message, and all that it would say, to look at again later.
struct Kept {
    guard: Guard,
    says: String,
}

const STEP: &str =
    "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
     SELECT worktree_id,check_id,?2,?3,?4,?5,1,?6 FROM known_states
     WHERE worktree_id=?1 AND check_id=1+?7%(SELECT max(id) FROM checks)";

impl Bed {
    /// What a daemon writes beside results: steps, marks, and what another
    /// release or a lost vote leaves of them.
    fn aside(&self, r: &mut Random) {
        let pin = self.pins[r.below(self.pins.len())].clone();
        let root = r_of(&pin);
        let (n, at) = (r.below(1000) as i64, r.below(1000) as i64);
        let steps = [
            ("pass-to-fail", "pass", "fail"),
            ("fail-to-pass", "fail", "pass"),
            ("to-unknown", "pass", "unknown"),
        ];
        let step = r.of(&steps);
        let print = format!("print {}", r.below(3));
        let sql = match r.below(20) {
            // The whole message was told, or a hook had nothing to say.
            0..3 => return self.settle(&pin, at, true),
            3..6 => return self.parts(&pin, at),
            6 => return self.settle(&pin, at, false),
            7 | 8 => {
                return self.submit(root, move |tx| {
                    let (kind, from, to) = step;
                    tx.execute(STEP, rusqlite::params![root, kind, from, to, print, at, n])?;
                    Ok(Effect::Unknown)
                });
            }
            // A run of this worktree.
            12..16 => {
                let path = r.of(&FILES);
                let known = known(r, "A");
                return self.submit(root, move |tx| {
                    let file = TestFileRef::new("p", path);
                    let sql = "UPDATE main.test_file_keys SET key='A',pending=NULL WHERE worktree_id=?1 AND path=?2";
                    if tx.execute(sql, [root, path])? != 0 {
                        in_place(tx, root, || {
                            results::reclassify_files(tx, root, std::slice::from_ref(&file), &[])?;
                            results::dormant::adopt(tx, root, &[(file.clone(), known.clone())].into(), 1, 1)
                        })?;
                    }
                    Ok(Effect::Unknown)
                });
            }
            // A result that is not compared with anything any more.
            9 => {
                "UPDATE main.known_states SET outcome='unknown',fingerprint=NULL WHERE worktree_id=?1
                 AND check_id=1+?2%4"
            }
            10 => {
                "UPDATE main.known_states SET outcome='skip',fingerprint=NULL WHERE worktree_id=?1
                 AND check_id=1+?2%4"
            }
            // A run that ended without an answer.
            16..20 => {
                let (path, key) = (r.of(&FILES), r.of(&["A", "B"]));
                let mut known = known(r, key);
                for state in &mut known.states {
                    (state.outcome, state.fingerprint) = (Outcome::Unknown, None);
                }
                return self.submit(root, move |tx| {
                    let file = TestFileRef::new("p", path);
                    results::reclassify_files(tx, root, std::slice::from_ref(&file), &[])?;
                    let sql = "UPDATE main.test_file_keys SET key=?1,pending=NULL WHERE worktree_id=?2 AND path=?3";
                    if tx.execute(sql, [key, root, path])? != 0 {
                        let hits = [(file, known.clone())].into();
                        results::dormant::adopt(tx, root, &hits, 1, 1)?;
                    }
                    Ok(Effect::Unknown)
                });
            }
            // The check itself is gone.
            _ => "DELETE FROM main.known_states WHERE worktree_id=?1 AND check_id=1+?2%4",
        };
        self.submit(root, move |tx| {
            tx.execute(sql, rusqlite::params![root, n])?;
            Ok(Effect::Unknown)
        });
    }

    /// Records what the whole plan marks, or a kept part of it as an idle
    /// waiter does.
    fn settle(&self, pin: &Pin, at: i64, whole: bool) {
        let pin = pin.clone();
        self.submit(r_of(&pin), move |tx| {
            let roots = news::TempRoots::new(&["/tmp"]);
            let (prior, rows) = cache::scan(tx, &pin, None)?;
            let read = Read {
                rest: Default::default(),
                passes: false,
                confirmed: None,
                prior,
                installed: rows.installed,
                guard: rows.guard.clone(),
                rows: std::sync::Arc::new(rows),
                at,
            };
            let fails = |e: &news::Entry<'_>| e.kind == news::Kind::PassToFail;
            let keep: &dyn Fn(&news::Entry<'_>) -> bool = &fails;
            let patch = news::plan(&read.snapshot(&roots), (!whole).then_some(keep)).patch;
            let p = read.prepare(patch)?;
            let done = match p.advance {
                Some(at) => p.view.commit_complete(tx, &p.updates, &[], at)?,
                None => p.view.commit(tx, &p.updates, &[])?,
            };
            assert!(done);
            Ok(Effect::Settlement)
        });
    }

    /// Hooks that have time for one or two files each, until one is silent. They
    /// name or count all that one message of the whole store names, each once.
    fn parts(&self, pin: &Pin, at: i64) {
        let pin = pin.clone();
        self.submit(r_of(&pin), move |tx| {
            let roots = news::TempRoots::new(&["/tmp"]);
            let of = |read: &Read, plan: &news::Plan<'_>| -> Vec<i64> {
                let id = |e: &news::Entry<'_>| read.rows.ids[&identity(e.check)].id;
                plan.entries.iter().map(id).collect()
            };
            let whole = |tx: &Transaction<'_>| -> Result<_> {
                let all = concerned::files(tx, &pin, false)?;
                let Some(all) = all else { return Ok(None) };
                let read = cache::limited(tx, &pin, at, all, None, false)?;
                let plan = news::plan(&read.snapshot(&roots), None);
                // A test that is gone or unknown now is left for a later hook.
                let later = |e: &&news::Entry<'_>| {
                    use news::Kind::{FailRetired, ToUnknown};
                    matches!(e.kind, FailRetired | ToUnknown)
                };
                let later: Vec<_> = plan.entries.iter().filter(later).collect();
                let id = |e: &&news::Entry<'_>| read.rows.ids[&identity(e.check)].id;
                let later: Vec<_> = later.iter().map(id).collect();
                Ok(Some((of(&read, &plan), later)))
            };
            let Some((mut owed, _)) = whole(tx)? else {
                return Ok(Effect::Settlement);
            };
            cache::PART.set(1 + at as usize % 2);
            let mut hooks = 0;
            while let Some((news, later)) = whole(tx)?
                && !news.is_empty()
            {
                let (files, rest) = match concerned::part(tx, &pin, at, true)? {
                    Some(part) => part,
                    None => (
                        concerned::files(tx, &pin, false)?.unwrap(),
                        Default::default(),
                    ),
                };
                let mut read = cache::limited(tx, &pin, at, files, None, false)?;
                let told = |e: &news::Entry<'_>| {
                    let (_, project, path, _) = identity(e.check);
                    let file = TestFileRef::new(project.as_str().unwrap(), path.as_str().unwrap());
                    !rest.files.contains(&file)
                };
                let keep: &dyn Fn(&news::Entry<'_>) -> bool = &told;
                let plan = news::plan(
                    &read.snapshot(&roots),
                    (!rest.files.is_empty()).then_some(keep),
                );
                let mut said = of(&read, &plan);
                said.extend(rest.checks.iter().map(|c| c.0));
                for id in &news {
                    let once = said.iter().filter(|s| *s == id).count();
                    assert!(once == 1 || once == 0 && later.contains(id), "{once} {id}");
                }
                owed.retain(|id| !said.contains(id));
                let patch = plan.patch;
                read.rest = rest;
                let p = read.prepare(patch)?;
                let done = match p.advance {
                    Some(at) => p.view.commit_complete(tx, &p.updates, &[], at)?,
                    None => p.view.commit(tx, &p.updates, &[])?,
                };
                assert!(done);
                hooks += 1;
                assert!(hooks < 20, "{news:?}");
            }
            cache::PART.take();
            assert!(owed.is_empty(), "{owed:?}");
            Ok(Effect::Settlement)
        });
    }

    /// Where the guard of a part holds, all that a message says does too.
    fn keep(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        old: Option<Kept>,
        count: &mut Count,
    ) -> Result<Option<Kept>> {
        let roots = news::TempRoots::new(&["/tmp"]);
        let counts = "SELECT group_concat(n,' ') FROM (SELECT outcome||validity||coalesce(pending_phase,'')||count(*) AS n
            FROM known_states WHERE worktree_id=? GROUP BY outcome,validity,pending_phase)";
        let counts: Option<String> = tx.query_row(counts, [r_of(pin)], |r| r.get(0))?;
        let (prior, rows) = cache::scan(tx, pin, None)?;
        let whole = Read {
            rest: Default::default(),
            passes: false,
            confirmed: None,
            prior,
            installed: rows.installed,
            guard: rows.guard.clone(),
            rows: std::sync::Arc::new(rows),
            at: 2000,
        };
        let mut plan = news::plan(&whole.snapshot(&roots), None);
        plan.patch = by_the_mark(plan.patch, &whole.snapshot(&roots));
        // Births of all worktrees count up the one mark.
        if let Some(advance) = &mut plan.patch.advance {
            advance.mark = 0;
        }
        let says = format!(
            "{counts:?} {:?} {:?} {:?}",
            shown(&plan),
            plan.patch,
            plan.still_failing
        );
        if let Some(old) = old.filter(|old| old.guard.pin == *pin) {
            if old.guard.revalidate(tx)? {
                count.held += 1;
                assert_eq!(old.says, says);
            } else {
                count.refused += 1;
            }
        }
        let guard = cache::told(tx, pin, 2000, None, false)?.guard;
        Ok(Some(Kept { guard, says }))
    }

    fn compare(&self, tx: &Transaction<'_>, pin: &Pin, count: &mut Count) -> Result<()> {
        let roots = news::TempRoots::new(&["/tmp"]);
        let at = 2000;
        let (prior, rows) = cache::scan(tx, pin, None)?;
        let whole = Read {
            rest: Default::default(),
            passes: false,
            confirmed: None,
            prior,
            installed: rows.installed,
            guard: rows.guard.clone(),
            rows: std::sync::Arc::new(rows),
            at,
        };
        let snapshot = whole.snapshot(&roots);
        let mut full = news::plan(&snapshot, None);
        full.patch = by_the_mark(full.patch, &snapshot);
        let silent = full.entries.is_empty() && full.patch == news::Patch::default();
        let owed = concerned::owed(tx, pin, at, &roots)?;
        let nothing = matches!(owed, concerned::Owed::Nothing);
        assert!(!nothing || silent, "{:?}", full.patch);
        let unmarked = concerned::files(tx, pin, true)?.is_none();
        // Without an entry it marks what the whole read marks.
        let marks = !silent && full.entries.is_empty() && !unmarked;
        let unknown = |e: &news::Entry<'_>| e.kind == news::Kind::ToUnknown;
        let unknown = !full.entries.is_empty() && full.entries.iter().all(unknown);
        let found = matches!(owed, concerned::Owed::Unknown);
        assert_eq!(found, unknown && !unmarked);
        count.unknown += usize::from(found);
        if let concerned::Owed::Marks(p) = &owed {
            assert!(marks);
            let patch = &full.patch;
            count.passes += usize::from(patch.advance.is_some());
            count.others += usize::from(patch.advance.is_none());
            count.skips += usize::from(!patch.writes.is_empty());
            count.gone += usize::from(!patch.removals.is_empty());
            let expected = whole_marks(tx, pin, at, &roots)?;
            assert_eq!(updates(tx, p)?, updates(tx, &expected)?);
        } else {
            assert!(!marks);
        }
        let pass = |e: &news::Entry<'_>| {
            let state = e.state;
            state.is_some_and(|s| s.seen.outcome == news::Outcome::Pass)
        };
        let fixes = !full.entries.is_empty() && full.entries.iter().all(pass);
        let said = matches!(owed, concerned::Owed::Fixes);
        assert_eq!(said, fixes && !unmarked, "{:?}", shown(&full));
        count.fixes += usize::from(said);
        let peek = news::plan(&snapshot, Some(&concerned::regression));
        let none = concerned::no_regression(tx, pin, at, &roots)?;
        let quiet = peek.entries.is_empty() && peek.patch == news::Patch::default();
        assert!(!none || quiet, "{:?}", shown(&peek));
        count.no_regression += usize::from(none);
        count.regressions += usize::from(!quiet);
        for changed_only in [true, false] {
            let Some(files) = concerned::files(tx, pin, changed_only)? else {
                count.unmarked += 1;
                assert!(!nothing);
                return Ok(());
            };
            count.files += files.len();
            count.whole += whole.history_keys().len();
            let limited = cache::limited(tx, pin, at, files, None, false)?;
            let limited = limited.snapshot(&roots);
            let mut part = news::plan(&limited, None);
            part.patch = by_the_mark(part.patch, &limited);
            assert_eq!(part.patch, full.patch);
            assert_eq!(shown(&part), shown(&full));
            if !changed_only {
                assert_eq!(part.still_failing, full.still_failing);
            }
        }
        count.nothing += usize::from(nothing);
        count.news += usize::from(!silent);
        count.doubts += usize::from(silent && !nothing);
        count.unsure += usize::from(quiet && !none);
        Ok(())
    }
}

/// A first pass without its run is told by the mark as any other, where the read
/// leaves it out (032-685). The whole read keeps it as UNKNOWN. A failure after
/// either is news.
fn by_the_mark(mut patch: news::Patch, read: &news::Snapshot<'_>) -> news::Patch {
    let pass = |c: &CheckId| {
        let state = read.states.iter().find(|s| s.check == *c);
        state.is_some_and(|s| s.seen.outcome == news::Outcome::Pass)
    };
    let before = patch.writes.len();
    let unknown = |v: &news::View| v.seen.outcome == news::Outcome::Unknown;
    patch.writes.retain(|v| !(unknown(v) && pass(&v.check)));
    if patch.writes.len() < before {
        patch.advance = read.high_mark.map(|mark| Mark { mark, at: read.at });
    }
    patch
}

/// What the whole read marks where it says nothing.
fn whole_marks(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    roots: &news::TempRoots,
) -> Result<Prepared> {
    let (prior, rows) = cache::scan(tx, pin, None)?;
    let read = Read {
        prior,
        installed: rows.installed,
        guard: rows.guard.clone(),
        rows: std::sync::Arc::new(rows),
        rest: Rest::default(),
        passes: false,
        confirmed: None,
        at,
    };
    let snapshot = read.snapshot(roots);
    let patch = by_the_mark(news::plan(&snapshot, None).patch, &snapshot);
    read.prepare(patch)
}

/// Without the passes that lack their run, as `by_the_mark`: a file that is read
/// for another reason stores them as UNKNOWN, and the mark tells the others.
fn updates(tx: &Transaction<'_>, p: &Prepared) -> Result<String> {
    let of = |e: &Entry| (e.outcome, e.fingerprint.clone(), e.told_at);
    let passed = "SELECT EXISTS(SELECT 1 FROM known_states WHERE worktree_id=? AND check_id=? AND outcome='pass')";
    let mut shown = vec![];
    for (id, e) in &p.updates {
        let unknown = e.as_ref().is_some_and(|e| e.outcome == Outcome::Unknown);
        let wt = r_of(p.view.retained().0);
        if unknown && tx.query_row(passed, rusqlite::params![wt, id], |r| r.get(0))? {
            continue;
        }
        shown.push((id, e.as_ref().map(of)));
    }
    Ok(format!("{shown:?} {:?}", p.advance))
}

fn shown(plan: &news::Plan<'_>) -> Vec<String> {
    let show = |e: &news::Entry<'_>| {
        let state = e.state.map(|s| (&s.seen, &s.summary, s.observed_at));
        let of = (e.check, e.kind, e.from, e.observed_at, e.baseline);
        format!("{of:?} {state:?} {:?}", (e.retired_fingerprint, e.validity))
    };
    plan.entries.iter().map(show).collect()
}

#[test]
fn the_concerned_files_plan_as_the_whole_store() {
    let mut count = Count::default();
    for seed in 1..=10u64 {
        let mut r = Random::seeded(seed);
        let mut bed = Bed::new();
        let mut kept: Vec<Option<Kept>> = vec![];
        for step in 0..60 {
            if r.below(3) == 0 {
                bed.commit(&mut r);
            } else {
                bed.aside(&mut r);
            }
            // A session of a release that wrote no marks.
            if seed % 4 == 0 && step % 20 == 0 {
                let sql = "DELETE FROM meta WHERE key GLOB 'view-mark:*'";
                bed.db.execute_batch(sql).unwrap();
            }
            let s = bed.s.clone();
            writer::snapshot(&s, Main, |tx| {
                kept.resize_with(bed.pins.len(), || None);
                for (pin, kept) in bed.pins.iter().zip(&mut kept) {
                    bed.compare(tx, pin, &mut count)?;
                    *kept = bed.keep(tx, pin, kept.take(), &mut count)?;
                }
                Ok(())
            })
            .unwrap();
        }
    }
    let Count {
        nothing,
        news,
        passes,
        others,
        skips,
        unknown,
        gone,
        doubts,
        unmarked,
        files,
        whole,
        held,
        refused,
        fixes,
        no_regression,
        regressions,
        unsure,
    } = count;
    // Each case occurred often enough to mean something.
    assert!(nothing > 300 && news > 300 && passes > 10 && unmarked > 50);
    let marks = (unknown, others, skips, gone);
    assert!(
        unknown > 10 && others > 10 && skips > 10 && gone > 5,
        "{marks:?}"
    );
    println!("held {held} refused {refused}");
    assert!(held > 100 && refused > 100);
    assert_eq!(doubts, 0);
    println!("only fixes {fixes}");
    assert!(fixes > 5);
    println!("no regression {no_regression}, one {regressions}");
    assert!(no_regression > 500 && regressions > 20);
    assert_eq!(unsure, 0);
    assert!(files * 2 < whole);
}

/// A bed starts with one pass, the newest birth of all, that its session was
/// told at the start.
#[test]
fn a_pass_is_news_only_after_the_mark_that_told_it() {
    let bed = Bed::new();
    let pin = &bed.pins[0];
    let ask = || {
        writer::snapshot(&bed.s, Main, |tx| {
            let newest = "SELECT max(id) FROM state_born WHERE worktree_id='w'";
            let newest: i64 = tx.query_row(newest, [], |r| r.get(0))?;
            let roots = news::TempRoots::new(&["/tmp"]);
            let owed = concerned::owed(tx, pin, 5, &roots)?;
            let news = matches!(owed, concerned::Owed::Marks(_));
            assert!(concerned::files(tx, pin, false)?.unwrap().is_empty());
            Ok((newest - pin.told_up_to(tx)?.unwrap(), news))
        })
        .unwrap()
    };
    assert_eq!(ask(), (0, false));
    bed.submit("w", |tx| {
        tx.execute_batch(
            "UPDATE state_born SET id=id+1 WHERE worktree_id='w';
             UPDATE sqlite_sequence SET seq=seq+1 WHERE name='state_born'",
        )?;
        Ok(Effect::Unknown)
    });
    assert_eq!(ask(), (1, true));
}

/// Such a mark, as a replaced store leaves it, would call the next results told
/// that nobody has heard of.
#[test]
fn a_mark_past_the_newest_birth_is_no_mark() {
    let bed = Bed::new();
    let pin = &bed.pins[0];
    let ask = || writer::snapshot(&bed.s, Main, |tx| pin.told_up_to(tx)).unwrap();
    assert!(ask().is_some());
    bed.submit("w", |tx| {
        let sql = "UPDATE sqlite_sequence SET seq=seq-1 WHERE name='state_born'";
        tx.execute(sql, [])?;
        Ok(Effect::Unknown)
    });
    assert_eq!(ask(), None);
}

/// The store also gives every write of a result or a key a new mark, which the
/// guard compares (`states-marker`).
#[test]
fn a_guard_of_a_part_holds_until_what_it_counts_of_the_others_changes() {
    for (sql, holds) in [
        ("INSERT INTO meta VALUES('else','1')", true),
        ("UPDATE main.known_states SET validity='current'", false),
        ("UPDATE main.known_states SET pending_phase='queued'", false),
        ("UPDATE main.test_file_keys SET pending='queued'", false),
        ("UPDATE main.test_file_keys SET key='B'", false),
    ] {
        let bed = Bed::new();
        let pin = &bed.pins[0];
        let guard = writer::snapshot(&bed.s, Main, |tx| {
            assert!(concerned::files(tx, pin, false)?.unwrap().is_empty());
            Ok(cache::told(tx, pin, 2, None, false)?.guard)
        });
        let guard = guard.unwrap();
        bed.submit("w", move |tx| {
            assert_ne!(tx.execute(sql, [])?, 0);
            Ok(Effect::Unknown)
        });
        let now = writer::snapshot(&bed.s, Main, |tx| {
            assert!(!guard.unchanged(tx));
            guard.revalidate(tx)
        });
        assert_eq!(now.unwrap(), holds, "{sql}");
    }
}
