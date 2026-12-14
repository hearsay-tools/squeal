//! Waiting Stop uses the ordinary pair. Close each private owner before
//! sleeping, probing Git or checking for a Ready service. The only possible
//! continuation outside this process follows a confirmed recording.
mod hint;
use super::*;
use crate::{
    consumers::TurnStamp,
    hook_presence::Git,
    service::{
        hooks::{
            drive::{Clock, SlowStep, SlowWait},
            observations::record,
        },
        unavailable,
    },
    socket::{self, Lifecycle},
    writer,
};
use squeal_store::StoreKind;
use std::io;

pub(crate) fn wait(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    cutoff: &mut Instant,
    connected: impl Fn(Instant) -> bool + Clone + Send + 'static,
) -> Result<Output> {
    let packet = Packet::new(scratch, token, request)?;
    let Operation::Admit {
        prior: Prior::Expected(expected),
        ..
    } = packet.op
    else {
        return Err(Refusal::Invalid);
    };
    let hook = packet.hook;
    let clock = Clock::slow(hook)?;
    let deadline = clock.slow_deadline();
    let link = connected.clone();
    let active = move || Instant::now() < deadline && link(Instant::now());
    let mut by = (*cutoff).min(deadline);
    *cutoff = deadline; // Bound the terminal exchange too.
    let mut previous = None;
    loop {
        let check = active.clone();
        let vote = active.clone();
        let step = packet.admit_step_checked(
            by,
            || !active(),
            |ctx| {
                let (state, turn) = match previous.take() {
                    None => record(ctx, hook, expected, clock, check)?,
                    Some(saved) => saved,
                };
                Ok(match ctx.history_slow(hook, state, &active, vote)? {
                    SlowStep::Done(reply) => Break(reply),
                    other => Continue((other, turn)),
                })
            },
        )?;
        let ((step, turn), _) = match step {
            Break(output) => return Ok(output),
            Continue(next) => next,
        };
        let (state, mut wake) = match step {
            SlowStep::Delay(state, delay) => (state, Some(Instant::now() + delay)),
            SlowStep::Tree(probe, by) => {
                let git = Git {
                    scratch,
                    settings: packet.settings,
                };
                let head = match git.clean_head(by.min(deadline)) {
                    Ok(head) => head,
                    Err(e) if e.kind() == io::ErrorKind::TimedOut => None,
                    Err(e) => return Err(unavailable(e)),
                };
                (probe.complete(head)?, None)
            }
            SlowStep::Done(_) => unreachable!(),
        };
        loop {
            if !connected(wake.unwrap_or_else(Instant::now).min(deadline)) || !active() {
                return Err(Refusal::Unavailable);
            }
            by = deadline.min(Instant::now() + Duration::from_secs(2));
            match socket::ping(scratch, by) {
                Ok(owner) if owner.lifecycle == Lifecycle::Ready => {
                    let (stamp, resume) = state.resume_inputs()?;
                    let frame = resume
                        .redirect(token, &owner.incarnation, &stamp)
                        .map_err(unavailable)?;
                    return Ok((frame, None));
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) => {}
                _ => return Err(Refusal::Unavailable),
            }
            if wake.is_none() {
                break;
            }
            wake = packet.quiet(clock, &turn, &state)?;
        }
        previous = Some((state, turn));
    }
}
