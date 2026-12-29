//! Missing main only. Prepare before submission; decide on the actual pin
//! in its opening job, never in a second snapshot after registration.
use super::*;
use crate::{
    consumers::{self, Key, Opened},
    context::{self, Confirmed, Registration},
    hook_presence::{Ensure, History, MainGuard},
    lifecycle::Seed,
};
use rusqlite::{Error, Result as Sql, Transaction};
use std::{cell::OnceCell, sync::Arc};

pub struct FirstRequest<'a> {
    pub key: &'a Key,
    pub harness: Harness,
    pub process: Option<&'a Process>,
    pub command: &'a JsString,
    pub at: i64,
    pub end: Instant,
}

enum Source<'a> {
    Live(&'a Owner<'a>, i64, Opening),
    History(&'a Scratch, &'a WorktreeEnv, &'a History<'a>),
}

pub struct FirstPlan<'a> {
    source: Source<'a>,
    inputs: Inputs,
}

struct Inputs {
    key: Key,
    harness: Harness,
    command: JsString,
    at: i64,
    end: Instant,
    external: External,
    presentation: Presentation,
    policy: Policy,
}

impl FirstRequest<'_> {
    pub fn fresh<'a>(
        &self,
        owner: &'a Owner<'a>,
        sample: impl FnOnce() -> io::Result<Presence>,
    ) -> io::Result<FirstPlan<'a>> {
        #[cfg(test)]
        if let Some(run) = super::BEFORE_FRESH.take() {
            run();
        }
        let cut = owner.fresh(self.end)?;
        let presence = sample()?;
        let started = live_start(&presence)?;
        let mut external = owner.external(self.at, self.process, presence, self.end)?;
        external.retain_previous(cut.evidence().loaded())?;
        Ok(FirstPlan {
            source: Source::Live(owner, started, cut.opening(&external)?),
            inputs: self.prepare(owner.environment(), external)?,
        })
    }

    /// Only for a known history owner of this same root. Never a Fresh fallback.
    pub fn recorded_stop<'a>(
        &self,
        scratch: &'a Scratch,
        env: &'a WorktreeEnv,
        history: &'a History<'a>,
        ensured: Ensure,
    ) -> io::Result<FirstPlan<'a>> {
        let presence = history.after(self.at, ensured, false)?;
        let external = External::acquire(
            scratch,
            env,
            self.at,
            self.process,
            presence,
            VtPattern::Node24_21,
            self.end,
        )?;
        Ok(FirstPlan {
            source: Source::History(scratch, env, history),
            inputs: self.prepare(env, external)?,
        })
    }

    fn prepare(&self, env: &WorktreeEnv, external: External) -> io::Result<Inputs> {
        let identity = self.key.identity();
        if identity.worktree_id != external.worktree()
            || identity.agent_id != "main"
            || self.command.as_str().is_none()
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let sides =
            hook_registration::sides(external.policy()).map_err(|_| io::ErrorKind::InvalidData)?;
        Ok(Inputs {
            policy: Policy::read(env, &external, &sides).map_err(io::Error::other)?,
            presentation: Presentation::new(env)?,
            external,
            key: self.key.clone(),
            harness: self.harness,
            command: self.command.clone(),
            at: self.at,
            end: self.end,
        })
    }
}

fn live_start(p: &Presence) -> io::Result<i64> {
    p.started
        .filter(|_| {
            p.scanned
                && p.header.is_alive()
                && p.header.stopping().is_none()
                && p.edit_down.is_none()
        })
        .ok_or_else(|| match p.looking() {
            true => io::Error::other(Moved("the engine looks at an edit")),
            false => io::ErrorKind::InvalidData.into(),
        })
}

impl FirstPlan<'_> {
    pub fn external(&self) -> &External {
        &self.inputs.external
    }
    pub fn policy(&self) -> &Policy {
        &self.inputs.policy
    }

    /// Last operation outside SQL after side preparation. Only Live calls
    /// `sample`; history rechecks its original owner and presence directly.
    pub fn recheck(
        self,
        now: i64,
        sample: impl FnOnce() -> io::Result<Presence>,
    ) -> io::Result<FirstStop> {
        if now < self.inputs.at || Instant::now() >= self.inputs.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let proof = match self.source {
            Source::Live(owner, start, opening) => {
                opening.confirm(owner)?;
                if live_start(&sample()?)? != start {
                    return Err(io::Error::other("engine start changed"));
                }
                Proof::Fresh(opening)
            }
            Source::History(scratch, env, history) => {
                scratch.validate_root(env.root())?;
                check_policy(env.root(), self.inputs.external.policy())?;
                history.recheck(now)?;
                Proof::Recorded(history.main_guard()?)
            }
        };
        #[cfg(test)]
        if let Some(run) = super::BEFORE_OPENING.take() {
            run();
        }
        if Instant::now() >= self.inputs.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(FirstStop {
            inputs: self.inputs,
            proof,
            origin: Arc::new(()),
        })
    }
}

enum Proof {
    Fresh(Opening),
    Recorded(MainGuard),
}

/// Move this into the guarded registration writer, under the original
/// absence fence. Do not use the ordinary open path or publish before commit.
pub struct FirstStop {
    inputs: Inputs,
    proof: Proof,
    origin: Arc<()>,
}

pub struct FirstSeed {
    origin: Arc<()>,
    seed: context::Seed,
    capture: OnceCell<(Pin, Registration)>,
}

impl Seed for FirstStop {
    type Data = FirstSeed;

    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(consumers::Facts, FirstSeed)> {
        let i = &self.inputs;
        if Instant::now() >= i.end || key != &i.key || key.resolve(tx)?.is_some() {
            return Err(Error::InvalidQuery);
        }
        if let Proof::Recorded(guard) = &self.proof
            && !guard.revalidate(tx)?
        {
            return Err(Error::InvalidQuery);
        }
        let (facts, seed) = i.external.read(tx, key, i.harness)?;
        Ok((
            facts,
            FirstSeed {
                origin: self.origin.clone(),
                seed,
                capture: OnceCell::new(),
            },
        ))
    }

    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &FirstSeed) -> Sql<()> {
        let pin = &opened.consumer;
        if !Arc::ptr_eq(&self.origin, &data.origin)
            || pin.key() != &self.inputs.key
            || pin.registered_at() != self.inputs.at
            || pin.harness(tx)? != self.inputs.harness
        {
            return Err(Error::InvalidQuery);
        }
        let seed = data.seed.capture_at_stop(tx, opened)?;
        data.capture
            .set((pin.clone(), seed))
            .map_err(|_| Error::InvalidQuery)
    }
}

/// Attach the planned side evidence to `facts` before deciding. `confirmed`
/// is the only permission to present the original registration as live.
pub struct FirstDecision<'a> {
    pub facts: Facts<'a>,
    pub policy: &'a Policy,
    pub status: Status,
    pub external: &'a External,
    pub display: Display<'a>,
    pub registration: &'a Registration,
    pub confirmed: Option<Confirmed<'a>>,
}

impl FirstStop {
    pub fn decide<T>(
        &self,
        tx: &Transaction<'_>,
        opened: &Opened,
        data: &FirstSeed,
        decide: impl FnOnce(FirstDecision<'_>) -> Sql<T>,
    ) -> Sql<T> {
        let i = &self.inputs;
        let (pin, registration) = data.capture.get().ok_or(Error::InvalidQuery)?;
        if !Arc::ptr_eq(&self.origin, &data.origin)
            || opened.kept
            || pin != &opened.consumer
            || Instant::now() >= i.end
        {
            return Err(Error::InvalidQuery);
        }
        let live = matches!(self.proof, Proof::Fresh(_));
        let decision = project::Decision {
            pin,
            turn: 0, // A new generation starts at receipt turn zero, even on resume.
            harness: i.harness,
            endpoint: live,
            recorded: !live,
            roots: &i.presentation.roots,
        };
        let (facts, status, confirmed) = match &self.proof {
            Proof::Fresh(projection) => projection.read(tx, pin, i.at, &i.external, |input| {
                let confirmed = registration.confirm(tx, pin, &input)?;
                let facts = decision.facts(
                    tx,
                    &i.policy,
                    &i.external,
                    &input.read,
                    &input.status,
                    Some(input.evidence),
                )?;
                Ok((facts, input.status, confirmed))
            })?,
            Proof::Recorded(_) => {
                let tests = test_news::read(tx, pin, i.at, None)?;
                let status = i.external.status(tx, pin, None)?;
                let facts = decision.facts(tx, &i.policy, &i.external, &tests, &status, None)?;
                (facts, status, None)
            }
        };
        if registration
            .recorded()
            .is_none_or(|r| !r.witnessed() || r.header["revision"] != status.revision)
            || status.known.len() != registration.known.len() + registration.more.total()
            || Instant::now() >= i.end
        {
            return Err(Error::InvalidQuery);
        }
        let result = decide(FirstDecision {
            facts,
            policy: &i.policy,
            status,
            external: &i.external,
            display: i.presentation.display(&i.command),
            registration,
            confirmed,
        })?;
        if Instant::now() >= i.end || matches!(&self.proof, Proof::Fresh(p) if !p.live()) {
            return Err(Error::InvalidQuery);
        }
        Ok(result)
    }
}
