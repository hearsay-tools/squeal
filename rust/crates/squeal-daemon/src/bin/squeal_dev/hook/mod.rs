//! Explicit development-only shell process. No launcher selection or auto-init.
mod engine;
mod fixture;
mod provider;

use fixture::Fixture;
use provider::Client;
use squeal_daemon::{
    invocation::{self, Entry},
    session_roots::{SessionRoots, fast_gate},
};
use squeal_hooks::{
    Harness,
    shell::{Location, Roots},
};
use squeal_json::JsString;
use std::{
    cell::RefCell,
    ffi::OsString,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn now_ms() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

pub(super) fn run(origin: Instant, args: impl Iterator<Item = OsString>) -> Option<u8> {
    let started_ms = now_ms()?;
    let args: Vec<_> = args.take(5).collect();
    let [flag, file, h, name] = args.as_slice() else {
        return None;
    };
    let harness = [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity]
        .into_iter()
        .find(|x| h == x.name())?;
    let name = name.to_str()?;
    let seconds = match (harness, name) {
        (_, "stop-slow") | (Harness::ClaudeCode, "waiter") => 3600,
        (Harness::Codex, "interrupt" | "session-end") => 3,
        (Harness::Antigravity, "pre-tool-use") => 5,
        _ => 2,
    };
    let fixture = Fixture::load(Path::new(file), harness)?;
    // Explicit process-test probe. A private datagram cannot contaminate the
    // real shell streams, nor keep a pipe open after a watchdog exit.
    let probe = if flag == "--scratch" {
        None
    } else {
        let n = flag
            .to_str()?
            .strip_prefix("--scratch-probe=")?
            .parse::<u64>()
            .ok()?;
        let socket = std::os::unix::net::UnixDatagram::unbound().ok()?;
        socket.set_nonblocking(true).ok()?;
        socket
            .connect(Path::new(file).with_extension(format!("probe-{n}")))
            .ok()?;
        Some(socket)
    };
    let options = &fixture.options;
    let gate = |bytes: &[u8]| {
        fast_gate(
            harness,
            name,
            &fixture.cwd,
            options.project_dir.as_ref(),
            bytes,
        )
    };
    if harness != Harness::Antigravity && !gate(&[]) {
        return None;
    }
    let registered = fixture
        .roots
        .iter()
        .map(|r| (r.settings.root.as_path(), &r.scratch))
        .collect::<Vec<_>>();
    let roots = RefCell::new(
        SessionRoots::new(&fixture.sessions, &fixture.cwd, harness, &registered).ok()?,
    );
    let entry = Entry {
        name,
        options,
        process: fixture.process.clone(),
        started_ms,
        deadline: origin + Duration::from_secs(seconds),
        cancelled: &AtomicBool::new(false),
    };
    let mut client = Client {
        fixture: &fixture,
        roots: &roots,
        origin,
        waiter: None,
        probe,
    };
    Some(invocation::stdio(
        &entry,
        &mut Routes(&roots),
        &mut client,
        |bytes| harness != Harness::Antigravity || gate(bytes),
    ))
}

// The driver's mutable routing port and the provider recheck the *same* allowlist.
// Borrow only during a lookup or root update, never across an exchange.
struct Routes<'a>(&'a RefCell<SessionRoots>);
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
