//! Dormancy is distinct from idle sleep and from deferred keying (026 D14, D26, D29).
use crate::pools::{LanePool, RemotePool, RemoteStack};
use crate::remote_key::{EnvironmentMode, MachineCore, machine_text};
use crate::settings::{LaneStart, REMOTE_RUNNERS, RemoteLane, RemoteRunner};
use crate::summary::DORMANT_TEXT;
use squeal_json::Value;
use squeal_keys::js::is_js_whitespace;
use squeal_policy::{LoadedPolicy, status::vitest_detected};
use std::path::Path;

pub fn runners_used(root: &Path, policy: &LoadedPolicy) -> Vec<RemoteRunner> {
    // Unlike the listing subset, dormancy must account for Jest too.
    let mut used: Vec<_> = REMOTE_RUNNERS
        .iter()
        .skip(1)
        .copied()
        .filter(|kind| {
            policy
                .policy
                .get(kind.key())
                .and_then(Value::as_array)
                .is_some_and(|p| !p.is_empty())
        })
        .collect();
    if used.is_empty() || vitest_detected(root) {
        used.insert(0, RemoteRunner::Vitest);
    }
    used
}

pub trait RemoteDormancy {
    fn dormant(&self) -> bool;
    fn wake(&mut self);
    fn kept_eager_by(&self) -> Option<RemoteRunner>;
    fn waits_for_lease(&self) -> bool {
        false
    }
    fn settled(&self) {}
    fn why(&self) -> Option<&str> {
        None
    }
}

pub struct LaneDormancy<'a> {
    lane: &'a RemoteLane,
    used: Box<dyn Fn() -> Vec<RemoteRunner> + 'a>,
    woke: Option<Box<dyn FnOnce() + 'a>>,
}

/// Read current policy on each query until a wake. Consume the callback before invoking it.
pub fn remote_dormancy<'a>(
    lane: &'a RemoteLane,
    used: impl Fn() -> Vec<RemoteRunner> + 'a,
    woke: impl FnOnce() + 'a,
) -> LaneDormancy<'a> {
    LaneDormancy {
        lane,
        used: Box::new(used),
        woke: (lane.start_of() == LaneStart::OnDemand).then_some(Box::new(woke)),
    }
}

impl RemoteDormancy for LaneDormancy<'_> {
    fn dormant(&self) -> bool {
        self.woke.is_some() && self.kept_eager_by().is_none()
    }
    fn wake(&mut self) {
        if let Some(woke) = self.woke.take() {
            woke();
        }
    }
    fn kept_eager_by(&self) -> Option<RemoteRunner> {
        if self.lane.start_of() == LaneStart::Eager {
            return None;
        }
        (self.used)()
            .into_iter()
            .find(|r| !self.lane.runners.contains(r))
    }
}

pub struct NeverDormant;
impl RemoteDormancy for NeverDormant {
    fn dormant(&self) -> bool {
        false
    }
    fn wake(&mut self) {}
    fn kept_eager_by(&self) -> Option<RemoteRunner> {
        None
    }
}

pub fn dormant_line(provider: &str, machine: Option<&MachineCore>) -> String {
    match machine {
        None => format!("{provider} {DORMANT_TEXT}"),
        Some(m) => format!(
            "{provider} ({}, dormant): {}",
            machine_text(m),
            DORMANT_TEXT.trim_start_matches("dormant: ")
        ),
    }
}

/// The registry owns the verified-machine meta key and the read (032-293). The reader gets
/// both names so it can also key a legacy lane by its repository, not a synthetic pool name.
pub type VerifiedReader<'a> = dyn Fn(&str, &LanePool) -> Option<MachineCore> + 'a;
pub fn dormant_machine(
    records: Option<&VerifiedReader<'_>>,
    key: &str,
    lane: &LanePool,
) -> Option<MachineCore> {
    if lane.lane.environment_mode != EnvironmentMode::RemoteKey {
        return None;
    }
    records?(key, lane)
}

pub fn stack_dormant_machine(
    records: Option<&VerifiedReader<'_>>,
    key: &str,
    stack: &RemoteStack,
) -> Option<MachineCore> {
    let read = records?;
    if stack.pools.iter().any(|p| {
        p.lane()
            .is_none_or(|l| l.environment_mode != EnvironmentMode::RemoteKey)
    }) {
        return None;
    }
    stack.pools.iter().find_map(|p| match p {
        RemotePool::Remote(lane) => read(key, lane),
        _ => None,
    })
}

pub(crate) const BREAKS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];
fn after_word(line: &str) -> Option<&str> {
    let i = line.find(is_js_whitespace)?;
    if i == 0 {
        return None;
    }
    line[i..].strip_prefix(' ')
}

/// Same predicate as the status reader in squeal-sections. No nested parentheses.
pub fn is_dormant(line: &str) -> bool {
    let Some(rest) = after_word(line) else {
        return false;
    };
    if rest.starts_with("dormant: ") {
        return true;
    }
    let Some(inner) = rest.strip_prefix('(') else {
        return false;
    };
    inner
        .find(['(', ')'])
        .is_some_and(|i| inner[..i].ends_with(", dormant") && inner[i..].starts_with("): "))
}

pub(crate) fn lease_wait(line: &str) -> Option<&str> {
    let text = after_word(line)?.strip_prefix("dormant: waiting for lease: ")?;
    (!text.contains(BREAKS)).then_some(text)
}

pub(crate) fn no_pool_free(line: &str) -> Option<&str> {
    let text = after_word(line)?.strip_prefix("dormant: no pool free (")?;
    let first = text.split(BREAKS).next()?;
    first
        .rsplit_once("); not run until the next code edit or squeal run")
        .map(|(why, _)| why)
}
