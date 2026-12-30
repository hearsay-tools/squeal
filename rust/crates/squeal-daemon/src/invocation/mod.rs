//! Private, one-shot native shell client. Not for use in a daemon: stdio's
//! watchdog can exit the entire hook process. See NOTES.md.
mod exchange;
mod late;
pub mod native;
pub mod plan;
mod streams;
mod watchdog;

use crate::{scratch::Scratch, socket::Pong};
pub use exchange::Prepared;
use exchange::Report;
pub use late::LateEnd;
use squeal_hooks::{
    Answer, Event, Generation, Harness, Hook, Process,
    header::MESSAGE_CAP,
    shell::{self, Call, Fault, Input, Location, Options, Port, Roots, Stream},
};
use squeal_json::JsString;
use squeal_text::js;
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
pub use streams::{MAX_STDIN_BYTES, Streams};
use watchdog::Watchdog;

/// Capture both clocks at process entry. The absolute host deadline includes
/// stdin, provider work, all exchanges, stream handoff and verdict.
pub struct Entry<'a> {
    pub name: &'a str,
    pub options: &'a Options,
    pub process: Option<Process>,
    pub started_ms: i64,
    pub deadline: Instant,
    pub cancelled: &'a AtomicBool,
}

impl Entry<'_> {
    fn active(&self, by: Instant) -> bool {
        !self.cancelled.load(Ordering::Acquire) && Instant::now() < by
    }
}

/// The validated location and this binding stay fixed until the final vote.
#[derive(Clone)]
pub struct Binding {
    pub scratch: Scratch,
    pub owner: Pong,
    pub registration: String,
    pub generation: Option<Generation>,
    /// Only a confirmed Kept reply for this invocation's pinned start.
    pub kept: bool,
}

/// One validated, normalized request. Borrow the hook for any prelude, then
/// consume this admission once to bind the first reply and its controls. Only
/// `Provider::resume` admits again, from a clone of the original.
#[derive(Clone)]
pub struct Admission<'a> {
    call: &'a Call<'a>,
    entry: &'a Entry<'a>,
    by: Instant,
    hook: Hook,
}

impl Admission<'_> {
    pub fn call(&self) -> &Call<'_> {
        self.call
    }
    pub fn entry(&self) -> &Entry<'_> {
        self.entry
    }
    pub fn by(&self) -> Instant {
        self.by
    }
    pub fn hook(&self) -> &Hook {
        &self.hook
    }
}

pub trait Provider {
    /// Literal absolute hook entry directory, independent of the retained root.
    /// Without it a relative Before cwd stays a command recognition miss.
    fn entry_cwd(&self) -> Option<&Path> {
        None
    }

    /// Return Ok(None) only for intentional silence, never on a refusal or uncertain outcome.
    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault>;

    /// An idle waiter lost a Poll, by refusal or transport, before any Answer
    /// (032-398), or refused a wake because the session went on (032-510). It
    /// has printed and accepted nothing, so a fresh admission of this original
    /// request is safe. Never called once an answer went to the output. A Stop
    /// whose Poll the resting root refused comes here too: a start may have
    /// put an engine in its place (032-996).
    fn resume(&mut self, _request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        Err(Fault("hook unavailable"))
    }

    /// This answer is about to be printed. The exchange is already settled or
    /// holds its vote, so nothing here may reach the daemon (032-510).
    fn speaking(&mut self, _call: &Call<'_>) {}

    /// The session worked on after its end was recorded late, so an idle wait
    /// must neither ask for a wake nor tell one, but keeps waiting (032-510).
    fn went_on(&self, _call: &Call<'_>) -> bool {
        false
    }

    /// Why a session start that got no answer has no Squeal, when the session
    /// can act on it (032-597). No daemon took part, so nothing is settled.
    /// Also asked when no root was located, then without `prepare` (032-711).
    fn absent(&mut self) -> Option<JsString> {
        None
    }

    /// What a call that can speak says of the daemon itself (032-902): that it
    /// hangs, or, once the call was `answered`, that one answers again. Once
    /// per consumer.
    fn daemon_news(&mut self, _call: &Call<'_>, _answered: bool) -> Option<JsString> {
        None
    }

    /// Lifecycle only, no launch. Locations are in shell order, one per clone.
    fn end_session(
        &mut self,
        input: &Input,
        locations: &[Location],
        entry: &Entry,
    ) -> Result<(), Fault>;
}

#[derive(Default, Debug, Eq, PartialEq)]
pub enum Decision {
    #[default]
    Skipped,
    Miss,
    Silent,
    Output,
    Ended,
}

#[derive(Default, Debug)]
pub struct Outcome {
    pub exit: u8,
    pub decision: Decision,
    /// Only confirmed control echoes. None includes an ambiguous send.
    pub verdict: Option<bool>,
}

/// Dedicated hook process only. Returns after disarming and joining the
/// watchdog. Use only `exit` for the shell. No further stdout/stderr.
pub fn stdio(
    entry: &Entry,
    roots: &mut impl Roots,
    provider: &mut impl Provider,
    gate: impl FnOnce(&[u8]) -> bool,
) -> Outcome {
    let Ok(timer) = Watchdog::arm(entry.deadline) else {
        return Outcome {
            decision: Decision::Miss,
            ..Outcome::default()
        };
    };
    invoke(
        entry,
        Streams::new(&io::stdin(), &io::stdout(), &io::stderr()),
        roots,
        provider,
        gate,
        Some(timer),
    )
}

/// Explicit dedicated pipes and private outcome evidence. No process exit:
/// injected callbacks must honor the deadline. Use `stdio` for hard interruption.
pub fn run(
    entry: &Entry,
    streams: Streams,
    roots: &mut impl Roots,
    provider: &mut impl Provider,
    gate: impl FnOnce(&[u8]) -> bool,
) -> Outcome {
    invoke(entry, streams, roots, provider, gate, None)
}

fn invoke(
    entry: &Entry,
    streams: Streams,
    roots: &mut impl Roots,
    provider: &mut impl Provider,
    gate: impl FnOnce(&[u8]) -> bool,
    timer: Option<Watchdog>,
) -> Outcome {
    let Some(bytes) = streams.read(entry) else {
        let _ = missed(file!(), line!(), &"no input");
        return Outcome::default();
    };
    let start = Instant::now();
    let mut by = entry.deadline;
    if entry.name == "pre-tool-use" && entry.options.harness == Harness::Antigravity {
        by = by.min(start + Duration::from_millis(shell::PRE_TOOL_DEADLINE_MS));
        if timer.as_ref().is_some_and(|t| !t.set(by, 0)) {
            return Outcome::default();
        }
    }
    if !entry.active(by) || !gate(&bytes) || !entry.active(by) {
        return Outcome::default();
    }
    let mut port = Driver {
        roots,
        provider,
        streams,
        entry,
        start,
        by,
        timer,
        outcome: Outcome::default(),
    };
    port.outcome.exit = crate::writer::hook_until(by, || {
        shell::run(
            entry.name,
            &String::from_utf8_lossy(&bytes),
            entry.options,
            &mut port,
        )
    });
    port.outcome
}

struct Driver<'a> {
    roots: &'a mut dyn Roots,
    provider: &'a mut dyn Provider,
    streams: Streams<'a>,
    entry: &'a Entry<'a>,
    start: Instant,
    by: Instant,
    timer: Option<Watchdog>,
    outcome: Outcome,
}

impl Roots for Driver<'_> {
    fn get(&mut self, key: &JsString) -> Option<Location> {
        self.roots.get(key)
    }

    fn locate(&mut self, cwd: &JsString) -> Option<Location> {
        self.roots.locate(cwd)
    }

    fn locate_existing(&mut self, cwd: &JsString) -> Option<Location> {
        self.roots.locate_existing(cwd)
    }

    fn set(&mut self, key: &JsString, at: &Location) {
        if self.entry.active(self.by) {
            self.roots.set(key, at);
        }
    }

    fn forget(&mut self, key: &JsString) {
        if self.entry.active(self.by) {
            self.roots.forget(key);
        }
    }
}

impl Driver<'_> {
    /// What the daemon did not say itself, if this event can print it.
    fn of_the_daemon(&mut self, call: &Call, result: &mut (Result<Answer, Fault>, Option<Report>)) {
        use Event::*;
        let start = matches!(call.event, Start { .. });
        if !start
            && !matches!(
                call.event,
                PostToolBatch { .. } | PostToolUse | PreInvocation { .. }
            )
        {
            return;
        }
        let said = match &result.0 {
            Err(_) if result.1.is_none() => {
                let hangs = self.provider.daemon_news(call, false);
                hangs.or_else(|| start.then(|| self.absent(call.event))?)
            }
            // A start says by itself that a daemon is there.
            // A silent start can still have an acknowledged reset in progress.
            Ok(Answer::Silent) => self.provider.daemon_news(call, true),
            Ok(Answer::Context(text)) if !start && text.len_utf16() < MESSAGE_CAP - 200 => {
                let line = self.provider.daemon_news(call, true);
                line.map(|line| js![line, "\n", text])
            }
            _ => None,
        };
        if let Some(text) = said {
            result.0 = Ok(Answer::Context(text));
        }
    }
}

impl Port for Driver<'_> {
    type Report = Report;
    fn end_session(&mut self, input: &Input, roots: &[Location]) -> Result<(), Fault> {
        self.outcome.decision = Decision::Miss;
        if !self.entry.active(self.by) {
            return Err(Fault("hook expired"));
        }
        self.provider.end_session(input, roots, self.entry)?;
        if !self.entry.active(self.by) {
            return Err(Fault("hook expired"));
        }
        self.outcome.decision = Decision::Ended;
        Ok(())
    }

    fn decide(&mut self, call: &Call) -> (Result<Answer, Fault>, Option<Report>) {
        let mut result = exchange::decide(self.provider, call, self.entry, self.by);
        let was = match &result.0 { Ok(Answer::Silent) => "silent", Ok(_) => "output", Err(f) => f.0 };
        self.of_the_daemon(call, &mut result);
        if matches!(call.event, Event::Start { .. }) && matches!(result.0, Err(_) | Ok(Answer::Silent)) {
            let _ = missed(file!(), line!(), &format!("SILENT START decided {was} after {:?} report {}", self.start.elapsed(), result.1.is_some()));
        }
        self.outcome.decision = match result.0 {
            Ok(Answer::Silent) => Decision::Silent,
            Ok(_) => {
                self.provider.speaking(call);
                Decision::Output
            }
            Err(_) => Decision::Miss,
        };
        result
    }

    fn absent(&mut self, event: &Event) -> Option<JsString> {
        // A session goes on after it was compacted. It was told at its start.
        let goes_on = matches!(event, Event::Start { source: Some(s) } if s == "compact");
        self.provider.absent().filter(|_| !goes_on)
    }

    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn write(&mut self, stream: Stream, bytes: &[u8], bound_ms: Option<u32>) -> bool {
        // Pre-tool time ends before the first byte. The write has its own bound.
        if !self.entry.active(self.by) {
            return false;
        }
        let wake = matches!(stream, Stream::Err) && self.outcome.decision == Decision::Output;
        if let Some(t) = &self.timer
            && !t.set(self.entry.deadline, if wake { 2 } else { 0 })
        {
            return false;
        }
        if !self.entry.active(self.by) {
            return false;
        }
        let ms = bound_ms
            .unwrap_or(shell::WRITE_BOUND_MS)
            .min(shell::WRITE_BOUND_MS);
        let end = self
            .entry
            .deadline
            .min(Instant::now() + Duration::from_millis(ms.into()));
        self.streams.write(stream, bytes, end, self.entry)
    }

    fn verdict(&mut self, report: Report, accepted: bool) {
        self.outcome.verdict = report.vote(self.entry, accepted);
    }
    // The consuming verdict closes the last retained channel synchronously.
}

/// Probe 032-1232: which refusal a silent hook met.
pub fn missed(file: &str, line: u32, why: &dyn std::fmt::Debug) -> Fault {
    use std::io::Write as _;
    if let Some(path) = std::env::var_os("SQUEAL_PROBE_MISS")
        && let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(path)
    {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros();
        let _ = writeln!(f, "{at} pid {} {file}:{line} {why:?}", std::process::id());
    }
    Fault("hook unavailable")
}
