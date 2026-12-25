//! Native shell hook adapters (032-86). No global process input, I/O or clock.
mod budget;
mod entry;
mod input;
mod output;
mod roots;

use crate::{Action, Answer, Event, Generation, Harness, Hook, MAX_WAIT_MS, Prepare, Process};
pub use budget::{registration_budget, registration_with_tail};
use entry::Entry;
pub use input::Input;
pub use output::stop_for_wire;
pub use roots::{Location, Roots};
use squeal_json::JsString;
use squeal_keys::js_number::string_to_number;

pub const PRE_TOOL_DEADLINE_MS: u64 = 1500;
pub const WRITE_BOUND_MS: u32 = 2000;

pub struct Options {
    pub harness: Harness,
    /// Already quoted for display. Never executed.
    pub command: JsString,
    pub skill: Option<JsString>,
    pub project_dir: Option<JsString>,
    pub interactive: bool,
    pub debug: bool,
    pub waiter_ms: u32,
    pub write_ms: u32,
}

impl Options {
    pub fn new<'a>(
        harness: Harness,
        command: JsString,
        env: impl Fn(&str) -> Option<&'a str>,
    ) -> Self {
        let claude = |key| {
            if harness == Harness::ClaudeCode {
                env(key)
            } else {
                None
            }
        };
        let waiter_ms = claude("SQUEAL_WAITER_TIMEOUT_MS")
            .map(string_to_number)
            .filter(|n| n.fract() == 0. && *n > 0.)
            .map_or(MAX_WAIT_MS, |n| n as u32);
        Self {
            harness,
            command,
            skill: None,
            project_dir: claude("CLAUDE_PROJECT_DIR")
                .filter(|p| !p.is_empty())
                .map(Into::into),
            interactive: claude("CLAUDE_CODE_SESSION_ATTENDED") == Some("1")
                && claude("CLAUDE_CODE_ENTRYPOINT") != Some("sdk-cli"),
            debug: env("SQUEAL_HOOK_DEBUG") == Some("1"),
            waiter_ms,
            write_ms: WRITE_BOUND_MS,
        }
    }
}

/// The decision boundary after input guards and root routing. Only the normalized
/// event, session, agent and explicit display facts belong in the hook exchange.
pub struct Call<'a> {
    pub harness: Harness,
    pub input: &'a Input,
    pub at: &'a Location,
    pub event: &'a Event,
    pub command: &'a JsString,
    pub skill: Option<&'a JsString>,
}

impl Call<'_> {
    /// Supply the original entry time, not the time of this send. Validate via
    /// Hook::encode before handing the request to the pinned transport.
    pub fn prepare(
        &self,
        generation: Option<Generation>,
        started_ms: i64,
        process: Option<Process>,
    ) -> Hook {
        Hook {
            harness: self.harness,
            session: self.input.session.clone(),
            agent: self.input.agent.clone().unwrap_or_else(|| "main".into()),
            action: Action::Prepare(Box::new(Prepare {
                generation,
                started_ms,
                process,
                command: self.command.clone(),
                skill: self.skill.cloned(),
                event: self.event.clone(),
            })),
        }
    }
}

/// Fixed diagnostic only. Never include event contents or transport tokens.
#[derive(Clone, Copy)]
pub struct Fault(pub &'static str);

pub enum Stream {
    Out,
    Err,
}

/// One invocation. A held report must be bound to the exact owner and preparation.
/// Do not retry on a missed reply. See NOTES.md for deadline and teardown duties.
pub trait Port: Roots {
    type Report;
    fn end_session(&mut self, input: &Input, roots: &[Location]) -> Result<(), Fault>;
    fn decide(&mut self, call: &Call) -> (Result<Answer, Fault>, Option<Self::Report>);
    /// Why a session that starts here has no root, when it can act on it.
    fn absent(&mut self, _event: &Event) -> Option<JsString> {
        None
    }
    /// Monotonic since stdin completed; the driver must also interrupt a stalled call.
    fn elapsed_ms(&self) -> u64;
    /// With a bound, true only on successful stream completion within that bound.
    fn write(&mut self, stream: Stream, bytes: &[u8], bound_ms: Option<u32>) -> bool;
    fn verdict(&mut self, report: Self::Report, accepted: bool);
}

/// Dispatch an entry basename, not the event name in stdin. Returns the process exit code.
pub fn run(name: &str, stdin: &str, options: &Options, port: &mut impl Port) -> u8 {
    let h = options.harness;
    let Some(entry) = Entry::select(h, name) else {
        return 0;
    };
    let Some(mut p) = input::read(h, stdin) else {
        return 0;
    };
    if !p.input.routable() {
        return 0;
    }
    let start = matches!(entry, Entry::Start | Entry::ChildStart);
    let project = options
        .project_dir
        .as_ref()
        .filter(|_| h == Harness::ClaudeCode && entry == Entry::End);
    let Some(at) =
        roots::resolve(port, &p, start).or_else(|| project.and_then(|dir| port.locate(dir)))
    else {
        if entry == Entry::Start {
            absent(&mut p, options, port);
        }
        return 0;
    };
    let key = p.input.root_key();
    if entry == Entry::End {
        port.forget(&key);
        let mut roots = vec![at];
        if let Some(other) = project.and_then(|dir| port.locate(dir))
            && other.common_dir != roots[0].common_dir
        {
            roots.push(other);
        }
        if let Err(fault) = port.end_session(&p.input, &roots) {
            debug(h, name, options, port, fault);
        }
        return 0;
    }
    let forget = entry == Entry::ChildStop
        || (h == Harness::ClaudeCode
            && p.input
                .event_name
                .as_ref()
                .is_some_and(|s| s == "SubagentStop"));
    let Some(event) = entry.normalize(h, &mut p, options) else {
        if forget {
            port.forget(&key);
        }
        return 0;
    };
    let call = Call {
        harness: h,
        input: &p.input,
        at: &at,
        event: &event,
        command: &options.command,
        skill: options.skill.as_ref(),
    };
    let (answer, report) = port.decide(&call);
    let block = matches!(answer, Ok(Answer::Block(_)));
    let output = answer.and_then(|a| output::render(entry, &call, a));
    if h == Harness::Antigravity
        && entry == Entry::Before
        && port.elapsed_ms() >= PRE_TOOL_DEADLINE_MS
    {
        settle(port, report, false);
        return 0;
    }
    let output = match output {
        Ok(output) => output,
        Err(fault) => {
            settle(port, report, false);
            debug(h, name, options, port, fault);
            return 0;
        }
    };
    if forget && !block {
        port.forget(&key);
    }
    let mut exit = 0;
    let success = if let Some((stream, text)) = output {
        if matches!(stream, Stream::Err) {
            exit = 2;
        }
        text.is_empty()
            || port.write(
                stream,
                text.as_bytes(),
                report.as_ref().map(|_| options.write_ms),
            )
    } else {
        true
    };
    settle(port, report, success);
    exit
}

/// A session start without a root has no call to decide, only a reason.
fn absent(p: &mut input::Parsed, options: &Options, port: &mut impl Port) {
    let Some(event) = Entry::Start.normalize(options.harness, p, options) else {
        return;
    };
    let Some(why) = port.absent(&event) else {
        return;
    };
    let nowhere = Location {
        root: String::new(),
        common_dir: String::new(),
    };
    let call = Call {
        harness: options.harness,
        input: &p.input,
        at: &nowhere,
        event: &event,
        command: &options.command,
        skill: options.skill.as_ref(),
    };
    if let Ok(Some((stream, text))) = output::render(Entry::Start, &call, Answer::Context(why)) {
        port.write(stream, text.as_bytes(), None);
    }
}

fn settle<P: Port>(port: &mut P, report: Option<P::Report>, accepted: bool) {
    if let Some(report) = report {
        port.verdict(report, accepted);
    }
}

fn debug(h: Harness, name: &str, options: &Options, port: &mut impl Port, fault: Fault) {
    if options.debug {
        let prefix = match h {
            Harness::Codex => "codex ",
            Harness::Antigravity => "antigravity ",
            _ => "",
        };
        let msg = format!("squeal {prefix}{name} hook: {}\n", fault.0);
        port.write(Stream::Err, msg.as_bytes(), None);
    }
}
