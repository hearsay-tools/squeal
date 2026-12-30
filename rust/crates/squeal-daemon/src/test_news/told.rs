//! What a message says of its files, for a proof of just those (032-584). A
//! result, a key or a listing of any other file refuses nothing here.
use super::*;
use crate::hook_read::Moved;
use crate::registration::evidence::File;
use rusqlite::OptionalExtension;
use squeal_engine::outcomes::Check;
use squeal_hooks::news::{Observation, Validity};
use squeal_scheduler::Phase;
use squeal_store::repos::KEY_REVISION;

/// The files that a planned message names, with its checks.
pub(crate) struct Told {
    files: HashMap<TestFileRef, Vec<Claim>>,
}

struct Claim {
    id: i64,
    /// None for one that no run reports, as a failure of the setup.
    check: Option<Check>,
    /// None for a failure whose check is gone.
    seen: Option<Observation>,
    current: bool,
    /// Of a read without the engine: the key that the store counts it at.
    key: Option<String>,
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
            let (_, project, path, _) = identity(e.check);
            let text = |s: &JsString| s.as_str().map(str::to_owned).ok_or(Error::InvalidQuery);
            let member = self.rows.ids.get(&identity(e.check));
            let member = member.ok_or(Error::InvalidQuery)?;
            let class = member.state.and_then(|i| self.rows.stored.get(i));
            let counts = matches!(class, Some(None | Some(RecordedClass::Matched)));
            let key = |s: &news::State| s.evidence.result_key.clone().filter(|_| counts);
            files
                .entry(TestFileRef {
                    project: text(&project)?,
                    path: text(&path)?,
                })
                .or_default()
                .push(Claim {
                    id: member.id,
                    check: match e.check {
                        CheckId::Test { full_name, .. } => Some(Check::Test(full_name.clone())),
                        CheckId::File { .. } => Some(Check::File),
                        CheckId::Setup { .. } => None,
                    },
                    seen: e.state.map(|s| s.seen.clone()),
                    current: e.state.is_some_and(|s| s.validity == Validity::Current),
                    key: e.state.and_then(key),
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

    /// Its files whose results, as read, all count at one key, with that key.
    pub(crate) fn keyed(&self) -> impl Iterator<Item = (&TestFileRef, &str)> {
        self.files.iter().filter_map(|(name, claims)| {
            let key = claims.first()?.key.as_deref()?;
            let all = claims.iter().all(|c| c.key.as_deref() == Some(key));
            all.then_some((name, key))
        })
    }

    /// Whether an answer of the engine names each file as current, at the key
    /// and with the results that the read had. Then they are told as such.
    pub(crate) fn confirmed_by(&mut self, answer: &Evidence) -> bool {
        let keys = self.keyed().collect::<HashMap<_, _>>();
        let all = self.files.iter().all(|(name, claims)| {
            let Some((file, key)) = find(answer, name).zip(keys.get(name)) else {
                return false;
            };
            let Some(run) = &file.known else { return false };
            let same = |claim: &Claim| {
                let rows = run.checks.iter();
                let mut rows = rows.filter(|r| Some(&r.check) == claim.check.as_ref());
                rows.any(|r| {
                    claim.seen.as_ref().is_some_and(|seen| {
                        proof::outcome(r.outcome) == seen.outcome
                            && r.fingerprint == seen.fingerprint
                    })
                })
            };
            file.current
                && !file.grown
                && file.verified_key() == Some(*key)
                && run.key.as_deref() == Some(*key)
                && claims.iter().all(same)
        });
        if all {
            for claim in self.files.values_mut().flatten() {
                claim.current = true;
            }
        }
        all
    }

    /// Its files that the store no longer has as the read had them. Each lookup
    /// is by its own key: the cost is that of the message, not of the store.
    pub(crate) fn replaced(
        &self,
        tx: &Transaction<'_>,
        read: &Evidence,
    ) -> Result<HashSet<TestFileRef>> {
        self.replaced_since(tx, &read.worktree, |file| {
            let listed = find(read, file)?;
            Some((listed.verified_key().map(str::to_owned), read.revision))
        })
    }

    /// `at` is the key and the revision that the store had for a file.
    pub(crate) fn replaced_since(
        &self,
        tx: &Transaction<'_>,
        wt: &str,
        at: impl Fn(&TestFileRef) -> Option<(Option<String>, i64)>,
    ) -> Result<HashSet<TestFileRef>> {
        let mut keys = tx.prepare(&format!(
            "SELECT key,{KEY_REVISION} FROM test_file_keys k
             WHERE worktree_id=?1 AND project=?2 AND path=?3"
        ))?;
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
            let mut same = row == at(file);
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
        && (a.ended || !b.ended)
        && pending(a) == pending(b)
        && a.known.as_ref().map(|r| &r.checks) == b.known.as_ref().map(|r| &r.checks)
}

pub(crate) fn changed() -> Error {
    Moved::sql("told files changed")
}
