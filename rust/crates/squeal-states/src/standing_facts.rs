//! What advances an `unknown` file (`unknownStanding`, `src/core/status/standing-facts.ts`): its
//! standing from the structured cause of why it has no result.

use squeal_json::{JsString, Object, Value};

use crate::input::HostLoad;
use crate::queue::QUEUE_UNKNOWN;
use crate::unknown::UnknownFile;

/// What the store and host say beyond a file's own rows (`Facts`).
pub struct Facts<'a> {
    pub lookup_only: bool,
    pub install_command: Value,
    pub load: &'a dyn Fn() -> HostLoad,
    /// The worktree's test files not current, counted once.
    pub not_current: &'a dyn Fn() -> i64,
    pub queue_known: bool,
}

/// `unknownStanding(unknown, facts)`.
pub fn unknown_standing(unknown: &UnknownFile, facts: &Facts<'_>) -> Object {
    let reason = unknown
        .reason
        .clone()
        .unwrap_or_else(|| JsString::from("no reason was kept"));
    let mut o = Object::new();
    let kind = |o: &mut Object, k: &str| o.insert("kind", k);
    match unknown.cause.as_deref() {
        Some("timeout") => {
            kind(&mut o, "timed-out");
            let HostLoad { one_minute, cpus } = (facts.load)();
            o.insert("reason", reason);
            o.insert(
                "load",
                squeal_json::object! { "oneMinute" => one_minute, "cpus" => cpus },
            );
            o.insert("notCurrent", (facts.not_current)());
        }
        Some("install") => {
            kind(&mut o, "no-install");
            o.insert("command", facts.install_command.clone());
        }
        Some("runner") => {
            kind(&mut o, "runner");
            o.insert("reason", reason);
            if let Some(not_run) = &unknown.not_run {
                o.insert("notRun", not_run.clone());
            }
        }
        Some("setup") => kind(&mut o, "setup-failed"),
        Some("never-run") => {
            kind(&mut o, "never-run");
            o.insert("lookupOnly", facts.lookup_only);
            o.insert("notCurrent", (facts.not_current)());
            if !facts.queue_known {
                o.insert(QUEUE_UNKNOWN, true);
            }
        }
        _ => {
            kind(&mut o, "no-result");
            let ran = if unknown.ran {
                "ran, nothing recorded"
            } else {
                "no result"
            };
            // `${ran}: ${reason}`, the reason as the JavaScript string it is.
            let mut text = JsString::from(ran);
            text.push_str(": ");
            text.push_js(&reason);
            o.insert("reason", text);
            o.insert("notCurrent", (facts.not_current)());
        }
    }
    o
}
