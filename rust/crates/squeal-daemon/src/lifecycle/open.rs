use super::{
    Fence, Forget, Lines, OpenPrior, Owner, Scope, Sides, check_root, identity, sides, timely,
};
use crate::{
    consumers::{self, Absence, Facts, Key, Opened, Pin, Slot},
    socket::Refusal,
    surfaces::StopSides,
    test_news::cache::Registering,
    writer::{self, Effect, Job, Priority},
};
use rusqlite::{Result as Sql, Transaction};
use squeal_hooks::{Harness, Hook, Lifecycle, Origin};
use squeal_store::StoreKind;
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

/// The provider has already gathered external facts. Both callbacks run in
/// the same short main transaction as the view seed. No waits or I/O.
pub trait Seed: Send + 'static {
    type Data: Send + 'static;
    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, Self::Data)>;
    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &Self::Data) -> Sql<()>;
    /// When what `save` proves has no use any more.
    fn by(&self) -> Option<Instant> {
        None
    }
}

pub enum Open<'a> {
    Request(&'a Hook<Lifecycle>),
    /// Native tag 11 only. Keep the original root, harness, session and agent.
    Checked(&'a Hook<Lifecycle>, &'a OpenPrior),
    Repeat(&'a Pin),
    AtStop(&'a Key),
}

impl<'a> From<&'a Hook<Lifecycle>> for Open<'a> {
    fn from(hook: &'a Hook<Lifecycle>) -> Self {
        Self::Request(hook)
    }
}

pub struct Registered<T> {
    pub opened: Opened,
    /// No new header on a kept compact, reload or in-turn lookup.
    pub data: Option<T>,
}

enum Mode {
    Request(Harness, Origin, Option<OpenPrior>),
    Repeat(Pin),
    AtStop,
}

fn fresh(consumer: Pin) -> Opened {
    Opened {
        consumer,
        kept: false,
        removed: vec![],
    }
}

impl Mode {
    fn main_source(&self, key: &Key) -> Option<&str> {
        if key.identity().agent_id != "main" {
            return None;
        }
        match self {
            Self::Request(_, Origin::Start { source }, _) => source.as_ref()?.as_str(),
            _ => None,
        }
    }

    fn scope<'a>(&self, key: &'a Key) -> Scope<'a> {
        if matches!(self.main_source(key), Some("startup" | "resume")) {
            Scope::Session(&key.identity().session_id)
        } else {
            Scope::One(key)
        }
    }

    fn keeps(&self, key: &Key) -> bool {
        matches!(self, Self::Request(_, Origin::InTurn { .. }, _))
            || matches!(self.main_source(key), Some("compact" | "reload"))
    }

    fn matches(&self, tx: &Transaction<'_>, key: &Key, old: Option<&Pin>) -> Sql<bool> {
        if let Self::Request(harness, _, Some(prior)) = self {
            return prior.matches(tx, key, old, *harness);
        }
        Ok(true)
    }

    fn register<S: Seed>(
        &self,
        tx: &Transaction<'_>,
        key: &Key,
        old: Option<&Pin>,
        seed: &S,
        forget: Forget,
    ) -> Sql<Option<Registered<S::Data>>> {
        if key.resolve(tx)?.as_ref() != old || !self.matches(tx, key, old)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let (facts, data) = seed.read(tx, key)?;
        let opened = match self {
            Self::Request(harness, origin, _) => {
                if facts.harness != *harness {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                consumers::open(tx, key, origin, &facts)?
            }
            Self::Repeat(pin) => {
                if pin.harness(tx)? != facts.harness {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let Some(consumer) = pin.repeat_owed(tx, &facts)? else {
                    return Ok(None);
                };
                fresh(consumer)
            }
            Self::AtStop => {
                let Some(consumer) = consumers::open_at_stop(tx, key, &facts)? else {
                    return Ok(None);
                };
                fresh(consumer)
            }
        };
        if opened.kept {
            return Err(rusqlite::Error::InvalidQuery);
        }
        for departed in old.into_iter().chain(&opened.removed) {
            sides::forget(tx, departed, forget)?;
        }
        seed.save(tx, &opened, &data)?;
        Ok(Some(Registered {
            opened,
            data: Some(data),
        }))
    }
}

impl Owner {
    /// Missing nonquiet main only. Keep the original absence from before the
    /// wait. `prepare` reads the frozen plans and finishes external rechecks
    /// outside SQL. Its owned seed and decision run together in Main: no I/O,
    /// waits or external effects. Return the admitted reply, not a recipe to
    /// re-render it. A failure after Main may leave an unusable generation;
    /// never replay this operation on an ambiguous or lost reply.
    #[allow(clippy::too_many_arguments)] // Explicit prior, display and shared budget across stores.
    pub fn first_stop<S, F, T>(
        &self,
        root: &Path,
        key: &Key,
        original: &Absence,
        at: i64,
        command: &str,
        policy: Sides,
        fence: &mut impl Fence,
        end: Instant,
        prepare: impl FnOnce(&StopSides<'_>) -> Result<(S, F), Refusal>,
    ) -> Result<(Opened, T), Refusal>
    where
        S: Seed,
        F: Fn(&Transaction<'_>, &S, &Opened, &S::Data, &Lines) -> Sql<T> + Send + 'static,
        T: Send + 'static,
    {
        let mut inputs = Some((policy, prepare));
        loop {
            let result = self.exclusive(end, || {
                check_root(&self.worktree(root)?, key)?;
                if key.identity().agent_id != "main" {
                    return Err(Refusal::Invalid);
                }
                let absent = || {
                    writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
                        original.current(tx, key)
                    })
                    .map_err(|_| Refusal::Failed)
                };
                if !absent()? {
                    return Err(Refusal::Conflict);
                }
                timely(end)?;
                fence.revoke_and_drain(Scope::One(key), end)?;
                self.worktree(root)?;
                let (policy, prepare) = inputs.take().ok_or(Refusal::Invalid)?;
                let plan = self.plan_stop_sides(key, at, policy, end)?;
                // register checks this exact absence again in the opening job.
                // A replacement and departure during drain cannot refresh it.
                if &plan.absence != original && !absent()? {
                    return Err(Refusal::Conflict);
                }
                let (seed, decide) = prepare(&plan)?;
                let key = key.clone();
                let forget = self.forget;
                let result = plan.register(command, move |tx, lines| {
                    let Registered { opened, data } = Mode::AtStop
                        .register(tx, &key, None, &seed, forget)?
                        .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
                    let data = data.ok_or(rusqlite::Error::InvalidQuery)?;
                    let output = decide(tx, &seed, &opened, &data, lines)?;
                    Ok(Registered {
                        opened,
                        data: Some(output),
                    })
                })?;
                let output = result.data.ok_or(Refusal::Failed)?;
                fence.bind(&result.opened.consumer)?;
                Ok((result.opened, output))
            });
            // Another session opens or starts (032-895). This one has done
            // nothing yet, and compares again what it read before.
            if !matches!(result, Err(Refusal::Busy)) || inputs.is_none() || Instant::now() >= end {
                return result;
            }
            #[cfg(test)]
            if let Some(waiting) = super::PIN_WAIT.take() {
                waiting.send(()).unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// None: no eligible repeat or missing-main registration at Stop.
    pub fn open<S: Seed>(
        &self,
        root: &Path,
        op: Open<'_>,
        seed: S,
        policy: Sides,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<Option<Registered<S::Data>>, Refusal> {
        self.exclusive(end, || {
            let wt = self.worktree(root)?;
            let prior = match op {
                Open::Checked(hook, prior) => {
                    if !matches!(
                        hook.harness,
                        Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
                    ) {
                        return Err(Refusal::Invalid);
                    }
                    Some(prior.clone())
                }
                _ => None,
            };
            let (key, mode) = match op {
                Open::Request(hook) | Open::Checked(hook, _) => {
                    let Lifecycle::Open { origin, .. } = &hook.action else {
                        return Err(Refusal::Invalid);
                    };
                    (
                        identity(&wt, hook)?,
                        Mode::Request(hook.harness, origin.clone(), prior),
                    )
                }
                Open::Repeat(pin) => (pin.key().clone(), Mode::Repeat(pin.clone())),
                Open::AtStop(key) => (key.clone(), Mode::AtStop),
            };
            check_root(&wt, &key)?;
            if let Mode::Request(harness, ..) = &mode {
                self.check_harness(
                    &key,
                    matches!(mode.scope(&key), Scope::Session(_)),
                    *harness,
                )?;
            }
            let old = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
                let old = key.resolve(tx)?;
                Ok(mode.matches(tx, &key, old.as_ref())?.then_some(old))
            })
            .map_err(|_| Refusal::Failed)?
            .ok_or(Refusal::Conflict)?;
            if let Some(pin) = &old
                && mode.keeps(&key)
            {
                timely(end)?;
                fence.bind(pin)?;
                // A turn can finish while the live receipt is being resolved.
                if matches!(mode, Mode::Request(_, _, Some(_)))
                    && !writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
                        mode.matches(tx, &key, Some(pin))
                    })
                    .map_err(|_| Refusal::Failed)?
                {
                    return Err(Refusal::Conflict);
                }
                return Ok(Some(Registered {
                    opened: Opened {
                        consumer: pin.clone(),
                        kept: true,
                        removed: vec![],
                    },
                    data: None,
                }));
            }
            if let Mode::Repeat(pin) = &mode {
                if old.as_ref() != Some(pin) {
                    return Err(Refusal::Conflict);
                }
                if writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
                    Ok(pin.read(tx, Slot::RegistrationOwed)?.primer().is_none())
                })
                .map_err(|_| Refusal::Failed)?
                {
                    return Ok(None);
                }
            }
            if matches!(mode, Mode::AtStop) && (key.identity().agent_id != "main" || old.is_some())
            {
                return Ok(None);
            }
            timely(end)?;
            fence.revoke_and_drain(mode.scope(&key), end)?;
            self.worktree(root)?;
            self.read_beside(&wt);
            let forget = self.forget;
            let previous = old.clone();
            #[cfg(test)]
            let hold = self.hold.lock().unwrap().take();
            let (wanted, by) = (key.clone(), seed.by());
            let read: Arc<Mutex<Option<Registering>>> = Arc::default();
            let ahead = read.clone();
            let guard = move |tx: &Transaction<'_>| {
                // Without it the registration reads for itself, and fails there.
                *read.lock().unwrap() = Registering::read(tx, &wanted, by).unwrap_or(None);
                Ok(None)
            };
            let job = Job::guarded(wt, Priority::Edit, guard, move |tx| {
                let ahead = ahead.lock().unwrap().take();
                let result = Registering::during(ahead, || {
                    mode.register(tx, &key, previous.as_ref(), &seed, forget)
                })?;
                #[cfg(test)]
                if hold.as_ref().is_some_and(|h| !h.recv().unwrap()) {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(result)
            })
            // Consumer rows and records of what was told alone.
            .declared(Effect::no_result);
            let Some(result) = self.persist(&self.main, job, end)? else {
                if let Some(pin) = old {
                    fence.bind(&pin)?;
                }
                return Ok(None);
            };
            let end = Self::finish_by(end);
            let pin = &result.opened.consumer;
            self.cleanup(&result.opened.removed, end)?;
            self.seed_sides(pin, old.as_ref(), policy, end)?;
            timely(end)?;
            fence.bind(pin)?;
            Ok(Some(result))
        })
    }
}
