//! One selection through any preludes, the paired Open and admission. Only
//! Preflight can permit launch. A failed operation never selects a fallback.
use super::super::engine::{self, Selection};
use super::{
    Admission, Call, Event, Fault, Hook, Lifecycle, LifecycleReply, MISS, Path, Prepared, Root,
    StoreKind, active, consumers, key, lifecycle, writer,
};
use squeal_daemon::socket::native::{Operation, Prior, Stamp};
use squeal_hooks::{Generation, Harness, Origin};

enum Plan {
    Direct(Prior),
    Open(Origin),
    Leave(Stamp),
    CheckLaunch,
}

fn observed(root: &Root, call: &Call) -> Result<Option<Stamp>, Fault> {
    let key = key(call)?;
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let local = key.resolve(tx)?;
        consumers::preflight(tx, &key, local.as_ref(), call.harness)
    })
    .map_err(|_| MISS)
}

fn plan(root: &Root, call: &Call) -> Result<Option<Plan>, Fault> {
    use Event::*;
    let local = || observed(root, call);
    Ok(Some(match call.event {
        Start { source } | SubagentStart { source } => Plan::Open(Origin::Start {
            source: source.clone(),
        }),
        Prompt { .. } | PreInvocation { first: true } => match local()? {
            Some(stamp) => Plan::Direct(Prior::Expected(stamp)),
            None if matches!(call.event, Prompt { interactive: false }) => return Ok(None),
            None => Plan::Open(Origin::InTurn { primed: false }),
        },
        SubagentStop { fork, .. } => {
            let Some(stamp) = local()? else {
                return Ok(None);
            };
            if *fork {
                Plan::Direct(Prior::Expected(stamp))
            } else {
                Plan::Leave(stamp)
            }
        }
        PostToolBatch { .. } | PostToolUse | PreInvocation { first: false } => Plan::CheckLaunch,
        Stop { active, guarded }
            if !guarded && (!active || call.harness == Harness::ClaudeCode) =>
        {
            Plan::CheckLaunch
        }
        Stop { .. } | Interrupt => {
            let Some(stamp) = local()? else {
                return Ok(None);
            };
            Plan::Direct(Prior::Expected(stamp))
        }
        Before { .. } => Plan::Direct(local()?.map_or(Prior::Missing, Prior::Expected)),
        _ => return Err(MISS),
    }))
}

fn prelude(
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
    op: Operation,
) -> Result<(bool, Option<Stamp>), Fault> {
    active(request.entry(), request.by())?;
    let (client, engine) = selection.lookup()?;
    let launch_check = op == Operation::Preflight;
    let result = client
        .prelude(op, request.hook().clone(), request.entry().cancelled)
        .map_err(|_| MISS)?;
    if result.0 && (!launch_check || engine.is_some()) {
        return Err(MISS);
    }
    Ok(result)
}

fn open(
    root: &Root,
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
    origin: Origin,
) -> Result<(Generation, bool), Fault> {
    active(request.entry(), request.by())?;
    let hook = request.hook();
    let open = Hook {
        harness: hook.harness,
        session: hook.session.clone(),
        agent: hook.agent.clone(),
        action: Lifecycle::Open {
            process: request.entry().process.clone(),
            origin,
        },
    };
    let (owner, reply) = lifecycle::open_seeded(
        &root.scratch,
        &root.settings,
        selection.owner(),
        open,
        request.by(),
    )
    .map_err(|_| MISS)?;
    selection.opened(owner.as_ref())?;
    match reply.map_err(|_| Fault("registration unavailable"))? {
        LifecycleReply::Opened(g) => Ok((g, false)),
        LifecycleReply::Kept(g) => Ok((g, true)),
        _ => Err(MISS),
    }
}

fn ensure(
    root: &Root,
    dev: &Path,
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
) -> Result<(), Fault> {
    active(request.entry(), request.by())?;
    // Never rediscover (or start a replacement for) an observed server.
    let owner = match selection.owner() {
        Some(owner) => owner.clone(),
        None => engine::ensure(root, dev, request.by())?,
    };
    selection.ensured(&owner)?;
    active(request.entry(), request.by())?;
    selection.registered(&engine::join(root, owner, request.by())?)
}

// Leave returns this call's committed mark. Neither the initial observation
// nor the launch check carries its nonce. Never adopt a later caller's mark.
fn child(
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
    expected: Stamp,
) -> Result<(bool, Prior), Fault> {
    let (_, marked) = prelude(selection, request, Operation::Leave)?;
    let marked = marked.ok_or(MISS)?;
    if marked.generation != expected.generation
        || marked.turn != expected.turn
        || marked.leave.is_none()
    {
        return Err(MISS);
    }
    let (eligible, stamp) = prelude(selection, request, Operation::Preflight)?;
    if stamp != Some(expected) {
        return Err(MISS);
    }
    Ok((eligible, Prior::Expected(marked)))
}

pub(super) fn prepare(
    root: &Root,
    dev: &Path,
    usable: bool,
    request: Admission<'_>,
) -> Result<Option<Prepared>, Fault> {
    let Some(plan) = plan(root, request.call())? else {
        return Ok(None);
    };
    let mut selection = Selection::new(root, dev, request.by());
    let mut paired = None;
    let (eligible, prior) = match plan {
        Plan::Direct(prior) => (false, prior),
        Plan::Leave(expected) => child(&mut selection, &request, expected)?,
        Plan::CheckLaunch => {
            let (eligible, stamp) = prelude(&mut selection, &request, Operation::Preflight)?;
            (eligible, stamp.map_or(Prior::Missing, Prior::Expected))
        }
        Plan::Open(origin) => {
            let (eligible, stamp) = prelude(&mut selection, &request, Operation::Preflight)?;
            if stamp.is_some() && (!usable || matches!(origin, Origin::InTurn { .. })) {
                return Err(MISS);
            }
            // No prior store: ensure only, never collect a header from a
            // store created by this ensure. Otherwise record debt first.
            if usable {
                paired = Some(open(root, &mut selection, &request, origin)?);
            }
            (eligible, Prior::Paired)
        }
    };
    if eligible {
        ensure(root, dev, &mut selection, &request)?;
    }
    if !usable {
        return Ok(None);
    }
    active(request.entry(), request.by())?;
    let (client, engine) = selection.lookup()?;
    let (generation, kept) = paired.map_or((None, false), |(g, kept)| (Some(g), kept));
    request
        .admit(client, engine, prior, generation, kept)
        .map(Some)
}
