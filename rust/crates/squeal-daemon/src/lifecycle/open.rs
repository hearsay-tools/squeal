use super::{Fence, Forget, Owner, Scope, Sides, check_root, identity, sides, timely};
use crate::{
    consumers::{self, Facts, Key, Opened, Pin, Slot},
    socket::Refusal,
    writer::{self, Job, Priority},
};
use rusqlite::{Result as Sql, Transaction};
use squeal_hooks::{Harness, Hook, Lifecycle, Origin};
use squeal_store::StoreKind;
use std::{path::Path, time::Instant};

/// The provider has already gathered external facts. Both callbacks run in
/// the same short main transaction as the view seed. No waits or I/O.
pub trait Seed: Send + 'static {
    type Data: Send + 'static;
    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, Self::Data)>;
    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &Self::Data) -> Sql<()>;
}

pub enum Open<'a> {
    Request(&'a Hook<Lifecycle>),
    Repeat(&'a Pin),
    AtStop(&'a Key),
}

pub struct Registered<T> {
    pub opened: Opened,
    /// No new header on a kept compact, reload or in-turn lookup.
    pub data: Option<T>,
}

enum Mode {
    Request(Harness, Origin),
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
            Self::Request(_, Origin::Start { source }) => source.as_ref()?.as_str(),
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
        matches!(self, Self::Request(_, Origin::InTurn { .. }))
            || matches!(self.main_source(key), Some("compact" | "reload"))
    }

    fn register<S: Seed>(
        &self,
        tx: &Transaction<'_>,
        key: &Key,
        old: Option<&Pin>,
        seed: &S,
        forget: Forget,
    ) -> Sql<Option<Registered<S::Data>>> {
        if key.resolve(tx)?.as_ref() != old {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let (facts, data) = seed.read(tx, key)?;
        let opened = match self {
            Self::Request(harness, origin) => {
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
            let (key, mode) = match op {
                Open::Request(hook) => {
                    let Lifecycle::Open { origin, .. } = &hook.action else {
                        return Err(Refusal::Invalid);
                    };
                    (
                        identity(&wt, hook)?,
                        Mode::Request(hook.harness, origin.clone()),
                    )
                }
                Open::Repeat(pin) => (pin.key().clone(), Mode::Repeat(pin.clone())),
                Open::AtStop(key) => (key.clone(), Mode::AtStop),
            };
            check_root(&wt, &key)?;
            if let Mode::Request(harness, _) = &mode {
                self.check_harness(
                    &key,
                    matches!(mode.scope(&key), Scope::Session(_)),
                    *harness,
                )?;
            }
            let old = self.resolve(&key)?;
            if let Some(pin) = &old
                && mode.keeps(&key)
            {
                timely(end)?;
                fence.bind(pin)?;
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
            let forget = self.forget;
            let previous = old.clone();
            let job = Job::new(wt, Priority::Edit, move |tx| {
                mode.register(tx, &key, previous.as_ref(), &seed, forget)
            });
            let Some(result) = self.submit(&self.main, job, end)? else {
                if let Some(pin) = old {
                    fence.bind(&pin)?;
                }
                return Ok(None);
            };
            let pin = &result.opened.consumer;
            self.cleanup(&result.opened.removed, end)?;
            self.seed_sides(pin, old.as_ref(), policy, end)?;
            timely(end)?;
            fence.bind(pin)?;
            Ok(Some(result))
        })
    }
}
