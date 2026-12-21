//! The shipping shell entry. Use the same input guards, deadline watchdog,
//! host rendering and output receipts as the dedicated native driver.
mod bind;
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
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    if let [op, name, cwd @ ..] = args
        && op == "bind"
        && cwd.len() <= 1
    {
        return bind::run(name, cwd.first(), io);
    }
    let [h, event] = args else { return 2 };
    let Some(harness) = [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity]
        .into_iter()
        .find(|x| x.name() == h)
    else {
        return 2;
    };
    let name = match (harness, event.as_str()) {
        (Harness::ClaudeCode, "post-tool-use") => "post-tool-batch",
        (_, "session-start" | "pre-tool-use" | "stop" | "stop-slow")
        | (Harness::ClaudeCode | Harness::Codex, "session-end" | "user-prompt-submit")
        | (Harness::Codex, "subagent-start" | "subagent-stop" | "interrupt" | "post-tool-use")
        | (Harness::ClaudeCode, "waiter" | "post-tool-batch")
        | (Harness::Antigravity, "pre-invocation") => event.as_str(),
        _ => return 2,
    };
    let seconds = match (harness, name) {
        (_, "stop-slow" | "waiter") => 3600,
        (Harness::Codex, "interrupt" | "session-end") => 3,
        (Harness::Antigravity, "pre-tool-use") => 5,
        _ => 2,
    };
    // The host's outer 2 s for Stop and PostToolBatch includes the launcher
    // and process teardown too: the watchdog leaves them 200 ms.
    let budget = if matches!(name, "stop" | "post-tool-batch") {
        Duration::from_millis(1800)
    } else {
        Duration::from_secs(seconds)
    };
    let Ok(started) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    let Ok(exe) = std::env::current_exe() else {
        return 0;
    };
    let command = squeal_status::harness::status_command(io.env, &exe);
    let env = std::env::vars_os().collect::<HashMap<_, _>>();
    let mut options = Options::new(harness, command, |k| {
        env.get(std::ffi::OsStr::new(k))?.to_str()
    });
    options.skill = skill(harness, &exe);
    let entry = Entry {
        name,
        options: &options,
        process: squeal_daemon::harness_process(),
        started_ms: started.as_millis() as i64,
        deadline: io.origin + budget,
        cancelled: &AtomicBool::new(false),
    };
    let roots = RefCell::new(LiveRoots::new(
        &io.cwd,
        harness,
        options.project_dir.as_ref(),
    ));
    let mut client = provider::Client {
        roots: &roots,
        cwd: &io.cwd,
        waiter: None,
    };
    invocation::stdio(&entry, &mut Routes(&roots), &mut client, |_| true).exit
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
