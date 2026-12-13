use super::*;
use crate::settlement;
use squeal_hooks::{
    news::{CheckId, Kind, Validity},
    stop,
};
use squeal_store::repos::TestFileRef;

fn parts(check: &CheckId) -> (&J, &J) {
    match check {
        CheckId::Test {
            project, test_path, ..
        }
        | CheckId::File { project, test_path }
        | CheckId::Setup { project, test_path } => (project, test_path),
    }
}

pub(super) fn file(check: &CheckId) -> Result<TestFileRef> {
    let (project, path) = parts(check);
    Ok(TestFileRef::new(
        project.as_str().ok_or(Error::InvalidQuery)?,
        path.as_str().ok_or(Error::InvalidQuery)?,
    ))
}

/// Both readers verify against the same SQL rows. Additionally reject a queued
/// or historical test witness paired with a current header, or vice versa.
pub(super) fn paired(proof: Option<&Proof<'_>>, fresh: Option<&Fresh<'_>>) -> Result<()> {
    let (p, f) = match (proof, fresh) {
        (None, None) => return Ok(()),
        (Some(p), Some(f)) if p.files.len() == f.files.len() && p.files.len() <= 2048 => (p, f),
        _ => return Err(Error::InvalidQuery),
    };
    let mut files: HashMap<_, _> = f
        .files
        .iter()
        .map(|v| ((v.file.project.as_str(), v.file.path.as_str()), v))
        .collect();
    for t in p.files {
        let h = files
            .remove(&(t.project, t.path))
            .ok_or(Error::InvalidQuery)?;
        let pending = match t.phase {
            Some(squeal_scheduler::Phase::Queued) => Some(squeal_states::model::Phase::Queued),
            Some(squeal_scheduler::Phase::Running(_)) => Some(squeal_states::model::Phase::Running),
            _ => None,
        };
        if t.current == h.current.is_empty() || pending != h.pending || t.key != h.key {
            return Err(Error::InvalidQuery);
        }
    }
    Ok(())
}

pub(super) enum Scope {
    All,
    Peek,
    Waiter(stop::Idle, Vec<(J, Option<J>)>),
}
impl Scope {
    pub(super) fn capture(
        tx: &Transaction<'_>,
        req: &Request<'_>,
        fresh: Option<&Fresh<'_>>,
        read: &test_news::Read,
    ) -> Result<Self> {
        let snapshot = read.snapshot(req.roots);
        if snapshot.fresh != fresh.is_some() {
            return Err(Error::InvalidQuery);
        }
        if let Some(f) = fresh {
            let current = snapshot
                .states
                .iter()
                .filter(|s| s.validity == Validity::Current)
                .count();
            if current != f.files.iter().map(|f| f.current.len()).sum::<usize>() {
                return Err(Error::InvalidQuery);
            }
        }
        Ok(match req.event {
            Event::Peek => Self::Peek,
            Event::Idle => {
                let idle = req.pin.turn(tx)?.idle.ok_or(Error::InvalidQuery)?;
                let keys = match fresh {
                    Some(f) => f
                        .files
                        .iter()
                        .map(|f| (f.file.id().into(), f.key.map(J::from)))
                        .collect(),
                    None => read
                        .history_keys()
                        .iter()
                        .map(|(file, key)| (file.id().into(), key.as_deref().map(J::from)))
                        .collect(),
                };
                Self::Waiter(settlement::idle(&idle).map_err(invalid)?, keys)
            }
            _ => Self::All,
        })
    }
    pub(super) fn plan<'a>(&self, snapshot: &news::Snapshot<'a>) -> news::Plan<'a> {
        match self {
            Self::All => news::plan(snapshot, None),
            Self::Peek => news::plan(snapshot, Some(&|e| e.kind == Kind::PassToFail)),
            Self::Waiter(idle, keys) => {
                let files = keys
                    .iter()
                    .map(|(id, key)| {
                        (
                            id,
                            stop::File {
                                key: Some(key.as_ref()),
                                ..Default::default()
                            },
                        )
                    })
                    .collect();
                news::plan(
                    snapshot,
                    Some(&|e| {
                        let (project, path) = parts(e.check);
                        let id = squeal_text::js![project, "\0", path];
                        idle.waited_for(
                            &stop::Delta {
                                file: &id,
                                first: e.from.is_none(),
                                retired: e.kind == Kind::FailRetired,
                                observed_at: e.observed_at as u64,
                            },
                            &files,
                        )
                    }),
                )
            }
        }
    }
}

pub(super) fn guard_told(
    tx: &Transaction<'_>,
    req: &Request<'_>,
    d: &mut Delivery,
    warning: Option<&Patch>,
) -> Result<()> {
    let patches = if d.speaks { &mut d.held } else { &mut d.silent };
    let slots = [
        Slot::Liveness,
        Slot::Revision,
        Slot::SlowTier,
        Slot::Groups,
        Slot::CountsOwed,
        Slot::Edits,
        Slot::Late,
    ];
    let live = matches!(req.event, Event::Tool | Event::Prompt | Event::Stop);
    for slot in slots
        .into_iter()
        .chain([Slot::Commit, Slot::Holds].into_iter().filter(|_| live))
        .chain(req.edited.then_some(Slot::Uncovered))
    {
        if !patches
            .iter()
            .chain(warning)
            .any(|p| p.retained().1 == slot)
        {
            patches.push(req.pin.read(tx, slot)?.guard());
        }
    }
    Ok(())
}
