//! Private, development-only clone transport. See NOTES.md for the service boundary.

mod client;
mod desk;
mod intake;
mod message;
pub mod native;
mod open;
pub(crate) mod remote;
pub use open::OpenCheck;
mod owner;
pub mod pair;
pub(crate) mod selection;
mod sys;
mod transport;

pub use crate::primitives::lower_hex;
use crate::{VERSION, launch::ServerGuard, scratch::Scratch};
pub use client::{Intended, OtherVersion, call, intend, listens, ping, ping_any, shutdown_deleted};
pub(crate) use client::{Line, Ungreeted, call_on_line, ping_or};
pub use intake::{Intent, LIFETIME as INTENT_LIFETIME, MAX_BYTES as MAX_INTENT_BYTES, MAX_INTENTS};
use squeal_hooks::{LifecycleReply, WaitId};
use squeal_json::{Value, array};
use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering::SeqCst},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
pub(crate) use transport::MAX_REPLY;

/// Maximum budget for a probe or call, including connect and transfer.
pub const MAX_WAIT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lifecycle {
    Starting,
    Ready,
    Stopping,
}

impl Lifecycle {
    fn load(state: &AtomicU8) -> Self {
        match state.load(SeqCst) {
            0 => Self::Starting,
            1 => Self::Ready,
            _ => Self::Stopping,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pong {
    pub version: String,
    pub clone_id: String,
    pub incarnation: String,
    pub lifecycle: Lifecycle,
}

/// Explicit session inputs. Never derive Debug or include these in diagnostics.
#[derive(Clone, Eq)]
pub struct Settings {
    pub root: PathBuf,
    pub home: PathBuf,
    pub git: PathBuf,
    pub node: PathBuf,
    pub bundle: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
}

// PathBuf equality normalizes some spellings. HOME, execPath and PATH
// construction can expose the exact spelling even at the same inode.
impl PartialEq for Settings {
    fn eq(&self, other: &Self) -> bool {
        self.root.as_os_str() == other.root.as_os_str()
            && self.home.as_os_str() == other.home.as_os_str()
            && self.git.as_os_str() == other.git.as_os_str()
            && self.node.as_os_str() == other.node.as_os_str()
            && self.bundle.as_os_str() == other.bundle.as_os_str()
            && self.env == other.env
    }
}

/// A benchmark poll. Empty paths select every key. Only the first poll forces discovery.
#[derive(Clone, Default)]
pub struct Checkpoint {
    pub files: std::collections::BTreeSet<String>,
    pub wait: bool,
    pub refresh: bool,
    pub selection: bool,
    pub analysis: bool,
    /// Also the keys of its queued and running files, for a status report.
    pub queue: bool,
    /// The number that `Request::Refresh` gave this caller for a comparison at
    /// rest. Only a read with it sees those results, until something moves.
    pub rest: Option<i64>,
}

impl Checkpoint {
    /// The read behind one status report. It asks for no work.
    pub fn report() -> Self {
        Self {
            queue: true,
            ..Default::default()
        }
    }
}

/// A run without its files: nothing is listed before a pool is bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    All { fast: bool, force: bool },
    Group(String),
    Paths { group: String, paths: Vec<String> },
}

/// Explicit CLI actions that a benchmark checkpoint cannot express.
#[derive(Clone)]
pub enum Explicit {
    /// An explicit run may start an on-demand remote before listing files. One
    /// of a whole lane says which (`fast`), as its checkpoint comes only after
    /// the listing.
    Wake(Option<bool>),
    /// A run was refused while no pool was free. It starts once one is (026
    /// D21.4). The reply's `kept` says whether it will.
    Keep(Kept),
    /// A local run before the first listing. Claim hands it back to the
    /// waiting client; without that handoff the daemon runs it itself.
    Reserve(Kept),
    Claim(String),
    /// A bounded slice of the ordered inventory at this exact revision.
    Page {
        revision: i64,
        offset: u32,
        /// As in `Checkpoint`.
        rest: Option<i64>,
    },
    /// An independent all-files checkpoint with ignored-read observation.
    Warmup(i64),
    /// Durable run-all request. `fast` is an explicit lane, never inferred from its size.
    Checkpoint {
        revision: i64,
        withdrawals: i64,
        fast: bool,
        force: bool,
    },
    Force(Vec<TestFileRef>),
    /// A request follows its files to the keys they have now. Runs that were
    /// refused before still count (032-697).
    Again(Vec<TestFileRef>),
    /// A named wait's source readers (011 C15, 024 D1): move up fast work
    /// already queued at this revision and key; `release` also ends
    /// catch-up's quiet wait. Never enqueues, asks a run or opens a group's
    /// moment, so it grants no authority a queued file lacked.
    MoveUp {
        revision: i64,
        files: Vec<(TestFileRef, String)>,
        release: bool,
    },
    /// Whether one of these files is still queued or running at this revision
    /// and key. A wait asks it between two full looks (032-642).
    /// Each of them counts as asked for from then on, so a wait without names
    /// asks with none: it hears only whether a look can prove anything now.
    /// The key can be `squeal_engine::ANY_KEY`.
    Holding {
        revision: i64,
        files: Vec<(TestFileRef, String)>,
    },
    Lint {
        group: String,
        paths: Vec<String>,
    },
    Retries,
    /// A request without `--force` comes: look in the store for results that
    /// its files can take (032-1024). The reply's `listing` says whether they
    /// are being listed for that, so the inventory has to be read again.
    Stored,
}

/// One request per connection. `files` opts in to individual observations.
pub enum Request {
    /// A status call, only to the clone already running. Never lift a stop.
    Resume {
        settings: Settings,
    },
    Register {
        settings: Settings,
        replace: Option<String>,
    },
    Status {
        root: PathBuf,
        registration: String,
        files: bool,
    },
    Refresh {
        root: PathBuf,
        registration: String,
        files: bool,
        /// A worktree at rest compares with the disk and wakes nothing, if that
        /// is proof (032-1264). The observation then has `rest`.
        rest: bool,
    },
    /// A `Refresh` with `rest` of a status that names test files. An edit's own
    /// tests are listed and run before the rest: as soon as each of these is one
    /// of them with a current result, the reply has their `files` and is not
    /// `ready` (032-1362). Otherwise it is the reply to that `Refresh`, with the
    /// `files` of these names as they are after its comparison (032-1395).
    /// `waits`: for their results, so they start before what else is queued
    /// (032-1377). A status without `--wait` changes no order.
    Look {
        root: PathBuf,
        registration: String,
        names: Vec<String>,
        waits: bool,
    },
    /// The last question of a status: the files of these names after a comparison with
    /// the disk. A name can be a source or a folder too: the `files` are all that it
    /// selects, or null if that is not known or too much. This waits for no listing: it
    /// is refused as busy if one goes on or has to follow (032-1396).
    Last {
        root: PathBuf,
        registration: String,
        names: Vec<String>,
    },
    Run {
        root: PathBuf,
        registration: String,
        files: Vec<TestFileRef>,
        promote_ms: u32,
    },
    Explicit {
        root: PathBuf,
        registration: String,
        action: Explicit,
    },
    Unregister {
        root: PathBuf,
        registration: String,
    },
    Hook {
        root: PathBuf,
        registration: String,
        hook: squeal_hooks::Hook,
    },
    HookLifecycle {
        root: PathBuf,
        hook: squeal_hooks::Hook<squeal_hooks::Lifecycle>,
    },
    /// Native pre-engine open. Settings are never part of the inner hook.
    HookOpen {
        settings: Settings,
        check: Box<OpenCheck>,
        hook: squeal_hooks::Hook<squeal_hooks::Lifecycle>,
    },
    /// Native-only admission, prelude or pinned history control (tag 12).
    Native {
        settings: Settings,
        op: native::Operation,
        hook: squeal_hooks::Hook,
    },
    /// Pinned clone envelope; the payload and reply carry the TS action.
    Remote {
        root: PathBuf,
        registration: String,
        payload: Value,
    },
    Checkpoint {
        root: PathBuf,
        registration: String,
        query: Checkpoint,
    },
    Stats,
    /// A caller about to use this root, not a clone-wide poll.
    Locate(PathBuf),
    /// What keeps a caller with these settings out of the root's engine or
    /// History: its name, never a value. Not a use of either (032-1232).
    Differs(Settings),
    /// Clone-wide, whoever is registered.
    Shutdown,
    /// 032-592: ends an owner that is still Starting (tag 20). One that serves
    /// refuses with `Conflict`, one that does not know the tag hangs up.
    Abandon,
    /// 032 D16: SessionStart's validation-only intent, accepted only while
    /// Starting. The hook is the original Prepare, for the existing Preflight.
    Intend {
        settings: Settings,
        hook: squeal_hooks::Hook,
    },
    /// 032-384, the Rust `hook bind` only (tag 17): this Ready owner's stop
    /// decision for a Pi or OpenCode root. Never sent by JS.
    Bind {
        settings: Settings,
        harness: squeal_hooks::Harness,
        phase: BindPhase,
    },
    /// 032-384, Pi and OpenCode on an exact History epoch (tag 18), the tag
    /// 9 analogue. Never redirected to or from an engine.
    HistoryHook {
        root: PathBuf,
        epoch: String,
        hook: squeal_hooks::Hook,
    },
    /// 032-384, Pi and OpenCode Open on an exact engine registration or
    /// History epoch (tag 19). Settings come from that binding.
    PinnedOpen {
        root: PathBuf,
        target: String,
        hook: squeal_hooks::Hook<squeal_hooks::Lifecycle>,
    },
}

/// The JS host's moment for `hook bind`. `End` never decides a stop or
/// registers validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindPhase {
    Open,
    Prepare,
    End,
}
impl BindPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Prepare => "prepare",
            Self::End => "end",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Open, Self::Prepare, Self::End]
            .into_iter()
            .find(|p| p.name() == s)
    }
}

impl Request {
    /// A poll of Claude's waiting hook, the only one that looks at its line.
    fn waits(&self) -> Option<(PathBuf, String)> {
        match self {
            Self::Hook {
                root,
                registration,
                hook,
            } if hook.harness == squeal_hooks::Harness::ClaudeCode
                && matches!(hook.action, squeal_hooks::Action::Poll(_)) =>
            {
                Some((root.clone(), registration.clone()))
            }
            _ => None,
        }
    }

    pub(crate) fn hook_root(&self) -> Option<&std::path::Path> {
        match self {
            Self::Hook { root, .. }
            | Self::HookLifecycle { root, .. }
            | Self::HistoryHook { root, .. }
            | Self::PinnedOpen { root, .. } => Some(root),
            Self::HookOpen { settings, .. }
            | Self::Native { settings, .. }
            | Self::Intend { settings, .. }
            | Self::Bind { settings, .. } => Some(&settings.root),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Busy,
    Unavailable,
    Invalid,
    NotRegistered,
    Conflict,
    TooLarge,
    Failed,
    /// All engine slots in this clone are occupied. Not transient socket contention.
    Full,
}

/// A service-owned, non-secret object or a closed error code. No error text on the wire.
pub type Reply = Result<Value, Refusal>;

pub trait Handler: Send + Sync + 'static {
    /// Check the deadline again before mutation. No waiting on another root's start.
    fn handle(&self, request: Request, deadline: Instant) -> Reply;
    /// The connection of an answered poll, which left `wait` behind. Who keeps
    /// it says that there can be no news yet, and drops it when there can.
    fn hold(
        &self,
        _root: &std::path::Path,
        _registration: &str,
        _wait: &WaitId,
        _line: UnixStream,
    ) {
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn check(end: Instant) -> io::Result<()> {
    let remaining = end.saturating_duration_since(Instant::now());
    if remaining > MAX_WAIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if remaining.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

/// Run once under exclusive lifetime. Reuse the wire validators and bounds,
/// but never send a local mutation through a second transport.
pub(crate) fn local_lifecycle(
    scratch: &Scratch,
    guard: &mut ServerGuard,
    request: Request,
    end: Instant,
    handle: impl FnOnce(&ServerGuard, Request) -> Result<LifecycleReply, Refusal>,
) -> io::Result<Result<LifecycleReply, Refusal>> {
    check(end)?;
    owner::check(scratch, guard.lifetime_file())?;
    let root = match &request {
        Request::HookLifecycle { root, .. } => root,
        Request::HookOpen { settings, .. } => &settings.root,
        _ => return Err(invalid()),
    };
    request.packet(scratch.clone_id(), guard.incarnation(), end)?;
    let expected = message::Expected::for_request(&request);
    scratch.validate_root(root)?;
    match sys::connect(&scratch.socket()?) {
        Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) => {}
        Err(e) => return Err(e),
    }
    check(end)?;
    let reply = handle(guard, request);
    check(end)?;
    if let Ok(value) = &reply {
        let encoded = match value.encode() {
            Ok(encoded) => encoded,
            Err(error) => return Ok(Err(error.into())),
        };
        expected.validate(&encoded).map_err(|_| invalid())?;
    }
    Ok(reply)
}

fn greeting(clone_id: &str, incarnation: &str, state: u8) -> Value {
    array![
        1,
        VERSION,
        clone_id,
        incarnation,
        match state {
            0 => "starting",
            1 => "ready",
            _ => "stopping",
        }
    ]
}

pub struct Server<'a> {
    owner: owner::Owner<'a>,
    state: Arc<AtomicU8>,
    intake: Arc<intake::Intake>,
    stop: Option<UnixStream>,
    thread: Option<JoinHandle<io::Result<()>>>,
    incarnation: String,
}

impl<'a> Server<'a> {
    /// Borrow the exclusive lifetime guard through socket cleanup. Call `ready`
    /// only after the service can handle work. The initial greeting is Starting.
    pub fn bind(
        scratch: &'a Scratch,
        lifetime: &'a File,
        handler: Arc<impl Handler>,
    ) -> io::Result<Self> {
        let incarnation = crate::primitives::random_hex()?;
        let state = Arc::new(AtomicU8::new(Lifecycle::Starting as u8));
        let (stop, wake) = UnixStream::pair()?;
        let (owner, listener) = owner::Owner::bind(scratch, lifetime)?;
        let intake = Arc::new(intake::Intake::new(state.clone()));
        let desk = desk::Desk::new(
            state.clone(),
            intake.clone(),
            scratch,
            &incarnation,
            handler,
        );
        let thread = thread::Builder::new()
            .name("clone-desk".into())
            .spawn(move || desk.serve(listener, wake))
            .inspect_err(|_| {
                let _ = owner.remove();
            })?;
        Ok(Self {
            owner,
            state,
            intake,
            stop: Some(stop),
            thread: Some(thread),
            incarnation,
        })
    }
    pub fn incarnation(&self) -> &str {
        &self.incarnation
    }
    pub(crate) fn preparing(&self, active: bool) {
        self.intake.preparing(active);
    }
    pub fn ready(&self) {
        drop(self.ready_taking());
    }
    /// Advance once and take every intent accepted while Starting. A frame
    /// that crosses the flip is refused as `ready`, never left behind.
    pub fn ready_taking(&self) -> Vec<Intent> {
        self.intake.ready()
    }
    pub fn stopping(&self) {
        self.intake.stopping();
    }
    pub fn lifecycle(&self) -> Lifecycle {
        Lifecycle::load(&self.state)
    }
    /// Its socket was deleted: nobody reaches it again.
    pub fn deleted(&self) -> bool {
        self.owner.deleted()
    }
    /// Early exit means the desk failed. `close` returns its error.
    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
    /// Stop accepting and drain (up to two seconds), then check and unlink.
    /// Drain the service itself before this. Drop alone cannot report failure.
    pub fn close(mut self) -> io::Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        self.stopping();
        let left = self.owner.leave();
        drop(self.stop.take());
        let result = thread
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("clone desk failed")));
        result.and(left.unwrap_or_else(|| self.owner.remove()))
    }
}
impl Drop for Server<'_> {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}
