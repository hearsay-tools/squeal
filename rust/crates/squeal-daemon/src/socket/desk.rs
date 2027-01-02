use super::intake::Intake;
use super::transport::frame;
use super::{
    Handler, Lifecycle, Refusal, Scratch, check, greeting, invalid, message, sys, transport,
};
use crate::scratch::Place;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering::SeqCst},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_PEERS: usize = 64;
/// Hook calls at once. More of them wait, without a thread, for a place.
const HOOKS: usize = 32;
const WAITING: usize = 64;
/// Between two looks for a free place, only while a call waits for one.
const LOOK: Duration = Duration::from_millis(5);
const RECEIVE: Duration = Duration::from_secs(2);
const WRITE: Duration = Duration::from_millis(500);

struct Peer {
    stream: UnixStream,
    data: Vec<u8>,
    end: Instant,
}
impl Peer {
    // One chunk per poll. A size declaration alone allocates nothing.
    fn complete(&mut self) -> io::Result<bool> {
        let mut buf = [0; 8192];
        match self.stream.read(&mut buf) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => self.data.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(e) => return Err(e),
        }
        let Some(header) = self.data.first_chunk() else {
            return Ok(false);
        };
        let size = u32::from_be_bytes(*header) as usize;
        if !(2..=transport::MAX_REQUEST).contains(&size) || self.data.len() > size + 4 {
            return Err(invalid());
        }
        Ok(self.data.len() == size + 4)
    }
}

type Jobs = Vec<(u8, JoinHandle<()>)>;

pub(super) struct Desk {
    handler: Arc<dyn Handler>,
    state: Arc<AtomicU8>,
    intake: Arc<Intake>,
    scratch: Scratch,
    token: String,
}

impl Desk {
    pub fn new(
        state: Arc<AtomicU8>,
        intake: Arc<Intake>,
        scratch: &Scratch,
        token: &str,
        handler: Arc<dyn Handler>,
    ) -> Arc<Self> {
        Arc::new(Self {
            handler,
            state,
            intake,
            scratch: scratch.clone(),
            token: token.into(),
        })
    }
    pub fn serve(self: Arc<Self>, listener: UnixListener, wake: UnixStream) -> io::Result<()> {
        let mut jobs = Vec::new();
        let mut result = self.listen(listener, wake, &mut jobs);
        self.state.store(Lifecycle::Stopping as u8, SeqCst);
        // Service code must honor deadlines and retire its own engine loops.
        // A broken handler cannot pin the socket or prevent close returning.
        let end = Instant::now() + Duration::from_secs(2);
        for (_, job) in jobs {
            while !job.is_finished() {
                check(end)?;
                thread::sleep(Duration::from_millis(2));
            }
            if job.join().is_err() {
                result = Err(io::Error::other("clone handler failed"));
            }
        }
        result
    }
    fn listen(
        self: &Arc<Self>,
        listener: UnixListener,
        wake: UnixStream,
        jobs: &mut Jobs,
    ) -> io::Result<()> {
        listener.set_nonblocking(true)?;
        let greetings = [0, 1, 2].map(|s| {
            frame(&greeting(self.scratch.clone_id(), &self.token, s), 512).expect("fixed greeting")
        });
        let mut peers = VecDeque::<Peer>::new();
        let mut waiting = VecDeque::<Peer>::new();
        let mut fds = Vec::with_capacity(MAX_PEERS + 2);
        loop {
            self.seat(&mut waiting, jobs)?;
            fds.clear();
            fds.push(sys::interest(&wake, libc::POLLIN));
            fds.push(sys::interest(&listener, libc::POLLIN));
            fds.extend(peers.iter().map(|p| sys::interest(&p.stream, libc::POLLIN)));
            let look = (!waiting.is_empty()).then(|| Instant::now() + LOOK);
            let end = peers.front().map(|p| p.end);
            sys::poll(&mut fds, end.into_iter().chain(look).min())?;
            if fds[0].revents != 0 {
                return Ok(());
            }
            for fd in &fds[2..] {
                let mut peer = peers.pop_front().unwrap();
                if Instant::now() >= peer.end {
                    continue;
                }
                if fd.revents == 0 {
                    peers.push_back(peer);
                    continue;
                }
                match peer.complete() {
                    Ok(false) => peers.push_back(peer),
                    Ok(true) => self.dispatch(peer, jobs, &mut waiting),
                    Err(_) => {} // Invalid, disconnected or truncated. Close just this peer.
                }
            }
            if fds[1].revents == 0 {
                continue;
            }
            let (mut stream, _) = match listener.accept() {
                Ok(accepted) => accepted,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            };
            // A request from a new clone at this path. Its client waits for a
            // stopping owner and then starts the new clone's own.
            if self.scratch.place() == Place::Another {
                self.intake.stopping();
            }
            if stream.set_nonblocking(true).is_err()
                || stream
                    .write_all(&greetings[self.state.load(SeqCst) as usize])
                    .is_err()
            {
                continue;
            }
            if peers.len() == MAX_PEERS {
                peers.pop_front();
            }
            peers.push_back(Peer {
                stream,
                data: vec![],
                end: Instant::now() + RECEIVE,
            });
        }
    }

    fn dispatch(self: &Arc<Self>, mut peer: Peer, jobs: &mut Jobs, waiting: &mut VecDeque<Peer>) {
        let (lane, slots) = lane(peer.data[4]);
        // Those that wait come first.
        if (lane != HOOK || waiting.is_empty()) && free(jobs, lane, slots) {
            return self.start(peer, lane, jobs);
        }
        // A hook has one try, and with it goes what a session is told, or that
        // it was told (032-1015). Anyone else asks again.
        if lane == HOOK && waiting.len() < WAITING {
            return waiting.push_back(peer);
        }
        // Never wait for a reader on the accept thread.
        let busy = message::response(&self.token, Err(Refusal::Busy));
        let _ = peer
            .stream
            .write_all(&frame(&busy, 512).expect("fixed refusal"));
    }
    /// Give each free place to the call that has waited longest. A client that
    /// reached its limit has hung up.
    fn seat(self: &Arc<Self>, waiting: &mut VecDeque<Peer>, jobs: &mut Jobs) -> io::Result<()> {
        if waiting.is_empty() {
            return Ok(());
        }
        // macOS tells a hang-up only to who asks for something, and with
        // POLLOUT not for a client that ended only its sending side.
        let ask = |p: &Peer| sys::interest(&p.stream, libc::POLLOUT);
        let mut fds: Vec<_> = waiting.iter().map(ask).collect();
        sys::poll(&mut fds, Some(Instant::now()))?;
        let mut there = fds.iter().map(|fd| fd.revents & !libc::POLLOUT == 0);
        waiting.retain(|_| there.next() == Some(true));
        while !waiting.is_empty() && free(jobs, HOOK, HOOKS) {
            self.start(waiting.pop_front().unwrap(), HOOK, jobs);
        }
        Ok(())
    }
    fn start(self: &Arc<Self>, peer: Peer, lane: u8, jobs: &mut Jobs) {
        let desk = self.clone();
        let job = thread::Builder::new()
            .name("clone-call".into())
            .spawn(move || {
                // A malformed frame, a missed deadline or a gone client ends this call only.
                let _ = desk.run(peer);
            });
        if let Ok(job) = job {
            jobs.push((lane, job))
        }
    }
    fn run(&self, mut peer: Peer) -> io::Result<()> {
        let tag = peer.data[4];
        let (request, end) = super::Request::decode(
            tag,
            &transport::parse(&peer.data[5..])?,
            self.scratch.clone_id(),
            &self.token,
        )?;
        drop(peer.data);
        let expected = message::Expected::for_request(&request);
        let waits = request.waits();
        if let Some(root) = request.hook_root() {
            self.scratch.validate_root(root)?;
        }
        check(end)?;
        // Only validation intents, their withdrawal and the end of a start are
        // answered outside Ready.
        let reply = if let super::Request::Intend { settings, hook } = request {
            self.intake.admit(settings, hook, Instant::now())
        } else if let Some((root, end)) = request.shell_end()
            && self.intake.withdraw(root, end)
        {
            // No consumer was opened by a pending validation intent.
            squeal_hooks::LifecycleReply::Miss
                .encode()
                .map_err(Refusal::from)
        } else if tag == message::ABANDON {
            // Never the service's: what serves has worktrees of its own.
            if self.intake.abandon() {
                Ok(squeal_json::object! {"drained" => true})
            } else {
                Err(Refusal::Conflict)
            }
        } else if Lifecycle::load(&self.state) != Lifecycle::Ready {
            Err(Refusal::Unavailable)
        } else {
            self.handler.handle(request, end).and_then(|value| {
                expected.validate(&value)?;
                Ok(value)
            })
        };
        if tag == message::SHUTDOWN && matches!(reply, Ok(squeal_json::Value::Object(_))) {
            self.state.store(Lifecycle::Stopping as u8, SeqCst);
        }
        check(end)?;
        let left = waits.zip(reply.as_ref().ok().and_then(left_behind));
        let max = if tag == message::STATUS {
            32768
        } else {
            transport::MAX_REPLY
        };
        let data = frame(&message::response(&self.token, reply), max)
            .or_else(|_| frame(&message::response(&self.token, Err(Refusal::TooLarge)), 512))?;
        transport::write(&mut peer.stream, &data, end.min(Instant::now() + WRITE))?;
        if let Some(((root, registration), wait)) = left
            && sys::spare(&peer.stream)
        {
            self.handler.hold(&root, &registration, &wait, peer.stream);
        }
        Ok(())
    }
}

/// The wait that a hook's answer leaves behind.
fn left_behind(reply: &squeal_json::Value) -> Option<squeal_hooks::WaitId> {
    match squeal_hooks::Reply::decode(reply) {
        Ok(squeal_hooks::Reply::Pending { wait, .. }) => Some(wait),
        _ => None,
    }
}

const HOOK: u8 = 0;

/// Calls of one lane take no place of another, and how many places it has.
fn lane(tag: u8) -> (u8, usize) {
    match tag {
        tag if message::hook(tag) => (HOOK, HOOKS),
        message::STATUS => (1, 4),
        message::SHUTDOWN | message::ABANDON => (2, 1),
        message::STATS | message::FILES => (3, 4),
        // Commands, some of which wait here for two minutes.
        _ => (4, 8),
    }
}

fn free(jobs: &mut Jobs, lane: u8, slots: usize) -> bool {
    jobs.retain(|(_, job)| !job.is_finished());
    jobs.iter().filter(|(l, _)| *l == lane).count() < slots
}
