//! A test-side relay in front of a clone's socket (beta.5 R6, 032-348).
//! The CLI under test reaches the daemon through the relay by its own
//! `XDG_RUNTIME_DIR`, so no product switch is needed. A rule runs before
//! each request is forwarded: it can delay one kind of call, and it can
//! mark a pass's proof checkpoint as moved, which flips that reply's
//! `pending` so the pass sees its cut change under it. Every call is
//! logged with its timing and the reply the CLI saw, which the tests print
//! when they fail (macOS CI has no other per-pass timing).
mod transport;
use super::Repo;
use squeal_daemon::socket::Refusal;
use squeal_json::parse;
use std::{
    fs, io,
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Request tags (`squeal_daemon::socket::message`).
pub(super) const STATUS: u8 = 2;
pub(super) const REFRESH: u8 = 4;
pub(super) const REGISTER: u8 = 1;
pub(super) const STATS: u8 = 7;
pub(super) const REMOTE: u8 = 13;
pub(super) const CHECKPOINT: u8 = 14;
const RUN: u8 = 5;

/// One request as the relay saw it. `at` and `took` count from the relay's
/// start, which is just before the CLI is spawned.
#[derive(Clone, Debug)]
pub(super) struct Call {
    pub tag: u8,
    /// The request body (tag stripped).
    pub body: String,
    pub at: Duration,
    /// Rule delay plus round trip to the reply's arrival at the relay;
    /// `None` while no reply arrived.
    pub took: Option<Duration>,
    /// The reply frame's JSON as the CLI saw it, logged before the CLI could
    /// read it; empty when no reply arrived.
    pub reply: String,
    pub forwarded: bool,
    /// Only after the entire reply has been written to the CLI.
    pub written: bool,
    /// A changed proof was written, not merely requested.
    pub moved: bool,
    /// 1 for a pass's own before checkpoint, 2 for its proof, else 0.
    pub checkpoint: usize,
}

impl Call {
    /// Absolute Unix deadline in the request envelope (socket/message.rs).
    fn expired(&self) -> bool {
        self.rest() == Some(Duration::ZERO)
    }
    /// How long the command still waits for the answer.
    pub fn rest(&self) -> Option<Duration> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let end = parse(&self.body).ok()?[4].as_i64()?;
        Some(Duration::from_millis(end as u64).saturating_sub(now))
    }

    pub fn success(&self) -> bool {
        self.written && parse(&self.reply).is_ok_and(|v| v[2].as_bool() == Some(true))
    }

    /// A pass's own before or proof checkpoint (no files), not a reader query.
    pub fn plain_checkpoint(&self) -> bool {
        self.tag == CHECKPOINT && self.body.ends_with(",[]]]")
    }
    pub fn sooner(&self) -> Option<Sooner> {
        if self.tag == RUN {
            return Some(Sooner::Own);
        }
        let (_, rest) = self.body.split_once("[\"move-up\",")?;
        Some(Sooner::Readers(rest.split_once(',')?.0.parse().ok()?))
    }
    /// The question about the named files alone, which ends a look (032-1395).
    pub fn own(&self) -> bool {
        own(self.tag, &self.body)
    }
    pub fn checkpoint_proof(&self) -> bool {
        self.checkpoint == 2
    }
}

fn own(tag: u8, body: &str) -> bool {
    tag == REFRESH && body.ends_with("\"]]]")
}

/// A moment of a look, after it read the rows of the named files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Before the status is read.
    Before,
    /// Once the status is read.
    Proof,
    /// Before the daemon gets the question about the named files alone.
    Asked,
    /// Once the daemon has answered it, before the CLI knows that.
    Told,
}

/// Runs around the question about the named files alone: `false` before the daemon
/// gets it, `true` when it has answered and the CLI does not know that yet.
type Around = dyn Fn(bool) + Send + Sync;

/// A request about to be forwarded.
pub(super) struct Seen {
    pub tag: u8,
    /// When this pass's `Status` or `Refresh` call arrived.
    pub pass: Duration,
    /// 1 for the pass's own before checkpoint, 2 for its proof, else 0.
    pub checkpoint: usize,
    /// The question about the named files alone.
    pub own: bool,
}

/// Runs before a request is forwarded; it may sleep. `true` marks the
/// reply as moved.
pub(super) type Rule = dyn Fn(&Seen) -> bool + Send + Sync;

/// Runs on each answer that tells the daemon's queue or what it observes before the CLI gets it. It may change the
/// answer, or hold it by sleeping.
pub(super) type Told = dyn Fn(&mut squeal_json::Object) + Send + Sync;

/// A wait's question to run queued files sooner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sooner {
    /// Those a source path selects, at a revision.
    Readers(i64),
    /// Those named themselves.
    Own,
}
impl Sooner {
    fn alike(self, other: Self) -> bool {
        (self == Self::Own) == (other == Self::Own)
    }
}

/// The answer to one in the daemon's place, which does nothing for it.
#[derive(Clone, Copy)]
pub(super) enum Instead {
    Refuse(Refusal),
    Take,
    /// The daemon takes it, but its answer never arrives.
    Lose,
    /// The daemon takes it, and its own answer arrives so much later.
    Hold(Duration),
}

/// Runs on each request, with those that came before it.
type Asked = dyn Fn(&Call, &[Call]) -> Option<Instead> + Send + Sync;

/// The pass the CLI is in: its call's arrival and plain checkpoints since.
type Pass = Mutex<(Duration, usize)>;

#[derive(Default)]
struct Log {
    calls: Mutex<Vec<Call>>,
    /// The daemon behind it does not know the question for held files.
    older: AtomicBool,
    /// No look asks for the results of the files that it names (032-1377).
    unraised: AtomicBool,
    error: OnceLock<String>,
    around: OnceLock<Box<Around>>,
}

impl Log {
    fn record<T>(&self, stage: &str, result: io::Result<T>) -> io::Result<T> {
        result.inspect_err(|e| {
            self.error.get_or_init(|| format!("{stage}: {e}"));
        })
    }

    fn around(&self, index: usize, answered: bool) {
        let own = self.calls.lock().unwrap()[index].own();
        if let Some(around) = self.around.get().filter(|_| own) {
            around(answered);
        }
    }

    fn request(&self, frame: &[u8], started: Instant, rule: &Rule, pass: &Pass) -> (usize, bool) {
        let (tag, at) = (frame[4], started.elapsed());
        let body = String::from_utf8_lossy(&frame[5..]).into_owned();
        let (call, checkpoint) = {
            let mut p = pass.lock().unwrap();
            if tag == STATUS || tag == REFRESH && !own(tag, &body) {
                *p = (at, 0);
            }
            let plain = tag == CHECKPOINT && body.ends_with(",[]]]");
            if plain {
                p.1 += 1;
            }
            (p.0, if plain && p.1 <= 2 { p.1 } else { 0 })
        };
        let index = {
            let mut calls = self.calls.lock().unwrap();
            calls.push(Call {
                tag,
                body,
                at,
                took: None,
                reply: String::new(),
                forwarded: false,
                written: false,
                moved: false,
                checkpoint,
            });
            calls.len() - 1
        };
        self.around(index, false);
        // The rule can use this relay too, so no lock is held.
        let own = self.calls.lock().unwrap()[index].own();
        let flip = rule(&Seen {
            tag,
            pass: call,
            checkpoint,
            own,
        });
        (index, flip)
    }
}

pub(super) struct Relay {
    runtime: tempfile::TempDir,
    started: Instant,
    log: Arc<Log>,
    stop: Arc<AtomicBool>,
    drained: mpsc::Receiver<()>,
}

impl Relay {
    pub fn new(r: &Repo, rule: impl Fn(&Seen) -> bool + Send + Sync + 'static) -> Self {
        Self::telling(r, rule, |_| {})
    }

    /// `at` runs at each step of a look. If it says so at the proof, the counts of all
    /// files have moved, as if another result had landed.
    pub fn crowded(r: &Repo, at: impl Fn(Step) -> bool + Send + Sync + 'static) -> Self {
        let at = Arc::new(at);
        let asked = at.clone();
        let relay = Self::new(r, move |s| match s.checkpoint {
            1 => at(Step::Before) && false,
            2 => at(Step::Proof),
            _ => false,
        });
        let around = move |told| {
            asked(if told { Step::Told } else { Step::Asked });
        };
        assert!(relay.log.around.set(Box::new(around)).is_ok());
        relay
    }

    /// In front of a daemon from before 032-642, as during an upgrade.
    pub fn older(r: &Repo) -> Self {
        let relay = Self::new(r, |_| false);
        relay.log.older.store(true, Ordering::Release);
        relay
    }

    pub fn telling(
        r: &Repo,
        rule: impl Fn(&Seen) -> bool + Send + Sync + 'static,
        told: impl Fn(&mut squeal_json::Object) + Send + Sync + 'static,
    ) -> Self {
        Self::with(r, rule, told, |_, _| None)
    }

    /// Of these questions alone. The daemon does not hear from a look that somebody
    /// waits for the files which it names: it would run them without a question.
    pub fn answering(
        r: &Repo,
        asked: impl Fn(Sooner, usize) -> Option<Instead> + Send + Sync + 'static,
    ) -> Self {
        let relay = Self::sooner(r, asked);
        relay.log.unraised.store(true, Ordering::Release);
        relay
    }

    /// As `answering`, with the looks as they are.
    pub fn sooner(
        r: &Repo,
        asked: impl Fn(Sooner, usize) -> Option<Instead> + Send + Sync + 'static,
    ) -> Self {
        Self::replying(r, move |call, before| {
            let one = call.sooner()?;
            let before = before.iter().filter_map(Call::sooner);
            asked(one, before.filter(|other| one.alike(*other)).count())
        })
    }

    /// In the daemon's place, on any request.
    pub fn replying(
        r: &Repo,
        asked: impl Fn(&Call, &[Call]) -> Option<Instead> + Send + Sync + 'static,
    ) -> Self {
        Self::with(r, |_| false, |_| {}, asked)
    }

    pub fn with(
        r: &Repo,
        rule: impl Fn(&Seen) -> bool + Send + Sync + 'static,
        told: impl Fn(&mut squeal_json::Object) + Send + Sync + 'static,
        asked: impl Fn(&Call, &[Call]) -> Option<Instead> + Send + Sync + 'static,
    ) -> Self {
        let real = real_socket(&r.home);
        let runtime = tempfile::tempdir_in("/tmp").unwrap();
        let dir = runtime.path().canonicalize().unwrap().join("squeal");
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let path = dir.join(real.file_name().unwrap());
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let started = Instant::now();
        let log = Arc::new(Log::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (done, drained) = mpsc::channel();
        {
            let (log, stop) = (log.clone(), stop.clone());
            thread::spawn(move || {
                let pass = Pass::default();
                thread::scope(|scope| {
                    loop {
                        match listener.accept() {
                            Ok((client, _)) => {
                                scope.spawn(|| {
                                    let _ = transport::relay(
                                        client,
                                        &real,
                                        started,
                                        (&rule, &told, &asked),
                                        &log,
                                        &pass,
                                    );
                                });
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                                if stop.load(Ordering::Acquire) {
                                    break;
                                }
                                thread::sleep(Duration::from_millis(1));
                            }
                            Err(e) => {
                                let _ = log.record::<()>("accept", Err(e));
                                break;
                            }
                        }
                    }
                });
                let _ = done.send(());
            });
        }
        Self {
            runtime,
            started,
            log,
            stop,
            drained,
        }
    }

    pub fn runtime(&self) -> PathBuf {
        self.runtime.path().canonicalize().unwrap()
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// After reaping the CLI, drain queued accepts and both halves of
    /// every connection before inspecting the final writes and errors.
    pub fn drain(&self) {
        self.stop.store(true, Ordering::Release);
        self.drained
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_else(|e| {
                panic!("relay did not drain ({e}): {:?}", self.log.error.get());
            });
    }

    /// The questions to run queued files sooner, in order.
    pub fn asked(&self) -> Vec<(Sooner, Duration)> {
        let calls = self.calls();
        let asked = calls.iter().filter_map(|c| Some((c.sooner()?, c.at)));
        asked.collect()
    }

    pub fn calls(&self) -> Vec<Call> {
        let mut calls = self.log.calls.lock().unwrap().clone();
        calls.sort_by_key(|c| c.at);
        calls
    }

    /// What went wrong between the client and the daemon, by the relay's fault.
    pub fn failure(&self) -> Option<&str> {
        self.log.error.get().map(String::as_str)
    }

    /// Full Refresh can wait behind a running local test until its packet
    /// expires. A timeout still needs a real Stats reply and forwarded Refresh.
    pub fn assert_exercised(&self, why: &str) {
        let calls = self.calls();
        assert!(self.log.error.get().is_none(), "relay failed: {why}");
        assert!(
            calls.iter().any(|c| c.tag == STATS && c.success()),
            "no Stats reply: {why}"
        );
        let refresh = calls.iter().rev().find(|c| c.tag == REFRESH);
        assert!(
            refresh.is_some_and(|c| c.forwarded && (c.success() || (!c.written && c.expired()))),
            "no Refresh reply or deadline: {why}"
        );
    }

    /// One line a call: start, duration, kind, and a short reply.
    pub fn timeline(&self) -> String {
        let mut out = format!(" first relay error: {:?}", self.log.error.get());
        for c in self.calls() {
            let kind = match c.tag {
                STATUS => "status",
                REFRESH => "refresh",
                CHECKPOINT if c.plain_checkpoint() => "checkpoint",
                CHECKPOINT => "readers",
                _ if c.sooner().is_some() => "sooner",
                15 => "explicit",
                STATS => "stats",
                REGISTER => "register",
                _ => "other",
            };
            let reply: String = c.reply.chars().take(240).collect();
            let took = c
                .took
                .map_or("open".into(), |t| format!("{} ms", t.as_millis()));
            let mark = if c.moved {
                " MOVED"
            } else if c.written {
                ""
            } else if c.forwarded && c.expired() {
                " EXPIRED"
            } else {
                " NOT WRITTEN"
            };
            out.push_str(&format!(
                "\n  {:>5} ms +{took:>7} {kind:<10}{mark} {reply}",
                c.at.as_millis()
            ));
        }
        out
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// The real daemon socket in the test's runtime directory.
fn real_socket(home: &Path) -> PathBuf {
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(sock) = fs::read_dir(home.join("squeal"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "sock"))
        {
            return sock;
        }
        assert!(Instant::now() < by, "no daemon socket under {home:?}");
        thread::sleep(Duration::from_millis(20));
    }
}
