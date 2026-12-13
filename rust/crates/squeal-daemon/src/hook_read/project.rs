//! The only decision projection. All inputs are in memory or from this transaction.
use super::*;
use crate::context::Fresh;
use rusqlite::{Error, Result, Transaction};

pub(super) struct Prepared<'a> {
    pub recorded: bool,
    pub request: &'a Request<'a>,
    pub roots: &'a news::TempRoots,
    pub policy: Option<&'a Policy>,
    pub delivery: Option<&'a delivery::Request<'a>>,
}

pub(super) struct Main<'a> {
    pub policy: Option<&'a Policy>,
    pub facts: Option<Facts<'a>>,
    pub status: Status,
    pub draft: Option<delivery::Draft<'a>>,
    pub untold: Vec<news::CheckId>,
    pub check: guard::Check,
}

/// Same decision for an already committed pin and an opening pin. In the
/// latter case there is no immediate guard to transfer, nor a delivery draft.
pub(super) struct Decision<'a> {
    pub pin: &'a Pin,
    pub turn: u64,
    pub harness: Harness,
    pub endpoint: bool,
    pub recorded: bool,
    pub roots: &'a news::TempRoots,
}

impl Decision<'_> {
    pub fn facts<'a>(
        &self,
        tx: &Transaction<'_>,
        policy: &'a Policy,
        external: &External,
        tests: &test_news::Read,
        status: &Status,
        engine: Option<&Evidence>,
    ) -> Result<Facts<'a>> {
        let read = if self.recorded {
            stop_facts::recorded
        } else {
            stop_facts::read
        };
        read(
            tx,
            policy,
            stop_facts::Inputs {
                pin: self.pin,
                turn: self.turn,
                harness: self.harness,
                endpoint: self.endpoint,
                external,
                status,
                tests,
                roots: self.roots,
                engine,
            },
        )
    }
}

impl<'a> Prepared<'a> {
    pub fn read(
        self,
        tx: &Transaction<'_>,
        ext: &External,
        tests: test_news::Read,
        status: Status,
        engine: Option<&Evidence>,
        pair: Option<(test_news::Proof<'_>, &Fresh<'_>)>,
    ) -> Result<Main<'a>> {
        let req = self.request;
        let facts = self
            .policy
            .map(|policy| {
                Decision {
                    pin: req.pin,
                    turn: req.turn,
                    harness: req.harness,
                    endpoint: req.endpoint,
                    recorded: self.recorded,
                    roots: self.roots,
                }
                .facts(tx, policy, ext, &tests, &status, engine)
            })
            .transpose()?;
        let mut untold = Vec::new();
        let (since, check) = if let Some(f) = &facts {
            let snap = tests.snapshot(self.roots);
            for &index in f.untold_indices() {
                untold.push(
                    snap.states
                        .get(index)
                        .ok_or(Error::InvalidQuery)?
                        .check
                        .clone(),
                );
            }
            (
                f.code_bound().cloned(),
                guard::Check::Stop(Box::new(f.guard.clone())),
            )
        } else {
            let bound = stop_facts::code_seen_up_to(tx, req.pin.key())?;
            (
                bound.clone(),
                guard::Check::News(Box::new(tests.guard().clone()), bound),
            )
        };
        let draft = self
            .delivery
            .map(|d| {
                let (proof, fresh) = pair.unzip();
                let recorded = facts.as_ref().and_then(|f| f.recorded.as_ref());
                delivery::from_read(tx, d, ext, proof, fresh, since, Some((tests, recorded)))
            })
            .transpose()?;
        Ok(Main {
            policy: self.policy,
            facts,
            status,
            draft,
            untold,
            check,
        })
    }
}
