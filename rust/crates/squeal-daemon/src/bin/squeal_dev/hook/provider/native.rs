//! One selection through any preludes, the paired Open and admission. Only
//! Preflight can permit launch. A failed operation never selects a fallback.
use super::super::engine::{self, Selection, Started};
use super::{
    Admission, Call, Fault, Hook, Lifecycle, LifecycleReply, MISS, Prepared, Root, active,
    lifecycle,
};
use squeal_daemon::{
    lifecycle::{OpenPrior, OpenTarget},
    socket::{
        OpenCheck,
        native::{Operation, Prior, Stamp},
    },
};
use squeal_hooks::{Event, Generation, Origin};

use squeal_daemon::invocation::plan::{self, Plan};

pub(super) fn observed(root: &Root, call: &Call) -> Result<Option<Stamp>, Fault> {
    plan::observed(&root.scratch, call)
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

/// False only when a Starting clone kept this SessionStart's intent: the
/// call then ends silently. The intent itself opens no consumer and makes no
/// output or vote. With a usable store, `Plan::Open` has already opened this
/// session's consumer before `ensure`, exactly as before a miss here.
fn ensure(
    root: &Root,
    provider: &mut super::Client<'_>,
    selection: &mut Selection<'_>,
    request: &Admission<'_>,
) -> Result<bool, Fault> {
    active(request.entry(), request.by())?;
    // Never rediscover (or start a replacement for) an observed server.
    let owner = match selection.owner() {
        Some(owner) => owner.clone(),
        // 032 D16, SessionStart only, as the shipping CLI.
        None if matches!(request.call().event, Event::Start { .. }) => {
            let dev = &provider.fixture.dev;
            match engine::ensure_or_intend(root, dev, request.by(), request.hook())? {
                Started::Ready(owner) => owner,
                Started::Intended(owner) => {
                    if let Some(probe) = &mut provider.probe {
                        let message = format!(
                            "intended {} {:?}",
                            owner.incarnation,
                            provider.origin.elapsed()
                        );
                        let _ = probe.socket.send(message.as_bytes());
                        // Never a registration id: the strict check cannot match.
                        probe.joined = Some(format!("{} intent", owner.incarnation));
                    }
                    return Ok(false);
                }
            }
        }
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
    Ok(true)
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
    let Some(plan) = plan::plan(&root.scratch, &root.settings, &request, usable)? else {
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
    if eligible && !ensure(root, provider, &mut selection, &request)? {
        return Ok(None);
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
