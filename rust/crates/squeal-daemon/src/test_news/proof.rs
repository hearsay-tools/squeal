//! The shared results table can be overwritten by a peer. Verify local runs
//! through the result writer's witness, not a row with a similar timestamp.
use super::{
    Budget, Read,
    budget::{CHECKS, FILES},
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
    pub files: &'a [FileProof<'a>],
}

pub struct FileProof<'a> {
    pub project: &'a str,
    pub path: &'a str,
    pub key: &'a str,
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
        f.states.insert(check, i);
        if f.pending {
            s.validity = Validity::Pending;
        }
    }
    for f in files.values() {
        if let Some(k) = &f.known {
            for saved in &k.states {
                let i = *f.states.get(&saved.check).ok_or(Error::InvalidQuery)?;
                let s = &mut read.states[i];
                // Consumer fingerprints have only one TEXT spelling. Refuse an
                // ambiguous comparison; preserve JS units in display fields.
                if s.seen.fingerprint != saved.fingerprint {
                    return Err(Error::InvalidQuery);
                }
                s.summary.clone_from(&saved.summary);
                if let (Some(loc), Some(p)) = (&mut s.evidence.location, &saved.location) {
                    loc.path.clone_from(&p.path);
                }
                s.evidence.result_key.clone_from(&k.key);
            }
        }
    }
    if let Some(p) = proof {
        if p.worktree != wt || p.revision != read.revision || p.files.len() != files.len() {
            return Err(Error::InvalidQuery);
        }
        for live in p.files {
            let f = files
                .remove(&TestFileRef::new(live.project, live.path))
                .ok_or(Error::InvalidQuery)?;
            f.verify(live, &mut read.states, b)?;
        }
    }
    for s in &mut read.states {
        s.validity = s.effective_validity(read.fresh);
    }
    Ok(())
}

impl File {
    fn verify(&self, live: &FileProof<'_>, states: &mut [State], b: &mut Budget) -> Result<()> {
        if live.key.is_empty() || self.key.as_deref() != Some(live.key) {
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
                if run.key != Some(live.key)
                    || s.validity != Validity::Current
                    || check.outcome == Outcome::Unknown
                {
                    return Err(Error::InvalidQuery);
                }
                b.charge(live.key.len())?;
                s.evidence.current_key = Some(live.key.to_owned());
                if s.evidence.current_run.as_deref() != Some(run.run) {
                    s.evidence.current_run = None;
                }
            }
        }
        Ok(())
    }
}
