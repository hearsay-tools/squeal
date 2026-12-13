use super::*;
use squeal_states::model::{CheckId, Outcome, Phase};
use std::collections::HashMap;

/// Only for 101's complete, nonquiet, peer-checked observation. Recheck after projection.
pub struct Fresh<'a> {
    pub worktree: &'a str,
    pub revision: i64,
    pub refined: bool,
    pub files: &'a [FileProof<'a>],
}
pub struct FileProof<'a> {
    pub file: &'a repos::TestFileRef,
    pub key: Option<&'a str>,
    pub pending: Option<Phase>,
    pub current: &'a [CheckProof<'a>],
    pub closure: Option<&'a [J]>,
    pub overrunning: bool,
}
pub struct CheckProof<'a> {
    pub check: &'a CheckId,
    pub outcome: Outcome,
    pub fingerprint: Option<&'a str>,
    pub result_key: &'a str,
}
impl Fresh<'_> {
    pub(super) fn check(
        &self,
        tx: &Transaction<'_>,
        id: &str,
        rev: i64,
        keys: &mut [KeyRow],
    ) -> Result<bool> {
        if self.worktree != id
            || self.revision != rev
            || self.files.len() != keys.len()
            || keys.len() > 2048
        {
            return Err(Error::InvalidQuery);
        }
        let mut phase_override = false;
        let mut files: HashMap<_, _> = self.files.iter().map(|f| (f.file, f)).collect();
        let mut expected = HashMap::new();
        for k in keys {
            let f = files.remove(&k.test_file).ok_or(Error::InvalidQuery)?;
            if k.key.as_deref() != f.key
                || (k.pending.is_some() && k.pending != f.pending)
                || (f.pending.is_some() && !f.current.is_empty())
            {
                return Err(Error::InvalidQuery);
            }
            // A live-only pending phase can be hidden by aggregate counts.
            phase_override |= k.pending != f.pending;
            k.pending = f.pending;
            for c in f.current {
                if c.check.test_file() != *f.file
                    || Some(c.result_key) != f.key
                    || c.outcome == Outcome::Unknown
                    || expected.insert(c.check, c).is_some()
                {
                    return Err(Error::InvalidQuery);
                }
            }
        }
        let mut q = tx.prepare(
            "SELECT c.kind,c.project,c.test_path,c.full_name,s.outcome,s.fingerprint
             FROM known_states s LEFT JOIN checks c ON c.id=s.check_id
             WHERE s.worktree_id=? AND s.validity='current'",
        )?;
        let mut rows = q.query([id])?;
        while let Some(r) = rows.next()? {
            let kind =
                states::model::Kind::of(r.get_ref(0)?.as_str()?).ok_or(Error::InvalidQuery)?;
            let check = CheckId {
                kind,
                project: r.get(1)?,
                test_path: r.get(2)?,
                full_name: if kind == states::model::Kind::Test {
                    Some(r.get(3)?)
                } else {
                    None
                },
            };
            let actual = expected.remove(&check).ok_or(Error::InvalidQuery)?;
            if actual.outcome.as_str() != r.get_ref(4)?.as_str()?
                || actual.fingerprint != r.get::<_, Option<String>>(5)?.as_deref()
            {
                return Err(Error::InvalidQuery);
            }
        }
        if !expected.is_empty() {
            return Err(Error::InvalidQuery);
        }
        Ok(phase_override)
    }
}

pub(super) fn historical(states: &mut WorktreeStates) {
    for g in &mut states.groups {
        if g.validity == Validity::Current {
            g.validity = Validity::Stale;
            g.origin = None
        }
    }
    for (_, f) in &mut states.files {
        f.current_at = None;
        f.current_up_to = None;
        for tally in [&mut f.all, &mut f.checks] {
            tally.validity[Validity::Stale.index()] +=
                std::mem::take(&mut tally.validity[Validity::Current.index()]);
        }
    }
    for state in &mut states.notable {
        if state.validity == Validity::Current {
            state.validity = Validity::Stale
        }
    }
}
