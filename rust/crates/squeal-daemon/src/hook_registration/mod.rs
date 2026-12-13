//! Common handler for the clone service and the scoped, pre-engine owner.
mod environment;

pub use environment::{before_engine, environment};

use crate::{
    consumers::{Facts, Key, Opened},
    context::{self, External, Presence},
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
use std::{io, path::Path, time::Instant};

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
    let Lifecycle::Open { process, .. } = &hook.action else {
        owner.end(root, hook, at, fence, deadline)?;
        return Ok(LifecycleReply::Ended(1));
    };
    let inputs = inputs.ok_or(Refusal::NotRegistered)?;
    if inputs.env.root().as_os_str() != root.as_os_str() {
        return Err(Refusal::Invalid);
    }
    let opened = open(
        owner,
        fence,
        Open::Request(hook),
        hook.harness,
        process.as_ref(),
        at,
        inputs,
        deadline,
    )?
    .ok_or(Refusal::Failed)?;
    Ok(LifecycleReply::Opened(opened.consumer.generation().clone()))
}

/// For a later eligible repeat pass the exact unpaid pin. At Stop pass the
/// missing main key. The caller retains the engine/turn pin across this call.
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
    if let Open::Request(hook) = &op {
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
    let policy = sides(external.policy())?;
    let seed = Header { external, harness };
    Ok(owner
        .open(inputs.env.root(), op, seed, policy, fence, deadline)?
        .map(|r| r.opened))
}

struct Header {
    external: External,
    harness: Harness,
}
impl Seed for Header {
    type Data = context::Seed;

    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, Self::Data)> {
        self.external.read(tx, key, self.harness)
    }

    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &Self::Data) -> Sql<()> {
        data.save(tx, opened)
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
