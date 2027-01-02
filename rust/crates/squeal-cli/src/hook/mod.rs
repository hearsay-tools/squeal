//! The shipping shell entry. Use the same input guards, deadline watchdog,
//! host rendering and output receipts as the dedicated native driver.
mod bind;
mod hung;
mod provider;
use crate::Io;
use squeal_daemon::{
    invocation::{self, Entry},
    session_roots::LiveRoots,
};
use squeal_hooks::{
    Harness,
    shell::{Location, Options, Roots},
};
use squeal_json::JsString;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::AtomicBool,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    if let [op, name, rest @ ..] = args
        && op == "bind"
    {
        // 032-384: `bind <pi|opencode> [--phase open|prepare|end] [cwd]`.
        let (phase, cwd) = match rest {
            [flag, phase, cwd @ ..] if flag == "--phase" => {
                let Some(phase) = squeal_daemon::socket::BindPhase::parse(phase) else {
                    return 2;
                };
                (Some(phase), cwd)
            }
            cwd => (None, cwd),
        };
        if cwd.len() > 1 {
            return 2;
        }
        return bind::run(name, phase, cwd.first(), io);
    }
    let [h, event] = args else { return 2 };
    let Some(harness) = [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity]
        .into_iter()
        .find(|x| x.name() == h)
    else {
        return 2;
    };
    let Some(name) = entry(harness, event) else {
        return 2;
    };
    let budget = budget(harness, name);
    let Ok(started) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    let Ok(exe) = std::env::current_exe() else {
        return 0;
    };
    let command = if harness == Harness::Codex {
        squeal_status::harness::codex_command(io.env, &exe)
    } else {
        squeal_status::harness::status_command(io.env, &exe)
    };
    let env = std::env::vars_os().collect::<HashMap<_, _>>();
    let mut options = Options::new(harness, command, |k| {
        env.get(std::ffi::OsStr::new(k))?.to_str()
    });
    options.skill = skill(harness, &exe);
    let entry = Entry {
        name,
        options: &options,
        // The detached installer outlives the original hook, not the session.
        // Do not register its short-lived PID as the host. As on systems
        // without procfs, the session timeout applies until its next hook.
        process: if name == "session-start"
            && (io.env)("SQUEAL_BACKGROUND_REGISTRATION").as_deref() == Some("1")
        {
            None
        } else {
            squeal_daemon::harness_process()
        },
        started_ms: started.as_millis() as i64,
        deadline: io.origin + budget,
        cancelled: &AtomicBool::new(false),
    };
    let roots = RefCell::new(LiveRoots::new(
        &io.cwd,
        harness,
        options.project_dir.as_ref(),
        route_by(io.origin, entry.deadline),
    ));
    let mut client = provider::Client {
        roots: &roots,
        cwd: &io.cwd,
        origin: io.origin,
        waiter: None,
        other: None,
        hung: None,
        engine: false,
        preparing: false,
        known: false,
        differs: None,
        told: None,
        tried: Default::default(),
        since: None,
        slow: None,
    };
    invocation::stdio(&entry, &mut Routes(&roots), &mut client, |_| true).exit
}

/// The shell entry each harness event runs, or None for an unknown event.
fn entry(harness: Harness, event: &str) -> Option<&str> {
    Some(match (harness, event) {
        (Harness::ClaudeCode, "post-tool-use") => "post-tool-batch",
        (_, "session-start" | "pre-tool-use" | "stop" | "stop-slow")
        | (Harness::ClaudeCode | Harness::Codex, "session-end" | "user-prompt-submit")
        | (Harness::Codex, "subagent-start" | "subagent-stop" | "interrupt" | "post-tool-use")
        | (Harness::ClaudeCode, "waiter" | "post-tool-batch")
        | (Harness::Antigravity, "pre-invocation") => event,
        _ => return None,
    })
}

/// The watchdog's budget from process entry, the only owner of hook time.
/// A host's 2 s limit runs from spawn to exit, so it also pays for exec
/// before entry and teardown after the watchdog: every 2 s event leaves them
/// 200 ms (beta.5 R4 PostToolBatch took 2001 to 2037 ms, R5 PreToolUse 2010).
/// The 3 s, 5 s and hour-long events keep their whole limit.
fn budget(harness: Harness, name: &str) -> Duration {
    let seconds = match (harness, name) {
        (_, "stop-slow" | "waiter") => 3600,
        (Harness::Codex, "interrupt" | "session-end") => 3,
        (Harness::Antigravity, "pre-tool-use") => 5,
        _ => 2,
    };
    let limit = Duration::from_secs(seconds);
    if seconds == 2 {
        limit - Duration::from_millis(200)
    } else {
        limit
    }
}

/// Until when a hook waits to store its session's route: its own deadline less what it then
/// needs to answer. An hour-long hook waits as long as it does for a daemon.
fn route_by(origin: Instant, deadline: Instant) -> Instant {
    let end = deadline.min(origin + provider::CONNECT);
    end.checked_sub(provider::HANDOFF).unwrap_or(end)
}

// Release the route borrow before entering any daemon exchange.
struct Routes<'a>(&'a RefCell<LiveRoots>);
impl Roots for Routes<'_> {
    fn get(&mut self, key: &JsString) -> Option<Location> {
        self.0.borrow_mut().get(key)
    }
    fn locate(&mut self, cwd: &JsString) -> Option<Location> {
        self.0.borrow_mut().locate(cwd)
    }
    fn locate_existing(&mut self, cwd: &JsString) -> Option<Location> {
        self.0.borrow_mut().locate_existing(cwd)
    }
    fn set(&mut self, key: &JsString, at: &Location) {
        self.0.borrow_mut().set(key, at)
    }
    fn forget(&mut self, key: &JsString) {
        self.0.borrow_mut().forget(key)
    }
}

fn skill(harness: Harness, exe: &std::path::Path) -> Option<JsString> {
    if !harness.traits().skill {
        return None;
    }
    exe.parent()
        .into_iter()
        .flat_map(|p| p.ancestors().take(2))
        .map(|p| p.join("skills/squeal/SKILL.md"))
        .find(|path| path.is_file())
        .and_then(|p| p.to_str().map(Into::into))
}

#[cfg(test)]
mod tests {
    use super::{Duration, Harness, budget, entry};

    /// Every accepted entry, with its host's limit in `hooks.json` and the
    /// budget from entry: 2 s limits leave 200 ms, the others keep theirs.
    #[test]
    fn every_entry_has_its_host_limit_less_the_launcher_reserve_only_at_two_seconds() {
        use Harness::{Antigravity as A, ClaudeCode as C, Codex as X};
        let ms = Duration::from_millis;
        let expected = [
            (C, "session-start", 1800),
            (C, "user-prompt-submit", 1800),
            (C, "pre-tool-use", 1800),
            (C, "post-tool-use", 1800),
            (C, "post-tool-batch", 1800),
            (C, "stop", 1800),
            (C, "session-end", 1800),
            (C, "stop-slow", 3_600_000),
            (C, "waiter", 3_600_000),
            (X, "session-start", 1800),
            (X, "user-prompt-submit", 1800),
            (X, "pre-tool-use", 1800),
            (X, "post-tool-use", 1800),
            (X, "stop", 1800),
            (X, "subagent-start", 1800),
            (X, "subagent-stop", 1800),
            (X, "stop-slow", 3_600_000),
            (X, "interrupt", 3000),
            (X, "session-end", 3000),
            (A, "session-start", 1800),
            (A, "pre-invocation", 1800),
            (A, "stop", 1800),
            (A, "stop-slow", 3_600_000),
            (A, "pre-tool-use", 5000),
        ];
        let events = expected.map(|(_, e, _)| e);
        for harness in [C, X, A] {
            for event in events.iter().chain(&["waiter-x", "", "Stop"]) {
                let want = expected
                    .iter()
                    .find(|(h, e, _)| *h == harness && e == event)
                    .map(|(.., budget)| ms(*budget));
                let got = entry(harness, event).map(|name| budget(harness, name));
                assert_eq!(got, want, "{} {event}", harness.name());
            }
        }
    }
}
