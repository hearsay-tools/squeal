//! Decide which stamped operations an event needs before it can be admitted.
use super::Admission;
use crate::{
    consumers::{self, Key, Look},
    lifecycle::OpenPrior,
    scratch::Scratch,
    socket::{
        Settings,
        native::{Prior, Stamp},
    },
    writer,
};
use squeal_hooks::{
    Event, Harness, Origin,
    shell::{Call, Fault},
};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
const MISS: Fault = Fault("hook unavailable");
pub fn key(call: &Call) -> Result<Key, Fault> {
    let agent = match &call.input.agent {
        Some(a) => a.as_str().ok_or(MISS)?,
        None => "main",
    };
    Key::new(
        &worktree_id_of_real_path(&call.at.root),
        call.input.session.as_str().ok_or(MISS)?,
        agent,
    )
    .map_err(|_| MISS)
}

pub enum Plan {
    Direct(Prior),
    Open(Origin, Option<OpenPrior>),
    Leave(Stamp),
    CheckLaunch,
}

pub fn observed(scratch: &Scratch, call: &Call) -> Result<Option<Stamp>, Fault> {
    let key = key(call)?;
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let local = key.resolve(tx)?;
        consumers::preflight(tx, &key, local.as_ref(), call.harness)
    })
    .map_err(|_| MISS)
}

/// What stands as a call begins. Fails without an initialized store.
pub fn look(scratch: &Scratch, call: &Call) -> Result<Look, Fault> {
    let key = key(call)?;
    writer::snapshot(scratch, StoreKind::Main, |tx| key.look(tx)).map_err(|_| MISS)
}

pub fn ended(scratch: &Scratch, call: &Call, since: &Look) -> Result<bool, Fault> {
    let key = key(call)?;
    writer::snapshot(scratch, StoreKind::Main, |tx| key.ended_since(tx, since)).map_err(|_| MISS)
}

pub fn plan(
    scratch: &Scratch,
    settings: &Settings,
    request: &Admission<'_>,
    usable: bool,
) -> Result<Option<Plan>, Fault> {
    use Event::*;
    let call = request.call();
    let local = || observed(scratch, call);
    let original = || OpenPrior::observe(scratch, settings, request.hook()).map_err(|_| MISS);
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
