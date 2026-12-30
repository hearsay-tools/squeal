//! The shared results table can be overwritten by a peer. Verify local runs
//! through the result writer's witness, not a row with a similar timestamp.
use super::{Budget, Collected, asks::Asks, attribution, budget::CHECKS, identity};
use crate::registration::evidence::{self, Evidence};
use rusqlite::{Error, Result, Transaction};
use squeal_engine::outcomes::{Check, Known, Outcome};
use squeal_hooks::news::{self, CheckId, State, Validity};
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub(super) fn outcome(o: Outcome) -> news::Outcome {
    match o {
        Outcome::Pass => news::Outcome::Pass,
        Outcome::Fail => news::Outcome::Fail,
        Outcome::Skip => news::Outcome::Skip,
        Outcome::Unknown => news::Outcome::Unknown,
    }
}

struct File {
    key: Option<String>,
    pending: bool,
    states: HashMap<Check, usize>,
    known: Option<Arc<Known>>,
}

fn inventory(tx: &Transaction<'_>, wt: &str, b: &mut Budget) -> Result<HashMap<TestFileRef, File>> {
    let mut files = HashMap::new();
    b.inventory(tx, wt, |r, file, known| {
        files.insert(
            file,
            File {
                key: r.get(2)?,
                pending: r.get_ref(3)?.as_str_or_null()?.is_some(),
                states: HashMap::new(),
                known: known.map(Arc::new),
            },
        );
        Ok(())
    })?;
    Ok(files)
}

pub(super) fn verify(
    tx: &Transaction<'_>,
    wt: &str,
    read: &mut Collected,
    b: &mut Budget,
    proof: Option<&Evidence>,
    cached: Option<&super::cache::Base>,
) -> Result<()> {
    if let Some(p) = proof
        && (!p.fresh
            || p.worktree != wt
            || p.revision != read.revision
            || p.growth != Some(crate::inventory::stamp(tx)?))
    {
        return Err(Error::InvalidQuery);
    }
    let mut files = if let Some(base) = cached {
        let mut files = HashMap::with_capacity(base.witnesses.len());
        for row in &base.witnesses {
            row.replay(b, base.revision)?;
            files.insert(
                row.file.clone(),
                File {
                    key: row.key.clone(),
                    pending: row.pending,
                    states: HashMap::new(),
                    known: row.known.clone(),
                },
            );
        }
        files
    } else {
        inventory(tx, wt, b)?
    };
    let mut asks = Asks::new(tx);
    for (i, s) in read.states.iter_mut().enumerate() {
        let (project, path, check) = match &s.check {
            CheckId::Test {
                project,
                test_path,
                full_name,
            } => (project, test_path, Check::Test(full_name.clone())),
            CheckId::File { project, test_path } => (project, test_path, Check::File),
            CheckId::Setup { .. } => {
                // No key: only this worktree's direct observation at this
                // revision can stand for a current setup, never a peer hit.
                if s.evidence.setup_current
                    && let Some(at) = s.observed_at
                {
                    s.evidence.setup_current = at == read.revision;
                    if let Some(claim @ None) = read.stored.get_mut(i) {
                        *claim = Some(if at == read.revision {
                            super::RecordedClass::Matched
                        } else {
                            super::RecordedClass::Stale
                        });
                    }
                } else {
                    s.evidence.setup_current = false;
                }
                continue;
            }
        };
        let name = TestFileRef::new(project.as_str().unwrap(), path.as_str().unwrap());
        let Some(f) = files.get_mut(&name) else {
            if proof.is_some() {
                return Err(Error::InvalidQuery);
            }
            s.validity = s.effective_validity(false);
            continue;
        };
        // A key alone cannot identify the producer of a shared stack.
        // The whole-file witness takes precedence over a key-only lookup.
        if s.seen.outcome == news::Outcome::Fail
            && let Some(k) = &f.known
            && let Some(key) = &k.key
        {
            let id = read.ids[&identity(&s.check)].id;
            s.evidence.frame =
                attribution::witnessed_frame(&mut asks, id, &name, &check, key, &k.run, b)?;
        }
        f.states.insert(check, i);
        if f.pending {
            s.validity = Validity::Pending;
        }
    }
    let mut never = None;
    for (file, f) in &files {
        if f.known.is_none() {
            for &i in f.states.values() {
                read.states[i].evidence.unproved = true;
            }
        }
        if let Some(k) = &f.known {
            let mut producer = None;
            // A result that this worktree took over has a witness of its own
            // here, at this file's key, as a run here has (032-1087). Another
            // worktree's failure counts only after a run here (001-170).
            let passed = k.states.iter().all(|s| s.outcome != Outcome::Fail);
            for saved in &k.states {
                let i = *f.states.get(&saved.check).ok_or(Error::InvalidQuery)?;
                let s = &mut read.states[i];
                // Consumer fingerprints have only one TEXT spelling. Refuse an
                // ambiguous comparison; preserve JS units in display fields.
                if s.seen.fingerprint != saved.fingerprint {
                    return Err(Error::InvalidQuery);
                }
                // The inventory scan verified the run and its complete ordered
                // local state digest. Validity is derived and not in that digest.
                if let Some(claim) = read.stored.get_mut(i)
                    && claim.is_none()
                    && (k.run.worktree == wt || passed)
                    && k.states.len() == f.states.len()
                    && f.states.contains_key(&Check::File)
                    && saved.outcome != Outcome::Unknown
                    && outcome(saved.outcome) == s.seen.outcome
                    && k.key.as_ref().is_some_and(|key| !key.is_empty())
                    && k.key == f.key
                {
                    *claim = Some(super::RecordedClass::Matched);
                }
                if saved.outcome == Outcome::Fail && k.key.is_some() && k.run.worktree == wt {
                    let source = producer.get_or_insert_with(|| {
                        std::sync::Arc::new(super::Producer {
                            run: k.run.clone(),
                            at: k.recorded_at,
                            remote: k.remote.clone(),
                        })
                    });
                    read.producers.insert(i, source.clone());
                }
                if k.key.is_none() && saved.outcome != Outcome::Unknown {
                    if never.is_none() {
                        never = Some(crate::results::unresolved::never(tx, wt)?);
                    }
                    let why = never.as_ref().and_then(|all| all.get(file));
                    let why = why.cloned().unwrap_or_default();
                    b.charge(why.len())?;
                    s.evidence.unsaved = Some(why);
                }
                s.summary.clone_from(&saved.summary);
                if let (Some(loc), Some(p)) = (&mut s.evidence.location, &saved.location) {
                    loc.path.clone_from(&p.path);
                }
                if let Some(key) = &k.key {
                    b.charge(key.len())?;
                }
                s.evidence.result_key.clone_from(&k.key);
            }
        }
    }
    if let Some(p) = proof {
        let whole = cached.is_none_or(|base| base.whole);
        if whole && p.files.len() != files.len() {
            return Err(Error::InvalidQuery);
        }
        for live in &p.files {
            b.charge(live.project.len().saturating_add(live.path.len()))?;
            let f = match files.remove(&TestFileRef::new(&live.project, &live.path)) {
                Some(f) => f,
                None if whole => return Err(Error::InvalidQuery),
                None => continue,
            };
            f.verify(live, &mut read.states, b)?;
            // The old failure of a run that has ended is not told: its result
            // is about to be saved (032-1057).
            let fails = |i: usize| read.states[i].seen.outcome == news::Outcome::Fail;
            let held = |&i: &usize| (live.grown || live.ended && fails(i)) && untold(read, i);
            if f.states.values().any(held) {
                read.withheld
                    .insert(TestFileRef::new(&live.project, &live.path));
            }
        }
        if !files.is_empty() {
            return Err(Error::InvalidQuery);
        }
        hold_fixes(p, read);
    } else {
        // Move only the already charged evidence, not the result witnesses.
        read.history_keys = files.into_iter().map(|(name, f)| (name, f.key)).collect();
    }
    for s in &mut read.states {
        s.validity = s.effective_validity(read.fresh);
    }
    Ok(())
}

/// A fix waits for the run that is open of its file (032-1057). Its failure
/// stays told until then.
fn hold_fixes(p: &Evidence, read: &mut Collected) {
    let again = p.files.iter().filter(|f| f.runs_again());
    let again: HashSet<_> = again.map(|f| (&*f.project, &*f.path)).collect();
    if again.is_empty() {
        return;
    }
    let failed = |v: &&news::View| v.seen.outcome == news::Outcome::Fail;
    for told in read.view.iter().filter(failed) {
        let (_, project, path, _) = identity(&told.check);
        let open = (project.as_str().zip(path.as_str())).is_some_and(|f| again.contains(&f));
        if open
            && let Some(i) = read.ids.get(&identity(&told.check)).and_then(|m| m.state)
            && read.states[i].seen.outcome == news::Outcome::Pass
        {
            read.states[i].evidence.unproved = true;
        }
    }
}

fn untold(read: &Collected, i: usize) -> bool {
    let state = &read.states[i];
    let told = read.view.iter().find(|v| v.check == state.check);
    told.map(|v| &v.seen) != Some(&state.seen)
        && (state.seen.outcome != news::Outcome::Pass
            || told.is_some_and(|v| v.seen.outcome != news::Outcome::Pass))
}

impl File {
    fn verify(&self, live: &evidence::File, states: &mut [State], b: &mut Budget) -> Result<()> {
        if live.verified_key() == Some("") || self.key.as_deref() != live.verified_key() {
            return Err(Error::InvalidQuery);
        }
        let pending = self.pending || matches!(live.phase, Some(Phase::Queued | Phase::Running(_)));
        if live.current && (pending || live.phase != Some(Phase::Settled)) {
            return Err(Error::InvalidQuery);
        }
        let Some(run) = &live.known else {
            if live.current || self.known.is_some() {
                return Err(Error::InvalidQuery);
            }
            return Ok(());
        };
        if run.checks.len() != self.states.len()
            || run.checks.len() > CHECKS
            || !self.states.contains_key(&Check::File)
        {
            return Err(Error::InvalidQuery);
        }
        if let Some(k) = &self.known {
            if k.run.run_id != run.run.run_id
                || k.run.worktree != run.run.worktree
                || k.run.revision != run.run.revision
                || k.key != run.key
            {
                return Err(Error::InvalidQuery);
            }
        } else if live.current {
            return Err(Error::InvalidQuery);
        }
        let mut visited = HashSet::new();
        for check in &run.checks {
            let i = *self.states.get(&check.check).ok_or(Error::InvalidQuery)?;
            let s = &mut states[i];
            if !visited.insert(i) || outcome(check.outcome) != s.seen.outcome {
                return Err(Error::InvalidQuery);
            }
            if pending {
                s.validity = Validity::Pending;
            }
            if live.current {
                let key = live.verified_key().ok_or(Error::InvalidQuery)?;
                if run.key.as_deref() != Some(key)
                    || s.validity != Validity::Current
                    || check.outcome == Outcome::Unknown
                {
                    return Err(Error::InvalidQuery);
                }
                b.charge(key.len())?;
                s.evidence.current_key = Some(key.to_owned());
                if s.evidence.current_run.as_deref() != Some(run.run.run_id.as_str()) {
                    s.evidence.current_run = None;
                }
            }
        }
        Ok(())
    }
}

// A history-only replay. Both cursors use SQLite's binary project/path order.
// Keep only check identities and observations, not the presentation or its
// indexes. Frame rows follow *all* inventory rows in the original digest.
pub(super) fn digest(
    tx: &Transaction<'_>,
    pin: &crate::consumers::Pin,
    base: Option<&super::cache::Base>,
    marked: bool,
) -> Result<[u8; 32]> {
    use super::rows;
    let mut b = Budget::default();
    b.marked = marked;
    let (prior, _, _) = rows::prior(tx, pin, base.and_then(super::cache::Base::part), &mut b)?;
    let mut checks = vec![];
    rows::collect(
        tx,
        pin,
        rows::Target::Guard(&prior, &mut checks),
        base.map(|v| &v.records),
        &mut b,
    )?;
    let mut remaining = checks.as_slice();
    let mut frames = vec![];
    let mut copies = 0usize;
    let mut visit = |file: &TestFileRef, k: Option<&Known>| {
        let Some(k) = k else { return Ok(()) };
        let compare = |s: &rows::Checked<'_>| {
            (&s.check.project, &s.check.test_path).cmp(&(&file.project, &file.path))
        };
        remaining = &remaining[remaining.partition_point(|s| compare(s).is_lt())..];
        let (group, rest) = remaining.split_at(remaining.partition_point(|s| compare(s).is_eq()));
        remaining = rest;
        for saved in &k.states {
            let key = match &saved.check {
                Check::Test(n) => ("test", n.as_str().ok_or(Error::InvalidQuery)?),
                Check::Setup => return Err(Error::InvalidQuery),
                Check::File => ("file", ""),
            };
            let i = group
                .binary_search_by(|s| {
                    (
                        s.check.kind.as_str(),
                        s.check.full_name.as_deref().unwrap_or(""),
                    )
                        .cmp(&key)
                })
                .map_err(|_| Error::InvalidQuery)?;
            if group[i]
                .seen
                .as_ref()
                .ok_or(Error::InvalidQuery)?
                .fingerprint
                != saved.fingerprint
            {
                return Err(Error::InvalidQuery);
            }
        }
        if let Some(key) = &k.key {
            copies = copies.saturating_add(key.len().saturating_mul(k.states.len()));
            let mut failed = group
                .iter()
                .filter(|s| {
                    s.check.kind != squeal_states::model::Kind::Setup
                        && s.seen
                            .as_ref()
                            .is_some_and(|seen| seen.outcome == news::Outcome::Fail)
                })
                .peekable();
            if failed.peek().is_some() {
                frames.push((failed, key.clone(), k.run.clone()));
            }
        }
        Ok(())
    };
    if let Some(base) = base {
        for row in &base.witnesses {
            row.replay(&mut b, base.revision)?;
            visit(&row.file, row.known.as_deref())?;
        }
    } else {
        b.inventory(tx, &pin.key().identity().worktree_id, |row, file, k| {
            row.get_ref(2)?.as_str_or_null()?;
            row.get_ref(3)?.as_str_or_null()?;
            visit(&file, k.as_ref())
        })?;
    }
    let mut asks = Asks::new(tx);
    for (failed, key, run) in frames {
        for s in failed {
            attribution::frame(&mut asks, s.id, &s.check, &key, Some(&run), &mut b)?;
        }
    }
    b.charge(copies)?;
    Ok(b.finish())
}
