//! Common handler for the clone service and the scoped, pre-engine owner.
mod environment;

pub use environment::{before_engine, environment};

use crate::{
    consumers::{Facts, Key, Opened},
    context::{self, External, Presence},
    hook_presence::{History, MainGuard},
    lifecycle::{Fence, Open, Owner, Seed, Sides},
    scratch::Scratch,
    socket::Refusal,
    surfaces::Complexity,
};
use rusqlite::{Result as Sql, Transaction};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Process};
use squeal_keys::volatile::VtPattern;
use squeal_policy::{Kind, LoadedPolicy};
use squeal_worktree::WorktreeEnv;
use std::{cell::OnceCell, io, path::Path, time::Instant};

/// Supplied by the owner after validating the selected root and registration.
/// Neither a greeting nor a registration proves that the engine is current.
pub struct Inputs<'a> {
    pub scratch: &'a Scratch,
    pub env: &'a WorktreeEnv,
    pub presence: Presence,
}

/// `at` is the owner's epoch ms. End needs no engine, settings or presence.
pub fn handle(
    owner: &Owner,
    fence: &mut impl Fence,
    root: &Path,
    hook: &Hook<Lifecycle>,
    at: i64,
    inputs: Option<Inputs<'_>>,
    deadline: Instant,
) -> Result<LifecycleReply, Refusal> {
    if !(0..=squeal_json::MAX_SAFE_INTEGER).contains(&at) {
        return Err(Refusal::Invalid);
    }
    let Lifecycle::Open { .. } = &hook.action else {
        owner.end(root, hook, at, fence, deadline)?;
        return Ok(LifecycleReply::Ended(1));
    };
    let inputs = inputs.ok_or(Refusal::NotRegistered)?;
    if inputs.env.root().as_os_str() != root.as_os_str() {
        return Err(Refusal::Invalid);
    }
    request(owner, fence, hook, at, inputs, None, deadline)
}

pub(crate) fn request<'a>(
    owner: &Owner,
    fence: &mut impl Fence,
    op: impl Into<Open<'a>>,
    at: i64,
    inputs: Inputs<'_>,
    guard: Option<MainGuard>,
    deadline: Instant,
) -> Result<LifecycleReply, Refusal> {
    let op = op.into();
    let (Open::Request(hook) | Open::Checked(hook, _)) = op else {
        return Err(Refusal::Invalid);
    };
    let Lifecycle::Open { process, .. } = &hook.action else {
        return Err(Refusal::Invalid);
    };
    let root = inputs.env.root();
    let mut seed = Header::acquire(inputs, hook.harness, process.as_ref(), at, deadline, false)?;
    seed.guard = guard;
    let opened = seed
        .register(owner, fence, root, op, deadline)?
        .ok_or(Refusal::Failed)?;
    let generation = opened.consumer.generation().clone();
    if !opened.kept {
        Ok(LifecycleReply::Opened(generation))
    } else if hook.allows_kept() {
        Ok(LifecycleReply::Kept(generation))
    } else {
        // InTurn saw a missing consumer before Open. It cannot adopt the winner.
        Err(Refusal::Conflict)
    }
}

/// For a later eligible repeat pass the exact unpaid pin. For Stop output
/// use `at_stop`, not a later read. Keep the engine/turn pin through both.
#[allow(clippy::too_many_arguments)] // The trusted inputs and original budget are explicit.
pub fn open(
    owner: &Owner,
    fence: &mut impl Fence,
    op: Open<'_>,
    harness: Harness,
    process: Option<&Process>,
    at: i64,
    inputs: Inputs<'_>,
    deadline: Instant,
) -> Result<Option<Opened>, Refusal> {
    open_guarded(
        owner, fence, op, harness, process, at, inputs, None, deadline,
    )
}

/// Ordinary history calls carry their presence comparison into Header::read,
/// in the same Main transaction that opens or replaces the consumer.
#[allow(clippy::too_many_arguments)] // Same inputs as open plus the original observation.
pub(crate) fn open_guarded(
    owner: &Owner,
    fence: &mut impl Fence,
    op: Open<'_>,
    harness: Harness,
    process: Option<&Process>,
    at: i64,
    inputs: Inputs<'_>,
    history: Option<&History<'_>>,
    deadline: Instant,
) -> Result<Option<Opened>, Refusal> {
    if let Open::Request(hook) | Open::Checked(hook, _) = &op {
        let Lifecycle::Open {
            process: supplied, ..
        } = &hook.action
        else {
            return Err(Refusal::Invalid);
        };
        if hook.harness != harness || process != supplied.as_ref() {
            return Err(Refusal::Invalid);
        }
    }
    let root = inputs.env.root();
    let mut seed = Header::acquire(
        inputs,
        harness,
        process,
        at,
        deadline,
        matches!(op, Open::AtStop(_)),
    )?;
    if let Some(history) = history {
        seed.guard = Some(history.main_guard().map_err(|_| Refusal::Unavailable)?);
        let mut checked = crate::lifecycle::checked(fence, history);
        seed.register(owner, &mut checked, root, op, deadline)
    } else {
        seed.register(owner, fence, root, op, deadline)
    }
}

/// The Stop answer needs the history actually seeded, not a reconstruction
/// after another registration or edit. There is no durable text debt here.
#[allow(clippy::too_many_arguments)] // Same inputs as open, except that only a key is eligible.
pub fn at_stop(
    owner: &Owner,
    fence: &mut impl Fence,
    key: &Key,
    harness: Harness,
    process: Option<&Process>,
    at: i64,
    inputs: Inputs<'_>,
    deadline: Instant,
) -> Result<Option<(Opened, context::Registration)>, Refusal> {
    let root = inputs.env.root();
    let seed = Header::acquire(inputs, harness, process, at, deadline, true)?;
    let policy = sides(seed.external.policy())?;
    let Some(result) = owner.open(root, Open::AtStop(key), seed, policy, fence, deadline)? else {
        return Ok(None);
    };
    let captured = result
        .data
        .and_then(|data| data.stop.into_inner())
        .ok_or(Refusal::Failed)?;
    Ok(Some((result.opened, *captured)))
}

struct Header {
    external: External,
    harness: Harness,
    stop: bool,
    guard: Option<MainGuard>,
}
impl Header {
    fn acquire(
        inputs: Inputs<'_>,
        harness: Harness,
        process: Option<&Process>,
        at: i64,
        deadline: Instant,
        stop: bool,
    ) -> Result<Self, Refusal> {
        let external = External::acquire(
            inputs.scratch,
            inputs.env,
            at,
            process,
            inputs.presence,
            VtPattern::Node24_21,
            deadline,
        )
        .map_err(|e| match e.kind() {
            io::ErrorKind::TimedOut => Refusal::Unavailable,
            io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => Refusal::Invalid,
            _ => Refusal::Failed,
        })?;
        Ok(Self {
            external,
            harness,
            stop,
            guard: None,
        })
    }

    fn register(
        self,
        owner: &Owner,
        fence: &mut impl Fence,
        root: &Path,
        op: Open<'_>,
        deadline: Instant,
    ) -> Result<Option<Opened>, Refusal> {
        let policy = sides(self.external.policy())?;
        Ok(owner
            .open(root, op, self, policy, fence, deadline)?
            .map(|r| r.opened))
    }
}

struct Data {
    seed: context::Seed,
    stop: OnceCell<Box<context::Registration>>,
}
impl Seed for Header {
    type Data = Data;

    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, Data)> {
        if let Some(guard) = &self.guard
            && !guard.revalidate(tx)?
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let (facts, seed) = self.external.read(tx, key, self.harness)?;
        Ok((
            facts,
            Data {
                seed,
                stop: OnceCell::new(),
            },
        ))
    }

    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &Data) -> Sql<()> {
        if self.stop {
            let captured = data.seed.capture_at_stop(tx, opened)?;
            data.stop
                .set(Box::new(captured))
                .map_err(|_| rusqlite::Error::InvalidQuery)
        } else {
            data.seed.save(tx, opened)
        }
    }
}

/// Use one settled policy for registration and both side stores. Never round
/// a JS policy limit to fit the integer-based surface reader.
pub fn sides(loaded: &LoadedPolicy) -> Result<Sides, Refusal> {
    let policy = loaded.typed();
    let c = policy.complexity;
    let code = if c.enabled {
        if c.threshold > squeal_json::MAX_SAFE_INTEGER as f64
            || c.max_file_bytes > squeal_json::MAX_SAFE_INTEGER as f64
        {
            return Err(Refusal::TooLarge);
        }
        Some(Complexity {
            threshold: c.threshold as i64,
            max_file_bytes: c.max_file_bytes as i64,
        })
    } else {
        None
    };
    // code-runners.ts: Vitest, node:test and Jest record coverage. Each
    // configured non-recording kind appears once, not once per project.
    let mut not_measured = Vec::new();
    if c.enabled
        && policy.coverage.enabled
        && loaded
            .policy
            .get(Kind::Pytest.key())
            .and_then(|v| v.as_array())
            .is_some_and(|projects| !projects.is_empty())
    {
        not_measured.push(Kind::Pytest.name().to_owned());
    }
    let lint = loaded
        .policy
        .get("lint")
        .and_then(|v| v.get("enabled"))
        .and_then(|v| v.as_bool())
        .ok_or(Refusal::Invalid)?;
    Ok(Sides {
        code,
        not_measured,
        lint,
    })
}
