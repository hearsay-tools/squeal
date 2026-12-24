//! What a message says of its files, for a proof of just those (032-584). A
//! result, a key or a listing of any other file refuses nothing here.
use super::*;
use crate::hook_read::Moved;
use crate::registration::evidence::File;
use rusqlite::OptionalExtension;
use squeal_engine::outcomes::Check;
use squeal_hooks::news::{Observation, Validity};
use squeal_scheduler::Phase;

/// The files that a planned message names, with its checks.
pub(crate) struct Told {
    files: HashMap<TestFileRef, Vec<Claim>>,
}

struct Claim {
    id: i64,
    /// As the engine names it. None for a setup, which it does not.
    check: Option<Check>,
    /// None for a failure whose check is gone.
    seen: Option<Observation>,
    current: bool,
}

/// What the last look at the disk found.
pub(crate) struct Movement {
    /// Files of the message that it can no longer speak of.
    pub told: HashSet<TestFileRef>,
    /// Nothing else moved either, so what the read says of others holds too.
    pub whole: bool,
}

impl Read {
    pub(crate) fn told(&self, plan: &news::Plan<'_>) -> Result<Told> {
        let mut files = HashMap::<_, Vec<_>>::new();
        for e in &plan.entries {
            let (_, project, path, name) = identity(e.check);
            let text = |s: &JsString| s.as_str().map(str::to_owned).ok_or(Error::InvalidQuery);
            let member = self.rows.ids.get(&identity(e.check));
            files
                .entry(TestFileRef {
                    project: text(&project)?,
                    path: text(&path)?,
                })
                .or_default()
                .push(Claim {
                    id: member.ok_or(Error::InvalidQuery)?.id,
                    check: match e.check {
                        CheckId::Test { .. } => name.map(Check::Test),
                        CheckId::File { .. } => Some(Check::File),
                        CheckId::Setup { .. } => None,
                    },
                    seen: e.state.map(|s| s.seen.clone()),
                    current: e.state.is_some_and(|s| s.validity == Validity::Current),
                });
        }
        Ok(Told { files })
    }
}

impl Told {
    pub(crate) fn names(&self) -> impl Iterator<Item = &TestFileRef> {
        self.files.keys()
    }

    /// None when it is not the same workspace: then nothing of the read holds.
    pub(crate) fn moved(
        &self,
        before: &Evidence,
        after: Evidence,
        edit_launch: bool,
    ) -> Option<Movement> {
        if !after.fresh
            || before.loaded() != after.loaded()
            || before.worktree != after.worktree
            || before.registration != after.registration
            || before.revision != after.revision
            || before.conflict != after.conflict
        {
            return None;
        }
        let told = self
            .files
            .keys()
            .filter(|name| match (find(before, name), find(&after, name)) {
                (None, None) => false,
                (Some(a), Some(b)) => !same(a, b),
                _ => true,
            })
            .cloned()
            .collect();
        let whole = before.holds(after, edit_launch);
        Some(Movement { told, whole })
    }

    /// Its files whose passes, as read, the engine has now compared with the
    /// disk. The caller also asks `replaced`, for the store.
    pub(crate) fn proven(&self, now: &Evidence) -> HashSet<TestFileRef> {
        let holds = |name: &TestFileRef, claims: &[Claim]| {
            let run = find(now, name).filter(|f| f.current);
            let run = run.and_then(|f| f.known.as_ref());
            claims.iter().all(|claim| {
                let mut checks = run.iter().flat_map(|r| &r.checks);
                claim
                    .seen
                    .as_ref()
                    .is_some_and(|s| s.outcome == news::Outcome::Pass)
                    && checks.any(|r| {
                        claim.check.as_ref() == Some(&r.check) && r.outcome == Outcome::Pass
                    })
            })
        };
        let files = self
            .files
            .iter()
            .filter(|(name, claims)| holds(name, claims));
        files.map(|(name, _)| name.clone()).collect()
    }

    /// Its files that the store no longer has as the read had them. Each lookup
    /// is by its own key: the cost is that of the message, not of the store.
    pub(crate) fn replaced(
        &self,
        tx: &Transaction<'_>,
        read: &Evidence,
    ) -> Result<HashSet<TestFileRef>> {
        let wt = &read.worktree;
        let mut keys = tx.prepare(
            "SELECT key,revision FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?",
        )?;
        let mut states = tx.prepare(
            "SELECT outcome,fingerprint,pending_phase IS NULL FROM known_states
             WHERE worktree_id=? AND check_id=?",
        )?;
        let mut replaced = HashSet::new();
        for (file, claims) in &self.files {
            let row = keys
                .query_row([wt, &file.project, &file.path], |r| {
                    Ok((r.get::<_, Option<String>>(0)?, r.get(1)?))
                })
                .optional()?;
            let listed = find(read, file);
            let mut same =
                row == listed.map(|f| (f.verified_key().map(str::to_owned), read.revision));
            for claim in claims {
                let row = states
                    .query_row(rusqlite::params![wt, claim.id], |r| {
                        let seen = Observation {
                            outcome: rows::outcome(r.get_ref(0)?.as_str()?)?,
                            fingerprint: rows::js(r, 1)?,
                        };
                        Ok((seen, r.get::<_, bool>(2)?))
                    })
                    .optional()?;
                let settled = row.as_ref().is_none_or(|(_, settled)| *settled);
                same &= row.map(|(seen, _)| seen) == claim.seen && (settled || !claim.current);
            }
            if !same {
                replaced.insert(file.clone());
            }
        }
        Ok(replaced)
    }
}

/// `files` is in this order.
fn find<'a>(e: &'a Evidence, name: &TestFileRef) -> Option<&'a File> {
    let at = e.files.binary_search_by(|f| {
        (f.project.as_str(), f.path.as_str()).cmp(&(&name.project, &name.path))
    });
    at.ok().map(|i| &e.files[i])
}

/// The key stands for the content, the imports and the environment. Whose run
/// it was, its lane and the text of its import list can change under one key.
fn same(a: &File, b: &File) -> bool {
    let pending = |f: &File| matches!(f.phase, Some(Phase::Queued | Phase::Running(_)));
    a.keyed == b.keyed
        && a.key == b.key
        && a.current == b.current
        && (a.grown || !b.grown)
        && pending(a) == pending(b)
        && a.known.as_ref().map(|r| &r.checks) == b.known.as_ref().map(|r| &r.checks)
}

pub(crate) fn changed() -> Error {
    Moved::sql("told files changed")
}
