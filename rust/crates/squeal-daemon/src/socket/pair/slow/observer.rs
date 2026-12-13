//! Child only. No listener or progress supplied by the caller.
use super::{
    LIMIT, Lifecycle, Pong, Refusal, Request, Route, Scratch, VERSION, invalid, native, prepare,
    sys, transport, valid_token,
};
use crate::{
    observer_proof::Frozen,
    observer_time::{Entry, Local},
    service::private,
    socket::{check, pair::child, transfer},
};
use squeal_json::{array, object};
use std::{ffi::OsString, io, os::unix::net::UnixStream, time::Instant};

/// The observer has exclusive use of this read direction until the first
/// reply. Any data before then (even a partial vote) cancels the observation.
#[derive(Clone)]
pub(crate) struct Watch {
    stream: std::sync::Arc<UnixStream>,
    deadline: Instant,
}

impl Watch {
    /// Call synchronously at each effect boundary, including in writer jobs.
    /// Does not consume input or wait on a worker thread.
    pub(crate) fn check(&self) -> io::Result<()> {
        self.poll(Instant::now())
    }

    pub(crate) fn sleep_until(&self, wake: Instant) -> io::Result<()> {
        #[cfg(test)]
        private_slow::before_sleep();
        self.poll(wake.min(self.deadline))
    }

    fn poll(&self, until: Instant) -> io::Result<()> {
        let mut fds = [sys::interest(&*self.stream, libc::POLLIN)];
        sys::poll(&mut fds, Some(until))?;
        if fds[0].revents != 0 {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }
}

pub(crate) enum Finish {
    /// The already encoded private response and its suspended book, if held.
    Private(Vec<u8>, Option<Box<private::Offer>>),
    /// Only the first verified Ready server and the success it already issued.
    Ready(Pong, Box<native::Reply>),
}

pub fn inherited(args: &[OsString]) -> io::Result<()> {
    let initial = Instant::now() + LIMIT;
    let entry = Entry::capture()?;
    let (scratch, token, mut stream) = child::bootstrap(args)?;
    observe(&mut stream, &scratch, token, initial, entry)
}

fn observe(
    stream: &mut UnixStream,
    scratch: &Scratch,
    token: &str,
    initial: Instant,
    entry: Entry,
) -> io::Result<()> {
    serve(
        stream,
        scratch,
        token,
        initial,
        entry,
        |request, local, watch| match private::Packet::new(scratch, token, request)?
            .slow(local, watch)?
        {
            std::ops::ControlFlow::Break((frame, offer)) => {
                Ok(Finish::Private(frame, offer.map(Box::new)))
            }
            std::ops::ControlFlow::Continue(arrival) => {
                transfer_ready(scratch, request, watch, *arrival)
            }
        },
    )
}

// Only unfinished private state can cross. At this cut no engine has been
// selected yet. After Open, even loss of the echo may mean a durable burn.
fn transfer_ready(
    scratch: &Scratch,
    request: &Request,
    watch: &Watch,
    arrival: private::slow::Arrival,
) -> Result<Finish, Refusal> {
    let Request::Native {
        settings,
        hook,
        op:
            native::Operation::Admit {
                engine: None,
                prior: native::Prior::Expected(expected),
            },
    } = request
    else {
        return Err(Refusal::Invalid);
    };
    let owner = arrival.owner.clone();
    let window = arrival.window;
    let clock = arrival.local.evidence;
    let (original, issued, progress) = arrival.freeze()?;
    if issued.stamp != *expected {
        return Err(Refusal::Conflict);
    }
    let frozen = Frozen::new(
        original.binding(),
        &owner.incarnation,
        &progress,
        issued.b,
        window,
    )
    .ok_or(Refusal::Unavailable)?;
    let open = transfer::Open {
        settings: settings.clone(),
        hook: hook.clone(),
        clock,
        secret: issued.a,
        opening: frozen.opening(),
    };
    let (route, reply) = transfer::send(
        scratch,
        &owner,
        window,
        open,
        frozen,
        (&issued.stamp, None),
        || watch.check(),
    )
    .map_err(|_| Refusal::Unavailable)??;
    Ok(Finish::Ready(
        owner,
        Box::new(native::Reply::Hook { route, reply }),
    ))
}

fn serve(
    stream: &mut UnixStream,
    scratch: &Scratch,
    token: &str,
    initial: Instant,
    entry: Entry,
    drive: impl FnOnce(&Request, Local, &Watch) -> Result<Finish, Refusal>,
) -> io::Result<()> {
    let body = transport::read_body(stream, transport::MAX_REQUEST, initial)?;
    let (request, expiry) = native::decode_request(scratch, token, &body)?;
    let (_, p, _) = prepare(&request)?;
    let local = entry.start(p.started_ms)?;
    let watch = Watch {
        stream: stream.try_clone()?.into(),
        deadline: local.deadline,
    };
    check(initial.min(expiry))?;
    watch.check()?;
    let (reply, held) = match drive(&request, local, &watch) {
        Err(reason) => (native::encode_reply(token, &request, Err(reason))?, None),
        Ok(Finish::Private(frame, held)) => {
            super::super::frame(&frame, transport::MAX_REPLY)?;
            let reply = native::decode_reply(token, &request, &frame[4..])?;
            if held.is_some()
                != matches!(
                    reply,
                    Ok(native::Reply::Hook {
                        reply: squeal_hooks::Reply::Answer {
                            report: Some(_),
                            ..
                        },
                        ..
                    })
                )
            {
                return Err(invalid());
            }
            (frame, held.map(|offer| *offer))
        }
        Ok(Finish::Ready(owner, reply)) => {
            (forward(scratch, token, &request, owner, *reply)?, None)
        }
    };
    watch.check()?;
    let end = watch.deadline.min(Instant::now() + LIMIT);
    child::respond(stream, scratch, token, end, &request, reply, held)
}

fn forward(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    owner: Pong,
    reply: native::Reply,
) -> io::Result<Vec<u8>> {
    if owner.lifecycle != Lifecycle::Ready
        || owner.version != VERSION
        || owner.clone_id != scratch.clone_id()
        || !valid_token(&owner.incarnation)
    {
        return Err(invalid());
    }
    let (hook, _, prior) = prepare(request)?;
    let engine = match &reply {
        native::Reply::Hook {
            route: Route::Engine(id),
            ..
        } => Some(id.clone()),
        native::Reply::Hook {
            route: Route::History(_) | Route::Unbound,
            ..
        } => None,
        _ => return Err(invalid()),
    };
    let op = native::Operation::Admit {
        engine: engine.clone(),
        prior: prior.clone(),
    };
    let success = reply.encode(&op, hook).map_err(|_| invalid())?;
    let ready = array![
        1,
        token,
        VERSION,
        owner.clone_id,
        owner.incarnation,
        engine,
        success
    ];
    transport::frame(&object! {"ready" => ready}, transport::MAX_REPLY)
}

#[cfg(test)]
#[path = "../../../../tests/pair/observer.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/pair/private_slow.rs"]
mod private_slow;
