//! A call pins the Ready daemon and its engine (or confirmed absence) across
//! the stamped lifecycle and admission. No private child, rebind or replay,
//! except once when an engine took the place of that absence (`follow`).
mod handoff;
mod late_end;
use super::hung;
use crate::{
    daemon::settings,
    lifecycle::take_over,
    serving::{AGAIN, FULL, when_free},
};
use squeal_daemon::{
    consumers::{Key, Look},
    invocation::{
        Admission, Entry, Prepared, Provider,
        native::{self, Target},
        plan::{self, Plan},
    },
    launch,
    lifecycle::{self, OpenPrior, OpenTarget},
    scratch::Scratch,
    session_roots::LiveRoots,
    socket::{
        self, BindPhase, Intended, Lifecycle as Greeting, OpenCheck, Pong, Request, Settings,
        native::{Operation, Prior, Stamp},
    },
    waiter_lock::{self, Told},
};
use squeal_hooks::{
    Event, Generation, Harness, Hook, Lifecycle, LifecycleReply, Origin,
    shell::{Call, Fault, Input, Location},
};
use squeal_json::JsString;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    cell::RefCell,
    ops::ControlFlow,
    path::Path,
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

const MISS: Fault = Fault("hook unavailable");
/// Its end, or a newer start of the same session, came between two tries.
const GONE: Fault = Fault("the session ended meanwhile");
const CONFLICT: Fault = Fault("hook unavailable: registration or validation settings conflict");
/// The longest a hook looks for its daemon, whatever its own deadline.
pub(super) const CONNECT: Duration = Duration::from_secs(2);
/// SessionStart's reserve inside its unchanged deadline for one intent to a
/// clone still Starting (032 D16). A healthy launch never reaches it. Also what
/// a hook keeps for its answer when it waits to store its route (032-540).
pub(super) const HANDOFF: Duration = Duration::from_millis(150);
/// The longest a tool call looks for the stable's daemon to leave (032-769). A
/// session start waits as long as it can.
const LEAVE: Duration = Duration::from_millis(200);
type Result<T> = std::result::Result<T, Fault>;

pub(super) struct Client<'a> {
    pub roots: &'a RefCell<LiveRoots>,
    pub cwd: &'a Path,
    pub origin: Instant,
    pub waiter: Option<handoff::Waiter>,
    /// A version mismatch on a tool call or start, or a startup refusal.
    pub other: Option<String>,
    /// The daemon that hangs beside this call (032-902).
    pub hung: Option<launch::Hung>,
    /// Whether the daemon that this call asked has an engine for the worktree.
    pub engine: bool,
    /// A Starting daemon confirmed that it is preparing the old store.
    pub preparing: bool,
    /// This start met another version, a daemon that hangs or one that is
    /// full, and the session was told once. Or the session ended meanwhile.
    pub known: bool,
    /// The name of what keeps this session out as long as the daemon has its
    /// settings, when this start is the one that says so.
    pub differs: Option<String>,
    /// What this call says as the only one, until its output is written.
    pub told: Option<(Scratch, Key, Told)>,
    pub tried: Tried,
    /// What stood when this start began, whatever its tries met since.
    pub since: Option<Look>,
    /// The turn that a slow Stop waits for.
    pub slow: Option<Stamp>,
}

/// A JS host's binding: an engine, or this server's exact History epoch.
pub(super) enum Bound {
    Engine(String),
    History(String),
}

/// 032-384: never Register here. Without an engine on this Ready owner, its
/// tag 17 decides the stop with the literal settings and either registers
/// under the reservation or returns History. Every refusal is a miss.
pub(super) fn bind(
    scratch: Scratch,
    root: &str,
    harness: Harness,
    phase: BindPhase,
    end: Instant,
) -> Result<(Pong, Bound)> {
    let session = Session::connect_at(scratch, root, end)?;
    let leave = match phase {
        BindPhase::Open => end - 2 * HANDOFF,
        _ => end.min(Instant::now() + LEAVE),
    };
    if phase != BindPhase::End && session.kept_out(root, leave).is_some() {
        return Err(MISS);
    }
    if let Some(id) = session.engine {
        return Ok((session.owner, Bound::Engine(id)));
    }
    let request = Request::Bind {
        settings: session.settings,
        harness,
        phase,
    };
    let data = socket::call(&session.scratch, &session.owner, &request, end)
        .map_err(|_| MISS)?
        .map_err(|_| MISS)?;
    let bound = match (data["registration"].as_str(), data["history"].as_str()) {
        (Some(id), None) if socket::lower_hex(id, 32) => Bound::Engine(id.into()),
        (None, Some(epoch))
            if epoch
                .strip_prefix('h')
                .is_some_and(|hex| socket::lower_hex(hex, 32)) =>
        {
            Bound::History(epoch.into())
        }
        _ => return Err(MISS),
    };
    Ok((session.owner, bound))
}

/// What the last Open of this call left behind.
#[derive(Default)]
pub(super) enum Tried {
    /// No registration by this call.
    #[default]
    Nothing,
    Opened(Generation),
    /// Its answer got lost, or a refusal that can come after the write.
    Unsure,
}

struct Session {
    scratch: Scratch,
    owner: Pong,
    settings: Settings,
    engine: Option<String>,
    /// The prior that the last Open was refused for.
    refused: Option<OpenPrior>,
}

impl Session {
    fn connect(scratch: Scratch, request: &Admission<'_>) -> Result<Self> {
        let end = request.by().min(Instant::now() + CONNECT);
        Self::connect_at(scratch, &request.call().at.root, end)
    }
    fn mismatch(scratch: &Scratch, request: &Admission<'_>, e: &std::io::Error) -> Option<String> {
        let other = socket::OtherVersion::of(e)?;
        if !hung::speaks(request.call().event) {
            return None;
        }
        let key = plan::key(request.call()).ok()?;
        waiter_lock::tell_other(scratch, &key, &other.0.incarnation)
            .ok()?
            .then(|| other.to_string())
    }
    /// `connect` for a call that can say that the daemon hangs.
    fn heard(
        scratch: Scratch,
        request: &Admission<'_>,
        hung: &mut Option<launch::Hung>,
        other: &mut Option<String>,
    ) -> Result<Self> {
        let end = request.by().min(Instant::now() + CONNECT);
        let root = &request.call().at.root;
        let settings = settings(Path::new(root)).map_err(|_| MISS)?;
        let look = end.checked_sub(HANDOFF).unwrap_or(end);
        let owner = launch::ensure_live_or_hung(&scratch, end, None, look)
            .map_err(|e| {
                *hung = launch::Hung::of(&e).cloned();
                *other = Self::mismatch(&scratch, request, &e);
                MISS
            })?
            .map_err(|_| MISS)?;
        Self::connected(scratch, root, settings, owner, end)
    }
    fn connect_at(scratch: Scratch, root: &str, end: Instant) -> Result<Self> {
        let settings = settings(Path::new(root)).map_err(|_| MISS)?;
        let owner = launch::ensure_live(&scratch, end).map_err(|_| MISS)?;
        Self::connected(scratch, root, settings, owner, end)
    }
    /// SessionStart: the normal launch or join, except that a clone still
    /// Starting near the deadline gets one validation intent instead of a
    /// silent miss. `None` means accepted: no consumer or vote.
    fn start(
        scratch: Scratch,
        request: &Admission<'_>,
        other: &mut Option<String>,
        hung: &mut Option<launch::Hung>,
        preparing: &mut bool,
        known: &mut bool,
    ) -> Result<Option<Self>> {
        let end = request.by().min(Instant::now() + CONNECT);
        let root = &request.call().at.root;
        let mut refused = |e| {
            *hung = launch::Hung::of(&e).cloned();
            *known = hung.is_some() || socket::OtherVersion::of(&e).is_some();
            *other = if socket::OtherVersion::of(&e).is_some() {
                Self::mismatch(&scratch, request, &e)
            } else {
                launch::told(&e)
            };
            MISS
        };
        let settings = settings(Path::new(root)).map_err(&mut refused)?;
        // Leave time for the handoff and its answer on a busy first open.
        let at = end.checked_sub(3 * HANDOFF).unwrap_or(end);
        let live = if hung::speaks(request.call().event) {
            launch::ensure_live_or_hung(&scratch, end, Some(at), at)
        } else {
            launch::ensure_live_or_starting(&scratch, end, at)
        };
        let owner = match live.map_err(refused)? {
            Ok(owner) => owner,
            Err(starting) => {
                let intent = Request::Intend {
                    settings: settings.clone(),
                    hook: request.hook().clone(),
                };
                match socket::intend(&scratch, &starting, &intent, end) {
                    Ok(Ok(Intended::Accepted)) => return Ok(None),
                    Ok(Ok(Intended::Preparing)) => {
                        *preparing = true;
                        return Ok(None);
                    }
                    // Confirmed nonacceptance by this same incarnation.
                    Ok(Ok(Intended::Ready)) => Pong {
                        lifecycle: Greeting::Ready,
                        ..starting
                    },
                    // Refused or unknown: never resend, rebind or continue.
                    _ => return Err(MISS),
                }
            }
        };
        Self::connected(scratch, root, settings, owner, end).map(Some)
    }
    /// Ping and Stats only: whoever serves this clone now, never a launch.
    fn joined(scratch: Scratch, root: &str, end: Instant) -> Result<Option<Self>> {
        let owner = socket::ping(&scratch, end).map_err(|_| MISS)?;
        if owner.lifecycle != Greeting::Ready {
            return Ok(None);
        }
        let settings = settings(Path::new(root)).map_err(|_| MISS)?;
        Self::connected(scratch, root, settings, owner, end).map(Some)
    }
    fn connected(
        scratch: Scratch,
        root: &str,
        settings: Settings,
        owner: Pong,
        end: Instant,
    ) -> Result<Self> {
        let id = worktree_id_of_real_path(root);
        let locate = Request::Locate(settings.root.clone());
        let engine = loop {
            let stats = when_free(end, || socket::call(&scratch, &owner, &locate, end))
                .map_err(|_| MISS)?
                .map_err(|_| MISS)?;
            match launch::rows(&stats, &owner.incarnation, &id).map_err(|_| MISS)? {
                launch::Target::Settled(launch::Registration::Absent) => break None,
                launch::Target::Settled(launch::Registration::Active(engine)) => {
                    break Some(engine);
                }
                // Another call registers it at this moment (032-996).
                launch::Target::Starting
                | launch::Target::Settled(launch::Registration::Retiring(_))
                    if Instant::now() + AGAIN < end =>
                {
                    thread::sleep(AGAIN)
                }
                _ => return Err(MISS),
            }
        };
        Ok(Self {
            scratch,
            owner,
            settings,
            engine,
            refused: None,
        })
    }
    /// Why the stable's daemon still serves this worktree at `end`, if it does.
    fn kept_out(&self, root: &str, end: Instant) -> Option<String> {
        if self.engine.is_some() {
            return None;
        }
        take_over(root, end)
    }
    fn client(&self, deadline: Instant) -> native::Client {
        native::Client {
            scratch: self.scratch.clone(),
            settings: self.settings.clone(),
            anchor: self.settings.root.clone(),
            dev: Default::default(),
            target: Target::Ready(self.owner.clone()),
            deadline,
        }
    }
    fn prelude(&self, request: &Admission<'_>, op: Operation) -> Result<(bool, Option<Stamp>)> {
        self.client(request.by())
            .prelude_ready(op, request.hook().clone(), request.entry().cancelled)
            .map_err(|error| match error {
                native::Error::Refused(socket::Refusal::Conflict) => CONFLICT,
                _ => MISS,
            })
    }
    fn preflight(&self, request: &Admission<'_>) -> Result<(bool, Option<Stamp>)> {
        self.prelude(request, Operation::preflight(self.engine.clone()))
    }
    fn register(&mut self, by: Instant) -> Result<()> {
        let request = Request::Register {
            settings: self.settings.clone(),
            replace: None,
        };
        let data = socket::call(&self.scratch, &self.owner, &request, by)
            .map_err(|_| MISS)?
            .map_err(|why| match why {
                socket::Refusal::Full => Fault(FULL),
                _ => MISS,
            })?;
        let id = data["registration"]
            .as_str()
            .filter(|s| socket::lower_hex(s, 32))
            .ok_or(MISS)?;
        if self
            .engine
            .as_deref()
            .is_some_and(|previous| previous != id)
        {
            return Err(MISS);
        }
        self.engine = Some(id.into());
        Ok(())
    }
    /// None: a conflict, usually because the prior no longer holds.
    fn open(
        &self,
        request: &Admission<'_>,
        origin: Origin,
        prior: OpenPrior,
        tried: &mut Tried,
    ) -> Result<Option<(Generation, bool)>> {
        let target = self
            .engine
            .as_deref()
            .map_or(OpenTarget::Inactive { history: None }, OpenTarget::Engine);
        let h = request.hook();
        let hook = Hook {
            harness: h.harness,
            session: h.session.clone(),
            agent: h.agent.clone(),
            action: Lifecycle::Open {
                process: request.entry().process.clone(),
                origin,
            },
        };
        // Safe to send again: its prior refuses a second registration.
        let reply = when_free(request.by(), || {
            let check = OpenCheck::new(target, prior.clone());
            let owner = Some(&self.owner);
            let (hook, by) = (hook.clone(), request.by());
            lifecycle::open_seeded(&self.scratch, &self.settings, owner, check, hook, by)
                .map(|(_, reply)| reply)
        });
        let (g, kept) = match reply {
            Ok(Ok(LifecycleReply::Opened(g))) => (g, false),
            Ok(Ok(LifecycleReply::Kept(g))) => (g, true),
            // Neither of the two wrote anything.
            Ok(Err(socket::Refusal::Conflict)) => return Ok(None),
            Ok(Err(socket::Refusal::Busy)) => return Err(Fault("registration unavailable")),
            other => {
                *tried = Tried::Unsure;
                return Err(other.map_or(MISS, |_| Fault("registration unavailable")));
            }
        };
        *tried = Tried::Opened(g.clone());
        Ok(Some((g, kept)))
    }

    /// `since`: a start opens nothing for a session that has ended since then.
    fn prepare(
        mut self,
        request: Admission<'_>,
        tried: &mut Tried,
        since: Option<&Look>,
    ) -> Result<Option<Prepared>> {
        let mut paired = None;
        let (eligible, prior) = match plan::plan(&self.scratch, &self.settings, &request, true)? {
            None => return Ok(None),
            Some(Plan::Open(origin, Some(prior))) => {
                // An end after this one makes the daemon refuse the prior.
                if let Some(since) = since
                    && plan::ended(&self.scratch, request.call(), since)?
                {
                    return Err(GONE);
                }
                // To open again would bring a session back that has ended.
                if let Tried::Opened(mine) = tried
                    && !matches!(&prior, OpenPrior::Present(now) if now.generation == *mine)
                {
                    return Err(GONE);
                }
                let (eligible, stamp) = self.preflight(&request)?;
                let expected = match &prior {
                    OpenPrior::Present(stamp) => Some(stamp),
                    _ => None,
                };
                if stamp.as_ref() != expected {
                    return Err(MISS);
                }
                // Any registration in this worktree moves what a prior compares,
                // so sessions that start together refuse each other (032-593).
                // Each time one of them got in: read again, until the deadline.
                // The same prior twice is another conflict, and that one stays.
                if self.refused.as_ref() == Some(&prior) {
                    return Err(Fault("registration unavailable"));
                }
                paired = self.open(&request, origin, prior.clone(), tried)?;
                if paired.is_none() {
                    self.refused = Some(prior);
                    return self.prepare(request, tried, since);
                }
                (eligible, Prior::Paired)
            }
            Some(Plan::Open(_, None)) => return Err(MISS),
            Some(Plan::Leave(expected)) => {
                let (_, marked) = self.prelude(
                    &request,
                    Operation::Leave {
                        engine: self.engine.clone(),
                        expected: expected.clone(),
                    },
                )?;
                let marked = marked.ok_or(MISS)?;
                if marked.generation != expected.generation
                    || marked.turn != expected.turn
                    || marked.leave.is_none()
                {
                    return Err(MISS);
                }
                let (eligible, stamp) = self.preflight(&request)?;
                if stamp != Some(expected) {
                    return Err(MISS);
                }
                (eligible, Prior::Expected(marked))
            }
            Some(Plan::Direct(prior)) => {
                // A prompt or Before normally needs no engine. After giving
                // up a watch it is also the first chance to see a missed edit.
                let eligible = self.engine.is_none()
                    && crate::status_wait::look::unlooked(&self.settings.root)
                    && self.preflight(&request)?.0;
                (eligible, prior)
            }
            Some(Plan::CheckLaunch) => {
                let (eligible, stamp) = self.preflight(&request)?;
                (eligible, stamp.map_or(Prior::Missing, Prior::Expected))
            }
        };
        // Preflight checks the worktree stop policy before starting validation.
        if eligible {
            self.register(request.by())?;
        }
        let (generation, kept) = paired.map_or((None, false), |(g, k)| (Some(g), k));
        let client = self.client(request.by());
        request
            .admit_ready(client, self.engine, prior, generation, kept)
            .map(Some)
    }
}

impl Client<'_> {
    /// `squeal start` first lifts the stop and then registers the worktree. The
    /// resting root that this call spoke to refuses its next step from the first
    /// moment on (032-996). Nothing of the call was printed, so all of it starts
    /// again: on the engine that took over, or it registers one itself. When
    /// neither helps, the last refusal stays.
    fn follow(&mut self, request: Admission<'_>, mut why: Fault) -> Result<Option<Prepared>> {
        let start = matches!(request.call().event, Event::Start { .. });
        // A start that fails here still tells the session, inside its deadline.
        let (tries, request) = match start {
            true => (1, request.sparing(HANDOFF)),
            false => (3, request),
        };
        let at = request.call().at;
        let end = request.by().min(Instant::now() + CONNECT);
        for _ in 0..tries {
            // The session may be registered, and may have ended since.
            if start && matches!(self.tried, Tried::Unsure) {
                break;
            }
            thread::sleep(AGAIN);
            let layout = self.roots.borrow_mut().lookup(at).map_err(|_| why)?;
            let Ok(Some(session)) = Session::joined(layout, &at.root, end) else {
                break;
            };
            self.engine = session.engine.is_some();
            let request = request.clone();
            let step = match self.slow.clone() {
                // Only the turn that it waits for.
                Some(stamp) => handoff::admit(request, session, stamp, None).map(Some),
                None => {
                    if start {
                        self.look(&session.scratch, &request);
                    }
                    session.prepare(request, &mut self.tried, self.since.as_ref())
                }
            };
            match step {
                Err(e) if (!self.engine || start) && ![FULL, GONE.0].contains(&e.0) => why = e,
                done => return done,
            }
        }
        Err(why)
    }

    /// What this call marked as told, if it says it.
    fn owes(&self) -> Option<Told> {
        if self.differs.is_some() {
            return Some(Told::Differs);
        }
        Some(match self.other.as_deref()? {
            FULL => Told::Full,
            _ => Told::Other,
        })
    }

    /// Before the first question to the daemon, or as soon as there is a store.
    fn look(&mut self, scratch: &Scratch, request: &Admission<'_>) {
        if self.since.is_none() {
            self.since = plan::look(scratch, request.call()).ok();
        }
    }

    fn start(&mut self, request: Admission<'_>, layout: Scratch) -> Result<Option<Prepared>> {
        self.look(&layout, &request);
        let session = Session::start(
            layout,
            &request,
            &mut self.other,
            &mut self.hung,
            &mut self.preparing,
            &mut self.known,
        )?;
        let Some(session) = session else {
            return Ok(None);
        };
        // The registration after it needs its time too.
        let end = request.by() - 2 * HANDOFF;
        self.other = session.kept_out(&request.call().at.root, end);
        if self.other.is_some() {
            return Err(MISS);
        }
        self.look(&session.scratch, &request);
        session.prepare(request, &mut self.tried, self.since.as_ref())
    }

    fn enter(&mut self, request: Admission<'_>, layout: Scratch) -> Result<Option<Prepared>> {
        let call = request.call();
        let wait = match call.event {
            Event::Wait { timeout_ms } => {
                let wait = Duration::from_millis(u64::from(*timeout_ms));
                let key = plan::key(call)?;
                let lock = match waiter_lock::attempt(&layout, &key).map_err(|_| MISS)? {
                    ControlFlow::Break(lock) => lock,
                    ControlFlow::Continue(busy) => {
                        return self.overlap(layout, request, busy, wait);
                    }
                };
                self.waiter = Some(handoff::Waiter::new(
                    lock,
                    request.by().min(self.origin + wait),
                ));
                wait
            }
            Event::StopSlow { .. } => Duration::ZERO,
            Event::Start { .. } => {
                let again = request.clone();
                return self.start(request, layout).or_else(|why| {
                    if [FULL, GONE.0].contains(&why.0) || self.other.is_some() || self.known {
                        return Err(why);
                    }
                    // Nothing was printed, so all of it starts again, unless
                    // that could register the session twice (032-1232).
                    self.follow(again, why)
                });
            }
            _ => {
                let session = if hung::speaks(call.event) {
                    Session::heard(layout, &request, &mut self.hung, &mut self.other)?
                } else {
                    Session::connect(layout, &request)?
                };
                self.engine = session.engine.is_some();
                let end = request.by().min(Instant::now() + LEAVE);
                if session.kept_out(&call.at.root, end).is_some() {
                    return Err(MISS);
                }
                let again = (!self.engine).then(|| request.clone());
                return session.prepare(request, &mut self.tried, None).or_else(
                    |why| match again {
                        Some(request) if why.0 != FULL => self.follow(request, why),
                        _ => Err(why),
                    },
                );
            }
        };
        let until = request.by().min(Instant::now() + wait);
        let grace = until.min(Instant::now() + Duration::from_secs(10));
        loop {
            if request.entry().cancelled.load(Ordering::Acquire) {
                return Err(MISS);
            }
            if let Some(stamp) = plan::observed(&layout, call)? {
                let session = Session::connect(layout.clone(), &request);
                return self.enter_wait(request, layout, session, stamp);
            }
            if Instant::now() >= grace {
                // Only confirmed absence after registration grace permits
                // removing the waiter marker. A timeout is not departure.
                if grace < until
                    && Instant::now() < until
                    && plan::observed(&layout, call)?.is_none()
                {
                    self.waiter
                        .take()
                        .ok_or(MISS)?
                        .lock
                        .release(true)
                        .map_err(|_| MISS)?;
                }
                return Ok(None);
            }
            thread::sleep(
                grace
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(100)),
            );
        }
    }
}

/// None: the refusal had another reason, which the next call can find gone.
fn differs(layout: &Scratch, root: &str, by: Instant) -> Option<String> {
    let owner = socket::ping(layout, by).ok()?;
    let ask = Request::Differs(settings(Path::new(root)).ok()?);
    let reply = when_free(by, || socket::call(layout, &owner, &ask, by));
    let name = reply.ok()?.ok()?["differs"].as_str()?.to_owned();
    Some(name)
}

impl Provider for Client<'_> {
    fn entry_cwd(&self) -> Option<&Path> {
        Some(self.cwd)
    }
    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>> {
        let call = request.call();
        let layout = self.roots.borrow_mut().lookup(call.at).map_err(|e| {
            if matches!(call.event, Event::Start { .. }) {
                self.other = launch::told(&e);
            }
            MISS
        })?;
        // First of all, so that a hook which runs out of time still counts.
        if !late_end::at_stop(call.event) {
            late_end::keep_going(call, &layout);
        }
        let Event::Wait { timeout_ms } = call.event else {
            let answer = self.enter(request.clone(), layout.clone());
            self.known |= answer
                .as_ref()
                .is_err_and(|why| [FULL, GONE.0].contains(&why.0));
            if answer.as_ref().is_err_and(|why| why.0 == CONFLICT.0)
                && matches!(call.event, Event::Start { .. })
                && hung::speaks(call.event)
                && let Some(name) = differs(&layout, &call.at.root, request.by() - HANDOFF)
            {
                match waiter_lock::tell_differs(&layout, &plan::key(call)?) {
                    Ok(false) => self.known = true,
                    _ => self.differs = Some(name),
                }
            }
            if matches!(answer, Err(Fault(FULL)))
                && hung::speaks(call.event)
                && waiter_lock::tell_full(&layout, &plan::key(call)?).unwrap_or(false)
            {
                self.other = Some(FULL.into());
            }
            return answer;
        };
        let wait = Duration::from_millis(u64::from(*timeout_ms));
        let until = request.by().min(self.origin + wait);
        let recorder = late_end::start(&request, &layout, self.origin, until);
        let prepared = self.enter(request, layout);
        // A waiter that is not needed still owes this Stop its end. One that
        // waits sees that end by itself, and its exit is the recorder's too.
        if !matches!(prepared, Ok(Some(_)))
            && let Some(recorder) = recorder
        {
            // Not under the lock: the next Stop's waiter has only a second.
            self.waiter = None;
            let _ = recorder.join();
        }
        prepared
    }
    fn speaking(&mut self, call: &Call<'_>) {
        if late_end::at_stop(call.event)
            && let Ok(layout) = self.roots.borrow_mut().lookup(call.at)
        {
            late_end::keep_going(call, &layout);
        }
    }
    fn went_on(&self, call: &Call<'_>) -> bool {
        // Any waiter of that turn, not only the one which recorded its end.
        let pinned = self.waiter.as_ref().and_then(|w| w.pinned.as_ref());
        pinned.is_some_and(|(scratch, stamp)| {
            plan::key(call)
                .is_ok_and(|key| waiter_lock::went_on_after_late_end(scratch, &key, stamp.turn))
        })
    }
    fn resume(&mut self, request: Admission<'_>) -> Result<Option<Prepared>> {
        if matches!(request.call().event, Event::Wait { .. }) {
            return self.resume_wait(request);
        }
        if self.engine {
            return Err(MISS);
        }
        self.follow(request, MISS)
    }
    fn absent(&mut self) -> Option<JsString> {
        let refused = || launch::told(&self.roots.borrow_mut().take_refused()?);
        let why = self.other.take().or_else(refused)?;
        Some(format!("SQUEAL · not running: {why}").into())
    }
    fn daemon_news(&mut self, call: &Call<'_>, answered: bool) -> Option<JsString> {
        if answered && matches!(call.event, Event::Start { .. }) {
            return (self.preparing && hung::speaks(call.event)).then(|| {
                "SQUEAL · Preparing the old store once; no test has been checked yet.".into()
            });
        }
        if !answered && let Some(what) = self.owes() {
            let layout = self.roots.borrow_mut().lookup(call.at).ok();
            self.told = layout.and_then(|at| Some((at, plan::key(call).ok()?, what)));
        }
        if !answered
            && !matches!(call.event, Event::Start { .. })
            && let Some(why) = self.other.take()
        {
            return Some(format!("SQUEAL · not running: {why}").into());
        }
        let news = hung::news(self, call, answered);
        let start = matches!(call.event, Event::Start { .. }) && hung::speaks(call.event);
        if news.is_some() || !start || self.known || self.other.is_some() {
            return news;
        }
        let status = format!("`{} status` shows", call.command);
        let line = if let Some(name) = self.differs.take() {
            format!(
                "SQUEAL · No results in this session: `{name}` differs here from what this worktree's daemon runs with, and test results depend on it. Run your tests yourself; {status} the daemon's results."
            )
        } else {
            // The daemon refused it or did not answer.
            format!(
                "SQUEAL · No results at this start: the daemon did not take the call. Your next tool call asks again; {status} the results now."
            )
        };
        Some(line.into())
    }
    fn unheard(&mut self) {
        if let Some((layout, key, what)) = self.told.take() {
            let _ = waiter_lock::untell(&layout, &key, what);
        }
    }
    fn end_session(&mut self, input: &Input, locations: &[Location], entry: &Entry) -> Result<()> {
        if input.agent.is_some() {
            return Err(MISS);
        }
        for at in locations {
            let layout = self.roots.borrow_mut().lookup(at).map_err(|_| MISS)?;
            let owner = socket::ping(&layout, entry.deadline).map_err(|_| MISS)?;
            let hook = Hook {
                harness: entry.options.harness,
                session: input.session.clone(),
                agent: "main".into(),
                action: Lifecycle::EndSession { generation: None },
            };
            let request = Request::HookLifecycle {
                root: at.root.clone().into(),
                hook,
            };
            let result = socket::call(&layout, &owner, &request, entry.deadline)
                .map_err(|_| MISS)?
                .map_err(|_| MISS)?;
            if !matches!(
                LifecycleReply::decode(&result),
                Ok(LifecycleReply::Ended(1) | LifecycleReply::Miss)
            ) {
                return Err(MISS);
            }
        }
        Ok(())
    }
}
