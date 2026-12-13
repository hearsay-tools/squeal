//! One pre-engine exchange. No listener, joinable greeting, or detached worker.
use super::{Refusal, Request, Scratch, check, client, invalid, message, owner, sys, transport};
use crate::launch::ServerGuard;
use squeal_hooks::{Hook, Lifecycle, LifecycleReply};
use std::io;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Instant;

type Outcome = Result<LifecycleReply, Refusal>;

/// The caller has proved absence and holds the guard through writer shutdown.
/// Borrow it exclusively so another operation cannot share the same guard.
/// Recheck before dispatch. `handle` runs on this thread and must honor its
/// deadline. Even on reply loss, never detach work or replay the operation.
pub fn lifecycle_once(
    scratch: &Scratch,
    guard: &mut ServerGuard,
    root: &Path,
    hook: Hook<Lifecycle>,
    deadline: Instant,
    handle: impl FnOnce(PathBuf, Hook<Lifecycle>, Instant) -> Outcome,
) -> io::Result<Outcome> {
    let request = Request::HookLifecycle {
        root: root.into(),
        hook,
    };
    lifecycle_request(
        scratch,
        guard,
        &request,
        deadline,
        |_, req, end| match req {
            Request::HookLifecycle { root, hook } => handle(root, hook, end),
            _ => Err(Refusal::Invalid),
        },
    )
}

pub(crate) fn lifecycle_request(
    scratch: &Scratch,
    guard: &mut ServerGuard,
    request: &Request,
    deadline: Instant,
    handle: impl FnOnce(&ServerGuard, Request, Instant) -> Outcome,
) -> io::Result<Outcome> {
    check(deadline)?;
    owner::check(scratch, guard.lifetime_file())?;
    let token = guard.incarnation();
    let data = request.packet(scratch.clone_id(), token, deadline)?;
    let expected = message::Expected::for_request(request);
    let (client, server) = UnixStream::pair()?;
    client.set_nonblocking(true)?;
    server.set_nonblocking(true)?;
    thread::scope(|scope| {
        let peer = thread::Builder::new().spawn_scoped(scope, move || {
            client::exchange(client, token, &data, expected, deadline)
        })?;
        serve(server, scratch, token, deadline, |request, end| {
            handle(guard, request, end)
        })?;
        let reply = peer
            .join()
            .map_err(|_| io::Error::other("lifecycle client failed"))??;
        let result = match reply {
            Ok(value) => Ok(LifecycleReply::decode(&value).map_err(|_| invalid())?),
            Err(refusal) => Err(refusal),
        };
        check(deadline)?;
        Ok(result)
    })
}

fn serve(
    mut server: UnixStream,
    scratch: &Scratch,
    token: &str,
    deadline: Instant,
    handle: impl FnOnce(Request, Instant) -> Outcome,
) -> io::Result<()> {
    let (request, end) = receive(&mut server, scratch.clone_id(), token, deadline)?;
    scratch.validate_root(request.hook_root().ok_or_else(invalid)?)?;
    // Never unlink, advertise or treat layout errors as a missing listener.
    let path = scratch.socket()?;
    match sys::connect(&path) {
        Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) => {}
        Err(e) => return Err(e),
    }
    check(end)?;
    let reply = handle(request, end).and_then(|v| Ok(v.encode()?));
    let data = transport::frame(&message::response(token, reply), transport::MAX_REPLY)?;
    transport::write(&mut server, &data, end)
}

fn receive(
    server: &mut UnixStream,
    clone_id: &str,
    token: &str,
    deadline: Instant,
) -> io::Result<(Request, Instant)> {
    let data = transport::read_body(server, transport::MAX_REQUEST, deadline)?;
    let (&tag, body) = data.split_first().ok_or_else(invalid)?;
    let (request, expires) = Request::decode(tag, &transport::parse(body)?, clone_id, token)?;
    if !matches!(
        request,
        Request::HookLifecycle { .. } | Request::HookOpen { .. }
    ) {
        return Err(invalid());
    }
    Ok((request, deadline.min(expires)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_hooks::{Action, Harness, ReportId};
    use std::time::Duration;

    #[test]
    fn even_a_valid_engine_frame_is_not_a_private_operation() {
        let token = "ab".repeat(16);
        let end = Instant::now() + Duration::from_secs(2);
        let vote = Request::Hook {
            root: "/root".into(),
            registration: "ef".repeat(16),
            hook: Hook {
                harness: Harness::Pi,
                session: "s".into(),
                agent: "main".into(),
                action: Action::Verdict {
                    report: ReportId(format!("r{token}")),
                    accepted: true,
                },
            },
        };
        let data = vote.packet("clone", &token, end).unwrap();
        for packet in [&data[..], &data[..data.len() - 1]] {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            server.set_nonblocking(true).unwrap();
            transport::write(&mut client, packet, end).unwrap();
            drop(client);
            let expected = if packet.len() == data.len() {
                io::ErrorKind::InvalidData
            } else {
                io::ErrorKind::UnexpectedEof
            };
            assert_eq!(
                receive(&mut server, "clone", &token, end)
                    .err()
                    .unwrap()
                    .kind(),
                expected
            );
        }
    }
}
