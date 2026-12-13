//! The shared results table can be overwritten by a peer. Verify local runs
//! through the result writer's witness, not a row with a similar timestamp.
use super::{
    Budget, Read, attribution,
    budget::{CHECKS, FILES},
    identity,
};
use crate::results;
use rusqlite::{Error, Result, Transaction};
use squeal_engine::outcomes::{Check, Known, Outcome};
use squeal_hooks::news::{self, CheckId, State, Validity};
use squeal_json::{array, to_string};
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::collections::{HashMap, HashSet};

pub struct Proof<'a> {
    pub worktree: &'a str,
    pub revision: i64,
    /// From reconciled engine evidence, never a fallback for a missing cursor.
    pub growth: u64,
    pub files: &'a [FileProof<'a>],
}

pub struct FileProof<'a> {
    pub project: &'a str,
    pub path: &'a str,
    pub key: Option<&'a str>,
    pub current: bool,
    pub phase: Option<Phase>,
    pub known: Option<RunProof<'a>>,
}

pub struct RunProof<'a> {
    pub producer: &'a str,
    pub run: &'a str,
    pub revision: i64,
    pub key: Option<&'a str>,
    pub checks: &'a [CheckProof<'a>],
}

pub struct CheckProof<'a> {
    pub check: &'a Check,
    pub outcome: Outcome,
}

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
    known: Option<Known>,
}

fn inventory(tx: &Transaction<'_>, wt: &str, b: &mut Budget) -> Result<HashMap<TestFileRef, File>> {
    let mut files = HashMap::new();
    let mut q = tx.prepare("SELECT project,path,key,pending,revision FROM test_file_keys WHERE worktree_id=? ORDER BY project,path")?;
    let mut rows = q.query([wt])?;
    let mut witness = tx.prepare("SELECT key,value FROM meta WHERE key=?")?;
    let mut recorded = 0;
    while let Some(r) = rows.next()? {
        if files.len() == FILES {
            return Err(Error::InvalidQuery);
        }
        b.row(r)?;
        let file = TestFileRef::new(r.get_ref(0)?.as_str()?, r.get_ref(1)?.as_str()?);
        let key = format!(
            "dev.results.{}",
            to_string(&array![wt, &file.project, &file.path])
        );
        if let Some(row) = witness.query([key])?.next()? {
            b.row(row)?;
            recorded += 1;
        }
        files.insert(
            file,
            File {
                key: r.get(2)?,
                pending: r.get::<_, Option<String>>(3)?.is_some(),
                states: HashMap::new(),
                known: None,
            },
        );
    }
    let known = results::load(tx, wt)?;
    if known.len() != recorded {
        return Err(Error::InvalidQuery);
    }
    for (name, k) in known {
        let f = files.get_mut(&name).ok_or(Error::InvalidQuery)?;
        f.known = Some(k);
    }
    Ok(files)
}

pub(super) fn verify(
    tx: &Transaction<'_>,
    wt: &str,
    read: &mut Read,
    b: &mut Budget,
    proof: Option<Proof<'_>>,
) -> Result<()> {
    if let Some(p) = &proof
        && (p.worktree != wt
            || p.revision != read.revision
            || p.growth != crate::inventory::stamp(tx)?)
    {
        return Err(Error::InvalidQuery);
    }
    let mut files = inventory(tx, wt, b)?;
    for (i, s) in read.states.iter_mut().enumerate() {
        let (project, path, check) = match &s.check {
            CheckId::Test {
                project,
                test_path,
                full_name,
            } => (project, test_path, Check::Test(full_name.clone())),
            CheckId::File { project, test_path } => (project, test_path, Check::File),
            CheckId::Setup { .. } => {
                s.validity = s.effective_validity(false);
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
        // D5's scratch writer records a whole-file result witness rather
        // than the TS failure-keys map. A shared row may already have been
        // replaced: require that exact producer before using its stack.
        if s.seen.outcome == news::Outcome::Fail
            && let Some(k) = &f.known
            && let Some(key) = &k.key
        {
            let id = read.ids[&identity(&s.check)];
            s.evidence.frame = attribution::witnessed_frame(tx, id, &name, &check, key, &k.run, b)?;
        }
        f.states.insert(check, i);
        if f.pending {
            s.validity = Validity::Pending;
        }
    }
    for f in files.values() {
        if let Some(k) = &f.known {
            let mut producer = None;
            for saved in &k.states {
                let i = *f.states.get(&saved.check).ok_or(Error::InvalidQuery)?;
                let s = &mut read.states[i];
                // Consumer fingerprints have only one TEXT spelling. Refuse an
                // ambiguous comparison; preserve JS units in display fields.
                if s.seen.fingerprint != saved.fingerprint {
                    return Err(Error::InvalidQuery);
                }
                // results::load already verified the run and its complete ordered
                // local state digest. Validity is derived and not in that digest.
                if let Some(claim) = read.stored.get_mut(i)
                    && claim.is_none()
                    && k.run.worktree == wt
                    && k.states.len() == f.states.len()
                    && f.states.contains_key(&Check::File)
                    && saved.outcome != Outcome::Unknown
                    && outcome(saved.outcome) == s.seen.outcome
                    && k.key.as_ref().is_some_and(|key| !key.is_empty())
                    && k.key == f.key
                {
                    *claim = Some(super::RecordedClass::Matched);
                }
                if saved.outcome == Outcome::Fail && k.key.is_some() {
                    let source = producer.get_or_insert_with(|| {
                        std::sync::Arc::new(super::Producer {
                            run: k.run.clone(),
                            at: k.recorded_at,
                            remote: k.remote.clone(),
                        })
                    });
                    read.producers.insert(i, source.clone());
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
        if p.files.len() != files.len() {
            return Err(Error::InvalidQuery);
        }
        for live in p.files {
            b.charge(live.project.len().saturating_add(live.path.len()))?;
            let f = files
                .remove(&TestFileRef::new(live.project, live.path))
                .ok_or(Error::InvalidQuery)?;
            f.verify(live, &mut read.states, b)?;
        }
    } else {
        // Move only the already charged evidence, not the result witnesses.
        read.history_keys = files.into_iter().map(|(name, f)| (name, f.key)).collect();
    }
    for s in &mut read.states {
        s.validity = s.effective_validity(read.fresh);
    }
    Ok(())
}

impl File {
    fn verify(&self, live: &FileProof<'_>, states: &mut [State], b: &mut Budget) -> Result<()> {
        if live.key == Some("") || self.key.as_deref() != live.key {
            return Err(Error::InvalidQuery);
        }
        let pending = self.pending || matches!(live.phase, Some(Phase::Queued | Phase::Running(_)));
        if live.current && (pending || live.phase != Some(Phase::Settled)) {
            return Err(Error::InvalidQuery);
        }
        let Some(run) = &live.known else {
            if live.current || self.known.is_some() || !self.states.is_empty() {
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
            if k.run.run_id != run.run
                || k.run.worktree != run.producer
                || k.run.revision != run.revision
                || k.key.as_deref() != run.key
            {
                return Err(Error::InvalidQuery);
            }
        } else if live.current {
            return Err(Error::InvalidQuery);
        }
        let mut visited = HashSet::new();
        for check in run.checks {
            let i = *self.states.get(check.check).ok_or(Error::InvalidQuery)?;
            let s = &mut states[i];
            if !visited.insert(i) || outcome(check.outcome) != s.seen.outcome {
                return Err(Error::InvalidQuery);
            }
            if pending {
                s.validity = Validity::Pending;
            }
            if live.current {
                let key = live.key.ok_or(Error::InvalidQuery)?;
                if run.key != Some(key)
                    || s.validity != Validity::Current
                    || check.outcome == Outcome::Unknown
                {
                    return Err(Error::InvalidQuery);
                }
                b.charge(key.len())?;
                s.evidence.current_key = Some(key.to_owned());
                if s.evidence.current_run.as_deref() != Some(run.run) {
                    s.evidence.current_run = None;
                }
            }
        }
        Ok(())
    }
}
