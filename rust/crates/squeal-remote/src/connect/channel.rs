//! One bounded, duplex pump per SSH channel. The local wire client can only
//! spawn a local runner and starts before tree preparation, so share its
//! protocol codecs, not its process ownership or start sequence.
use super::exit::DRAIN;
use super::open::{Open, OpenCalls};
use super::pump::{Force, LONGEST, pump};
use super::{Deadlines, Error, EventHook, Launch, Logger, Result};
use crate::ssh::SshChild;
use squeal_json::{JsString, Value};
use squeal_wire::{Event, HostRunner, HostValues, Message, Method, Notice, encode_line};
use std::{
    io::{self, Write},
    os::unix::net::UnixStream,
    process::ExitStatus,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicI64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) struct Pending {
    pub method: Method,
    pub answer: mpsc::Sender<Result<Value>>,
    pub started: Instant,
    pub bound: Duration,
    pub last_alive: Instant,
    pub last_progress: Instant,
    pub idle: bool,
}
impl Pending {
    /// How long until `expiry` can say something.
    pub(super) fn left(&self, deadlines: Deadlines) -> Duration {
        let since = if self.idle {
            self.last_progress
        } else {
            self.started
        };
        let bound = self.bound.saturating_sub(since.elapsed());
        let alive = Duration::from_millis(deadlines.alive_ms);
        match self.method {
            Method::Run => bound.min(alive.saturating_sub(self.last_alive.elapsed())),
            _ => bound,
        }
    }
    pub(super) fn expiry(&self, deadlines: Deadlines, runner: &str) -> Option<Error> {
        let (ms, what) = if self.method == Method::Run
            && self.last_alive.elapsed() >= Duration::from_millis(deadlines.alive_ms)
        {
            (deadlines.alive_ms as u128, ", nor tell it is alive,")
        } else if self.idle && self.last_progress.elapsed() >= self.bound {
            (self.bound.as_millis(), ", nor end a file of it,")
        } else if !self.idle && self.started.elapsed() >= self.bound {
            (self.bound.as_millis(), "")
        } else {
            return None;
        };
        Some(Error::Lost {
            reason: format!(
                "the {runner} runner host did not answer {}{what} within {ms} ms; Squeal stopped it",
                self.method.as_str()
            )
            .into(),
            timed_out: true,
        })
    }
}

pub(super) struct Outgoing {
    pub line: String,
    pub pending: Option<(i64, Pending)>,
}
// Keep the evidence with the first error. A later exit must not upgrade a
// timeout, terminal reply or pipe loss to a confirmed child exit.
struct Loss {
    error: Error,
    exited_at: Option<Instant>,
}

pub(super) struct State {
    pub runner: HostRunner,
    on_loss: Mutex<Option<Logger>>,
    lost: OnceLock<Loss>,
    pub values: Mutex<Option<HostValues>>,
    exit: Arc<AtomicBool>,
    abandoned: AtomicBool,
    /// Ends the pump's sleep. A byte says only that something is new.
    wake: UnixStream,
}
/// How long the guest may take to end its calls when the daemon stops. The
/// engine gives its hosts 5 s in all; a stop beside a run takes 2 to 3 s.
const STOP_GRACE: Duration = Duration::from_millis(3500);

pub(crate) struct Channel {
    next: AtomicI64,
    send: Option<mpsc::Sender<Outgoing>>,
    done: Mutex<mpsc::Receiver<()>>,
    pub(super) state: Arc<State>,
    pub(super) deadlines: Deadlines,
    open_calls: OpenCalls,
}
pub(super) struct Call {
    pub id: i64,
    reply: mpsc::Receiver<Result<Value>>,
    state: Arc<State>,
    bound: Option<Duration>,
    _open: Option<Open>,
}
impl Call {
    pub(super) fn wait(self) -> Result<Value> {
        // The pump owns renewable deadlines. Keep a last bound on fixed
        // calls (including close), even during a very large frame decode. An
        // exit may be found one sleep later, and its pipes drain after that.
        if let Some(bound) = self.bound {
            let last = LONGEST + DRAIN + Duration::from_millis(100);
            match self.reply.recv_timeout(bound.saturating_add(last)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.state.lose(Error::Lost {
                        reason: format!("no reply for #{}", self.id).into(),
                        timed_out: true,
                    });
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => (),
            }
            return Err(self.state.error());
        }
        self.reply
            .recv()
            .unwrap_or_else(|_| Err(self.state.error()))
    }
}
impl State {
    /// With the end of `wake` that the pump listens to.
    pub(super) fn new(runner: HostRunner, exit: Arc<AtomicBool>) -> io::Result<(Self, UnixStream)> {
        let (wake, end) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        end.set_nonblocking(true)?;
        let state = Self {
            runner,
            on_loss: Mutex::default(),
            lost: OnceLock::new(),
            values: Mutex::default(),
            exit,
            abandoned: AtomicBool::default(),
            wake,
        };
        Ok((state, end))
    }
    /// After the change that the pump must see. A full wire wakes it as well.
    pub(super) fn knock(&self) {
        let _ = (&self.wake).write(&[1]);
    }
    // Start can be acknowledged in the last frame before exit. Whichever
    // happens second (verified start or loss) takes the one notification.
    pub(super) fn started(&self, log: Logger) {
        let mut callback = self.on_loss.lock().unwrap();
        if let Some(error) = self.lost() {
            drop(callback);
            Self::notify(log, error);
        } else {
            *callback = Some(log);
        }
    }
    pub(super) fn lose(&self, error: Error) {
        self.record_loss(error, None);
    }
    pub(super) fn record_loss(&self, error: Error, status: Option<ExitStatus>) {
        let mut callback = self.on_loss.lock().unwrap();
        let first = self.lost.get_or_init(|| Loss {
            error,
            exited_at: status.map(|_| Instant::now()),
        });
        self.knock();
        if let Some(log) = callback.take() {
            drop(callback);
            Self::notify(log, &first.error);
        }
    }
    fn notify(log: Logger, error: &Error) {
        if let Error::Lost { reason, .. } = error {
            let mut note = reason.clone();
            note.push_str("; a new one starts at the next call");
            log(&note);
        }
    }
    pub(super) fn lost(&self) -> Option<&Error> {
        self.lost.get().map(|loss| &loss.error)
    }
    fn stopped(&self) {
        self.lost.get_or_init(|| Loss {
            error: Error::lost("runner host stopped"),
            exited_at: None,
        });
        self.knock();
    }
    fn error(&self) -> Error {
        self.lost()
            .cloned()
            .unwrap_or_else(|| Error::lost("runner host stopped"))
    }
    /// The daemon stops, and a guest that is slow or no longer reachable has
    /// not answered. Its calls have limits of up to two minutes, and a lane
    /// closes only after its runs, so end them here (032-664).
    pub(super) fn abandon(&self, exiting: &mut Option<Instant>) -> bool {
        if !self.exit.load(Ordering::Acquire)
            || exiting.get_or_insert_with(Instant::now).elapsed() < STOP_GRACE
        {
            return false;
        }
        self.abandoned.store(true, Ordering::Release);
        self.lose(Error::lost("no answer when the daemon stopped"));
        true
    }
    pub(super) fn event(&self, event: &Event) {
        if let Event::Values(v) = event {
            *self.values.lock().unwrap() = Some(v.clone())
        }
    }
}
impl Channel {
    pub(super) fn open(child: SshChild, launch: &Launch, hook: EventHook) -> Result<Self> {
        let (send, recv) = mpsc::channel();
        let deadlines = launch.deadlines;
        let force = Force {
            hook: launch.before_force.clone(),
            send: send.clone(),
        };
        let (end, done) = mpsc::channel();
        let (state, wake) = State::new(launch.runner, launch.exit.clone())?;
        let state = Arc::new(state);
        let shared = state.clone();
        thread::Builder::new()
            .name("remote-host".into())
            .spawn(move || {
                pump(child, recv, wake, shared, deadlines, hook, force);
                let _ = end.send(());
            })?;
        Ok(Self {
            next: AtomicI64::new(1),
            send: Some(send),
            done: Mutex::new(done),
            state,
            deadlines,
            open_calls: launch.open_calls.clone(),
        })
    }
    fn send(&self, item: Outgoing) -> Result<()> {
        if let Some(e) = self.state.lost() {
            return Err(e.clone());
        }
        self.send
            .as_ref()
            .unwrap()
            .send(item)
            .map_err(|_| self.state.error())?;
        self.state.knock();
        Ok(())
    }
    pub(super) fn notice(&self, n: Notice) -> Result<()> {
        self.send(Outgoing {
            line: encode_line(Message::Notice(n))?,
            pending: None,
        })
    }
    pub(super) fn submit(
        &self,
        method: Method,
        args: Vec<Value>,
        ms: u64,
        idle: bool,
    ) -> Result<Call> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let line = encode_line(Message::Request { id, method, args })?;
        let (answer, reply) = mpsc::channel();
        // A run tells how it goes, and its owner keeps the time itself.
        let open = (method != Method::Run).then(|| self.open_calls.begin(method));
        let started = Instant::now();
        let pending = Pending {
            method,
            answer,
            started,
            bound: Duration::from_millis(ms),
            last_alive: started,
            last_progress: started,
            idle,
        };
        match self.send(Outgoing {
            line,
            pending: Some((id, pending)),
        }) {
            // Losing the channel drops the pending sender, just like loss
            // mid-run. Run::wait converts either disconnect to a report.
            Err(Error::Lost { .. }) if method == Method::Run => (),
            result => result?,
        }
        Ok(Call {
            id,
            reply,
            state: self.state.clone(),
            bound: (method != Method::Run).then(|| Duration::from_millis(ms)),
            _open: open,
        })
    }
    pub(super) fn request(&self, method: Method, args: Vec<Value>, ms: u64) -> Result<Value> {
        self.submit(method, args, ms, false)?.wait()
    }
    pub(crate) fn call(&self, method: Method, args: Vec<Value>) -> Result<Value> {
        self.request(method, args, self.deadlines.call_ms)
    }
    pub(crate) fn close(&self) -> Result<()> {
        self.state.on_loss.lock().unwrap().take();
        let answer = self.request(Method::Close, vec![], self.deadlines.close_ms);
        if let Err(error) = self.wait_for_pump() {
            self.state.lose(error);
            return Err(self.state.error());
        }
        self.state.stopped();
        // This side is gone, and the guest ends its own with the connection.
        if self.state.abandoned.load(Ordering::Acquire) {
            return Ok(());
        }
        answer.map(|_| ())
    }
    pub(super) fn retire(&mut self, before: Instant) -> Result<()> {
        if self
            .state
            .lost
            .get()
            .and_then(|loss| loss.exited_at)
            .is_some_and(|at| at < before)
        {
            // No child to ask. Completion still requires this pump's acknowledgment.
            self.wait_for_pump()
        } else {
            self.close()
        }
    }
    fn wait_for_pump(&self) -> Result<()> {
        self.done
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_millis(self.deadlines.close_ms))
            .map_err(|_| Error::Lost {
                reason: JsString::from("runner host did not exit after close"),
                timed_out: true,
            })
    }
}
impl Drop for Channel {
    fn drop(&mut self) {
        self.state.on_loss.lock().unwrap().take();
        self.state.stopped();
        self.send.take();
        // SshChild's own escalation is bounded to 300 ms. Never wait for
        // inherited pipes (or for the lifetime of a shared master).
        let _ = self
            .done
            .get_mut()
            .unwrap()
            .recv_timeout(Duration::from_millis(400));
    }
}

#[cfg(test)]
mod tests;
