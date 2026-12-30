use super::*;
use crate::settlement;
use squeal_hooks::{
    news::{CheckId, Kind, Validity},
    stop,
};
use squeal_store::repos::TestFileRef;
use std::collections::HashSet;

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

pub(super) enum Scope {
    All,
    /// `recorded`: read beside an engine that did not answer in time.
    Peek {
        recorded: bool,
    },
    /// Read beside an engine that did not answer in time. A recorded pass may
    /// be older than the last edit, so only failures are told (032-545), and
    /// the passes of files that the hook itself has proven (032-607).
    Failures(HashSet<TestFileRef>),
    /// The same read at the end of a turn, where nothing after it says more: the
    /// failures of the files that the hook itself has compared (032-1059).
    Compared(HashSet<TestFileRef>),
    /// The same read, after the engine named each of these files as current:
    /// its failures and its passes (032-715).
    Confirmed(HashSet<TestFileRef>),
    Waiter(stop::Idle, Vec<(J, Option<J>)>),
    /// All but the files that moved since the read. They stay news (032-584).
    Without(HashSet<TestFileRef>),
}
impl Scope {
    /// Nothing of the workspace is proven, and the message says so.
    pub(super) fn unconfirmed(&self) -> bool {
        matches!(
            self,
            Self::Failures(_) | Self::Compared(_) | Self::Peek { recorded: true }
        )
    }
    pub(super) fn capture(
        tx: &Transaction<'_>,
        req: &Request<'_>,
        ext: &External,
        fresh: Option<&Evidence>,
        read: &test_news::Read,
    ) -> Result<Self> {
        let snapshot = read.snapshot(req.roots);
        if snapshot.fresh != fresh.is_some() {
            return Err(Error::InvalidQuery);
        }
        // Of a part, `proof::verify` compares each file and the status the rest.
        if let Some(f) = fresh.filter(|_| read.whole()) {
            let current = snapshot
                .states
                .iter()
                // Setup is current on its own evidence, not a file witness.
                .filter(|s| {
                    s.validity == Validity::Current && !matches!(s.check, CheckId::Setup { .. })
                })
                .count();
            if current
                != f.files
                    .iter()
                    .filter(|f| f.current)
                    .filter_map(|f| f.known.as_ref())
                    .map(|r| r.checks.len())
                    .sum::<usize>()
            {
                return Err(Error::InvalidQuery);
            }
        }
        Ok(match req.event {
            Event::Peek => Self::Peek {
                recorded: ext.unanswered,
            },
            Event::Idle => {
                let idle = req.pin.turn(tx)?.idle.ok_or(Error::InvalidQuery)?;
                let keys = match fresh {
                    Some(f) => f
                        .files
                        .iter()
                        .map(|f| {
                            (
                                squeal_text::js![&f.project, "\0", &f.path],
                                f.verified_key().map(J::from),
                            )
                        })
                        .collect(),
                    None => read
                        .history_keys()
                        .iter()
                        .map(|(file, key)| (file.id().into(), key.as_deref().map(J::from)))
                        .collect(),
                };
                Self::Waiter(settlement::idle(&idle).map_err(invalid)?, keys)
            }
            Event::Tool | Event::Prompt if ext.unanswered => Self::Failures(HashSet::new()),
            Event::Stop if ext.unanswered => Self::Compared(HashSet::new()),
            Event::Tool | Event::Prompt if !read.withheld().is_empty() => {
                Self::Without(read.withheld().clone())
            }
            _ => Self::All,
        })
    }
    pub(super) fn plan<'a>(&self, snapshot: &news::Snapshot<'a>) -> news::Plan<'a> {
        match self {
            Self::All => news::plan(snapshot, None),
            Self::Peek { .. } => news::plan(snapshot, Some(&test_news::regression)),
            Self::Failures(proven) => news::plan(
                snapshot,
                Some(&|e| {
                    e.state.is_some_and(|s| match s.seen.outcome {
                        news::Outcome::Fail => true,
                        news::Outcome::Pass => file(e.check).is_ok_and(|f| proven.contains(&f)),
                        _ => false,
                    })
                }),
            ),
            Self::Compared(files) => news::plan(
                snapshot,
                Some(&|e| {
                    let failed = e
                        .state
                        .is_some_and(|s| s.seen.outcome == news::Outcome::Fail);
                    failed && file(e.check).is_ok_and(|f| files.contains(&f))
                }),
            ),
            Self::Confirmed(files) => news::plan(
                snapshot,
                Some(&|e| told(e) && file(e.check).is_ok_and(|f| files.contains(&f))),
            ),
            Self::Without(moved) => news::plan(
                snapshot,
                Some(&|e| file(e.check).is_ok_and(|f| !moved.contains(&f))),
            ),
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

/// What a read beside a busy engine tells: a failure or a pass.
pub(super) fn told(e: &news::Entry<'_>) -> bool {
    let outcome = e.state.map(|s| s.seen.outcome);
    matches!(outcome, Some(news::Outcome::Fail | news::Outcome::Pass))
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
