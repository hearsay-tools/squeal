//! One selection through any preludes, the paired Open and admission. Only
//! Preflight can permit launch. A failed operation never selects a fallback.
use super::super::engine::{self, Selection};
use super::{
    Admission, Call, Event, Fault, Hook, Lifecycle, LifecycleReply, MISS, Prepared, Root,
    StoreKind, active, consumers, key, lifecycle, writer,
};
use squeal_daemon::{
    lifecycle::{OpenPrior, OpenTarget},
    socket::{
        OpenCheck,
        native::{Operation, Prior, Stamp},
    },
};
use squeal_hooks::{Generation, Harness, Origin};

enum Plan {
    Direct(Prior),
    Open(Origin, Option<OpenPrior>),
    Leave(Stamp),
    CheckLaunch,
}

pub(super) fn observed(root: &Root, call: &Call) -> Result<Option<Stamp>, Fault> {
    let key = key(call)?;
    writer::snapshot(&root.scratch, StoreKind::Main, |tx| {
        let local = key.resolve(tx)?;
        consumers::preflight(tx, &key, local.as_ref(), call.harness)
    })
    .map_err(|_| MISS)
}

fn plan(root: &Root, request: &Admission<'_>, usable: bool) -> Result<Option<Plan>, Fault> {
    use Event::*;
    let call = request.call();
    let local = || observed(root, call);
    let original =
        || OpenPrior::observe(&root.scratch, &root.settings, request.hook()).map_err(|_| MISS);
    Ok(Some(match call.event {
        Start { source } | SubagentStart { source } => Plan::Open(
            Origin::Start {
                source: source.clone(),
            },
            usable.then(original).transpose()?,
        ),
        Prompt { .. } | PreInvocation { first: true } => match original()? {
            OpenPrior::Present(stamp) => Plan::Direct(Prior::Expected(stamp)),
            OpenPrior::Absent(..) if matches!(call.event, Prompt { interactive: false }) => {
                return Ok(None);
            }
            absent => Plan::Open(Origin::InTurn { primed: false }, Some(absent)),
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
    operation: impl FnOnce(Option<String>) -> Operation,
) -> Result<(bool, Option<Stamp>), Fault> {
    active(request.entry(), request.by())?;
    let (client, engine) = selection.lookup_checked(|| super::cancelled(request.entry()))?;
    client
        .prelude(
            operation(engine),
            request.hook().clone(),
            request.entry().cancelled,
        )
        .map_err(|_| MISS)
}

fn open(
    root: &Root,
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
    origin: Origin,
    check: Box<OpenCheck>,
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
        check,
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
    provider: &mut super::Client<'_>,
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
) -> Result<(), Fault> {
    active(request.entry(), request.by())?;
    // Never rediscover (or start a replacement for) an observed server.
    let owner = match selection.owner() {
        Some(owner) => owner.clone(),
        None => engine::ensure(root, &provider.fixture.dev, request.by())?,
    };
    selection.ensured(&owner)?;
    active(request.entry(), request.by())?;
    let binding = engine::join(root, owner, request.by())?;
    selection.registered(&binding)?;
    if let Some(probe) = &mut provider.probe {
        let joined = format!("{} {}", binding.owner.incarnation, binding.registration);
        let message = format!("joined {joined} {:?}", provider.origin.elapsed());
        let _ = probe.socket.send(message.as_bytes());
        probe.joined = Some(joined);
    }
    Ok(())
}

// Leave returns this call's committed mark. Neither the initial observation
// nor the launch check carries its nonce. Never adopt a later caller's mark.
fn child(
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
    expected: Stamp,
) -> Result<(bool, Prior), Fault> {
    let (_, marked) = prelude(selection, request, |engine| Operation::Leave {
        engine,
        expected: expected.clone(),
    })?;
    let marked = marked.ok_or(MISS)?;
    if marked.generation != expected.generation
        || marked.turn != expected.turn
        || marked.leave.is_none()
    {
        return Err(MISS);
    }
    let (eligible, stamp) = prelude(selection, request, Operation::preflight)?;
    if stamp != Some(expected) {
        return Err(MISS);
    }
    Ok((eligible, Prior::Expected(marked)))
}

pub(super) fn prepare(
    root: &Root,
    provider: &mut super::Client<'_>,
    usable: bool,
    request: Admission<'_>,
) -> Result<Option<Prepared>, Fault> {
    let Some(plan) = plan(root, &request, usable)? else {
        return Ok(None);
    };
    let mut selection = Selection::new(root, &provider.fixture.dev, request.by());
    let mut paired = None;
    let (eligible, prior) = match plan {
        Plan::Direct(prior) => (false, prior),
        Plan::Leave(expected) => child(&mut selection, &request, expected)?,
        Plan::CheckLaunch => {
            let (eligible, stamp) = prelude(&mut selection, &request, Operation::preflight)?;
            (eligible, stamp.map_or(Prior::Missing, Prior::Expected))
        }
        Plan::Open(origin, original) => {
            active(request.entry(), request.by())?;
            let (client, engine) =
                selection.lookup_checked(|| super::cancelled(request.entry()))?;
            let (eligible, stamp) = client
                .prelude(
                    Operation::preflight(engine.clone()),
                    request.hook().clone(),
                    request.entry().cancelled,
                )
                .map_err(|_| MISS)?;
            // Preflight can disprove the first snapshot, never replace it. A
            // second null stamp alone cannot rule out a registration and end.
            let expected = match &original {
                Some(OpenPrior::Present(stamp)) => Some(stamp),
                _ => None,
            };
            if stamp.as_ref() != expected {
                return Err(MISS);
            }
            // Zero Main is ensure-only, not an observed absence.
            if let Some(prior) = original {
                let target = engine
                    .as_deref()
                    .map_or(OpenTarget::Inactive { history: None }, OpenTarget::Engine);
                paired = Some(open(
                    root,
                    &mut selection,
                    &request,
                    origin,
                    OpenCheck::new(target, prior),
                )?);
            }
            (eligible, Prior::Paired)
        }
    };
    if eligible {
        ensure(root, provider, &mut selection, &request)?;
    }
    if !usable {
        return Ok(None);
    }
    active(request.entry(), request.by())?;
    let (client, engine) = selection.lookup_checked(|| super::cancelled(request.entry()))?;
    let (generation, kept) = paired.map_or((None, false), |(g, kept)| (Some(g), kept));
    request
        .admit(client, engine, prior, generation, kept)
        .map(Some)
}
