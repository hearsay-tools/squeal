//! `containers.ts` (spec 027 D7.3, row 027-06): the containers Squeal manages
//! (`org.squeal.managed=true`), listed beside the daemons with whether the daemon that owns each
//! still runs. One `docker ps -a`, run by the caller with a short bound: without Docker, or with a
//! daemon that does not answer, the list is empty and `ps` goes on. Nothing here starts, stops or
//! removes a container.
//!
//! What the TypeScript reads of the host is injected: the `docker` run (`run`, `None` for a
//! command that failed, timed out or is absent) and signal 0 to a pid (`signal`, `pidAlive`'s
//! `process.kill`).

use squeal_json::JsString;

use crate::js::{is_integer, string_to_number};

/// `MANAGED_LABEL` (`runner-host/container/docker.ts`): the label every container Squeal
/// manages carries.
pub const MANAGED_LABEL: &str = "org.squeal.managed";

/// `PS_FORMAT` (`docker.ts`): tab-separated fields of a [`ManagedListing`].
const PS_FORMAT: [&str; 7] = [
    "{{.ID}}",
    "{{.Names}}",
    "{{.State}}",
    "{{.Label \"org.squeal.worktree\"}}",
    "{{.Label \"org.squeal.target\"}}",
    "{{.Label \"org.squeal.image\"}}",
    "{{.Label \"org.squeal.pid\"}}",
];

/// `ManagedListing` (`docker.ts`): a managed container as `docker ps` lists it, with Squeal's
/// labels. Docker's output is UTF-8 text, so each field is a `String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedListing {
    pub id: String,
    pub name: String,
    /// `running`, `exited`, `created` and others of Docker's.
    pub state: String,
    pub worktree: String,
    pub target: String,
    pub image: String,
    pub pid: String,
}

/// `PsContainer`: a managed container as `squeal ps` shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PsContainer {
    /// The ID's first 12 UTF-16 code units (`slice(0, 12)`), which may end in a lone surrogate.
    pub id: JsString,
    pub name: String,
    /// Docker's state: `running`, `exited`, ...
    pub state: String,
    pub worktree: String,
    pub target: String,
    pub image: String,
    /// The owning daemon's pid; `None` when the label names none.
    pub pid: Option<f64>,
    /// Whether that daemon still runs; a dead one's container is removed at the next start.
    pub owner_alive: bool,
}

/// Why signal 0 to a pid was refused: the `code` of the error `process.kill` throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalRefusal {
    /// `ESRCH`: no process has the pid.
    NoProcess,
    /// `EPERM`: a process has it, another user's.
    NotPermitted,
    /// Any other code: `EINVAL`, or Node's `ERR_INVALID_ARG_TYPE` for a pid that is no 32-bit
    /// integer ([`signal_zero`]).
    Other,
}

/// Signal 0 to a 32-bit pid, as `kill(2)` sends it: `Ok` when it was delivered.
pub type Signal<'a> = &'a dyn Fn(i32) -> Result<(), SignalRefusal>;

/// `process.kill(pid, 0)`: Node first refuses a pid that is no 32-bit integer
/// (`pid != (pid | 0)`, `ERR_INVALID_ARG_TYPE`), and sends no signal then; else `signal` sends it.
pub fn signal_zero(pid: f64, signal: Signal<'_>) -> Result<(), SignalRefusal> {
    if !(is_integer(pid) && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&pid)) {
        return Err(SignalRefusal::Other);
    }
    signal(pid as i32)
}

/// `pidAlive` (`runner-host/container/manager.ts`): whether process `pid` exists. `kill 0` fails
/// with `ESRCH` only for one that does not.
pub fn pid_alive(pid: f64, signal: Signal<'_>) -> bool {
    if !is_integer(pid) || pid <= 0.0 {
        return false;
    }
    signal_zero(pid, signal) != Err(SignalRefusal::NoProcess)
}

/// `psArgs({})` (`docker.ts`): `docker ps -a` of every managed container, in [`PS_FORMAT`].
/// `guarded` lets it through unchanged: it holds no option D4 forbids.
pub fn ps_args() -> Vec<String> {
    vec![
        "ps".to_owned(),
        "--all".to_owned(),
        "--no-trunc".to_owned(),
        format!("--filter=label={MANAGED_LABEL}=true"),
        format!("--format={}", PS_FORMAT.join("\t")),
    ]
}

/// `parsePs` (`docker.ts`): one listing per line that is not blank (`trim`), its fields split
/// at tabs, a missing one `""` and any after the seventh dropped.
pub fn parse_ps(text: &str) -> Vec<ManagedListing> {
    text.split('\n')
        .filter(|line| !squeal_keys::js::js_trim(line).is_empty())
        .map(|line| {
            let mut fields = line.split('\t').map(str::to_owned);
            let mut next = || fields.next().unwrap_or_default();
            ManagedListing {
                id: next(),
                name: next(),
                state: next(),
                worktree: next(),
                target: next(),
                image: next(),
                pid: next(),
            }
        })
        .collect()
}

/// `listManagedContainers`: the managed containers on this host. `run` runs `docker` with the
/// arguments it is given and gives its stdout; `None` (Docker absent, failing or past its bound)
/// gives none.
pub fn list_managed_containers(
    run: &mut dyn FnMut(&[String]) -> Option<String>,
    alive: &dyn Fn(f64) -> bool,
) -> Vec<PsContainer> {
    run(&ps_args()).map_or_else(Vec::new, |text| {
        parse_ps(&text)
            .iter()
            .map(|listing| ps_container(listing, alive))
            .collect()
    })
}

/// `psContainer`: one listing with its owner read. Only a pid label of ASCII digits names a
/// pid (`/^\d+$/`), read by `Number`.
pub fn ps_container(listing: &ManagedListing, alive: &dyn Fn(f64) -> bool) -> PsContainer {
    let text = &listing.pid;
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let pid = digits.then(|| string_to_number(text));
    PsContainer {
        id: JsString::from(listing.id.as_str()).slice(0, 12),
        name: listing.name.clone(),
        state: listing.state.clone(),
        worktree: listing.worktree.clone(),
        target: listing.target.clone(),
        image: listing.image.clone(),
        pid,
        owner_alive: pid.is_some_and(|pid| pid > 0.0 && alive(pid)),
    }
}

/// `containerBlock`: the `Squeal containers` block of `squeal ps`'s text; none when there are
/// none.
pub fn container_block(containers: &[PsContainer]) -> Vec<JsString> {
    if containers.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![JsString::new(), JsString::from("Squeal containers")];
    for c in containers {
        let owner = match c.pid {
            None => "no owning daemon".to_owned(),
            Some(pid) if c.owner_alive => format!("daemon {}", squeal_json::number(pid)),
            Some(pid) => format!(
                "daemon {} gone, removed at the next start",
                squeal_json::number(pid)
            ),
        };
        let mut line = JsString::from("  ");
        line.push_js(&c.id);
        line.push_str(&format!(
            "  {}  {}  target {} · {owner}",
            c.name, c.state, c.target
        ));
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_zero_refuses_what_node_refuses() {
        let delivered = |_: i32| Ok(());
        for pid in [
            4.5,
            f64::NAN,
            f64::INFINITY,
            2_147_483_648.0,
            -2_147_483_649.0,
        ] {
            assert_eq!(
                signal_zero(pid, &delivered),
                Err(SignalRefusal::Other),
                "{pid}"
            );
        }
        for pid in [0.0, -0.0, -1.0, 2_147_483_647.0, -2_147_483_648.0] {
            assert_eq!(signal_zero(pid, &delivered), Ok(()), "{pid}");
        }
    }

    #[test]
    fn pid_alive_sends_nothing_to_no_positive_integer() {
        let never = |pid: i32| panic!("signal to {pid}");
        for pid in [0.0, -3.0, 1.5, f64::NAN] {
            assert!(!pid_alive(pid, &never), "{pid}");
        }
    }
}
