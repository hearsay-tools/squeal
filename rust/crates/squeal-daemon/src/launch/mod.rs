//! Single-flight startup of a clone daemon. See NOTES.md.
mod guard;
mod hung;
mod spawn;
mod switch;
mod witness;

pub use crate::socket::{Lifecycle, Pong as Ping};
pub use guard::{ServerGuard, with_private_entry};
pub use hung::Hung;
pub use spawn::{Launch, Mode, told};
pub use switch::switching;
#[cfg(feature = "daemon-allocator")]
pub(crate) use witness::Witness;

use crate::{
    VERSION,
    scratch::Scratch,
    socket::{OtherVersion, lower_hex as hex},
};
use squeal_json::Value;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Ready {
    pub incarnation: String,
    /// The launch this caller performed. None on join. This is not a claim
    /// about the cgroup of a replacement observed later.
    pub launched: Option<Mode>,
}

/// `probe` must honor the supplied absolute deadline. Only a missing socket or
/// connection refused means absence. A connection closed unanswered means
/// neither: ask again. All other errors fail closed.
pub fn ensure(
    scratch: &Scratch,
    launch: &Launch,
    deadline: Instant,
    mut probe: impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
) -> io::Result<Ready> {
    match ensure_inner(scratch, launch, deadline, None, &mut probe, &mut None)? {
        Observed::Ready(ready) => Ok(ready),
        Observed::Starting(_) => Err(ErrorKind::TimedOut.into()),
    }
}

enum Observed {
    Ready(Ready),
    Starting(Ping),
}

// Installed hooks and their detached daemon both run versions/<version>/bin/squeal.
// The updater keeps that directory on rollback but removes the current link.
// Standalone binaries have no selection to follow.
pub(crate) fn selected(program: &Path) -> bool {
    let Some(versions) = program.ancestors().nth(3) else {
        return true;
    };
    if !program.ends_with("bin/squeal") || !versions.ends_with("versions") {
        return true;
    }
    let current = versions.with_file_name("current");
    current
        .join("bin/squeal")
        .canonicalize()
        .is_ok_and(|bin| bin == program)
}

fn ensure_inner(
    scratch: &Scratch,
    launch: &Launch,
    deadline: Instant,
    handoff: Option<Instant>,
    probe: &mut impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
    child: &mut Option<(spawn::Started, File)>,
) -> io::Result<Observed> {
    let began = Instant::now();
    let deadline = deadline.min(began + Duration::from_secs(30));
    loop {
        if child.is_none() && switching(&launch.program) {
            return Err(ErrorKind::WouldBlock.into());
        }
        let mut observed = observe(scratch, deadline, probe)?;
        if observed.is_none()
            && child.is_none()
            && let Some(claim) = available(guard::exclusive(&scratch.launch_lock()?))?
        {
            // Registration may have finished between the first observation
            // and the claim. A live socket beats any prior stopping ping.
            observed = observe(scratch, deadline, probe)?;
            if observed.is_none()
                && let Some(lifetime) = available(guard::lifetime(scratch))?
            {
                // A hook of the previous release may have waited for an update
                // to drop this claim. Only the selected binary can launch now.
                if !selected(&launch.program) {
                    return Err(ErrorKind::WouldBlock.into());
                }
                // Hold the launch claim through readiness. Only the lifetime
                // descriptor crosses exec, so even launcher death is safe.
                *child = Some((launch.start(lifetime, deadline)?, claim));
            }
        }
        if let Some(Ping {
            lifecycle: Lifecycle::Ready,
            incarnation,
            ..
        }) = observed
        {
            return Ok(Observed::Ready(Ready {
                incarnation,
                launched: child.as_ref().map(|(c, _)| c.mode),
            }));
        }
        // Only past the caller's handoff point, and only a bound endpoint
        // still Starting. Earlier, the normal launch or join keeps waiting.
        if let Some(ping) = observed.as_ref()
            && ping.lifecycle == Lifecycle::Starting
            && handoff.is_some_and(|at| Instant::now() >= at)
        {
            return Ok(Observed::Starting(ping.clone()));
        }
        if observed.is_none()
            && let Some((started, _)) = child.as_ref()
        {
            started.check(|pid| scratch.ended(pid))?;
        }
        thread::sleep(remaining(deadline)?.min(pause(began.elapsed())));
    }
}

/// A healthy daemon is ready within some 20 ms, and a session's start waits
/// for it. One that takes longer is asked less often.
fn pause(waited: Duration) -> Duration {
    Duration::from_millis(if waited.as_millis() < 100 { 2 } else { 10 })
}

fn available(lock: io::Result<File>) -> io::Result<Option<File>> {
    match lock {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(e),
    }
}

fn observe(
    scratch: &Scratch,
    deadline: Instant,
    probe: &mut impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
) -> io::Result<Option<Ping>> {
    let result = loop {
        remaining(deadline)?;
        let result = probe(scratch, deadline);
        let left = remaining(deadline)?;
        // 032-542: a leaving owner drops what it had not greeted. Only the
        // next answer says whether it is gone.
        if !result.as_ref().is_err_and(unanswered) {
            break result;
        }
        thread::sleep(left.min(Duration::from_millis(10)));
    };
    match result {
        Ok(p)
            if p.version == VERSION
                && p.clone_id == scratch.clone_id()
                && !p.incarnation.is_empty() =>
        {
            Ok(Some(p))
        }
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidData,
            "wrong daemon version, clone or incarnation",
        )),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            Ok(None)
        }
        // 032-597: one that leaves is waited for, whatever its version.
        Err(e) => match OtherVersion::of(&e) {
            Some(OtherVersion(p)) if p.lifecycle == Lifecycle::Stopping => Ok(Some(p.clone())),
            _ => Err(e),
        },
    }
}

fn unanswered(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof
    )
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or_else(|| io::Error::new(ErrorKind::TimedOut, "clone daemon did not become ready"))
}

#[cfg(all(test, feature = "daemon-allocator"))]
#[path = "../../tests/launch/entry.rs"]
mod entry;
#[cfg(test)]
#[path = "../../tests/launch/intents.rs"]
mod intents;

/// Validated state of one worktree registration in a `Stats` inventory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Registration {
    Absent,
    Active(String),
    Retiring(String),
}

/// A stop's view of its own worktree. `Starting` is the target's own row
/// still being registered (phase `starting`, no registration id yet): not
/// absent, and nothing to unregister yet (032-369).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    Starting,
    Settled(Registration),
}

/// Complete inventory validation shared with `registration`, also surfacing
/// an explicitly `retiring` target row (still requiring a valid registration
/// id and rejecting duplicate roots/registrations or malformed rows). The
/// target's own `starting` row is malformed here, as before: only a stop
/// reads it, through `target_state`.
pub fn registration_state(stats: &Value, server: &str, id: &str) -> io::Result<Registration> {
    match rows(stats, server, id)? {
        Target::Starting => Err(io::ErrorKind::InvalidData.into()),
        Target::Settled(state) => Ok(state),
    }
}

/// The same whole-inventory validation as `registration_state`, except that
/// the target's own `starting` row (registration null) is `Starting`. Every
/// other row is still validated: a sibling's `starting` row is skipped as
/// before, and a duplicate worktree or registration, or a `starting` row
/// carrying a registration, is malformed wherever it appears.
///
/// A stop also reads `intents`: the worktrees whose startup intent was
/// taken at Ready and has not resolved yet (032-369). Its own id there is
/// `Starting` whatever its row says, once every row is valid. A missing key
/// (an older daemon) is no evidence; anything but a bounded array of
/// distinct worktree ids is malformed. Strict readers never look at it.
pub fn target_state(stats: &Value, server: &str, id: &str) -> io::Result<Target> {
    let found = rows(stats, server, id)?;
    let Some(intents) = stats.get("intents") else {
        return Ok(found);
    };
    let intents = intents.as_array().ok_or(io::ErrorKind::InvalidData)?;
    if intents.len() > crate::socket::MAX_INTENTS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut seen = std::collections::HashSet::new();
    let mut pending = false;
    for worktree in intents {
        let worktree = worktree.as_str().ok_or(io::ErrorKind::InvalidData)?;
        if !hex(worktree, 16) || !seen.insert(worktree) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        pending |= worktree == id;
    }
    Ok(if pending { Target::Starting } else { found })
}

/// The rows alone, shared by every reader. A hook waits for its own `starting`
/// row, but not for an intent (032-996).
pub fn rows(stats: &Value, server: &str, id: &str) -> io::Result<Target> {
    if stats["server"].as_str() != Some(server) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut roots = std::collections::HashSet::new();
    let mut engines = std::collections::HashSet::new();
    let mut found = Target::Settled(Registration::Absent);
    for row in stats["roots"]
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?
    {
        let worktree = row["worktree"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        if !hex(worktree, 16) || !roots.insert(worktree) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let phase = row["phase"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        let engine = row.get("registration").ok_or(io::ErrorKind::InvalidData)?;
        if phase == "starting" && engine.is_null() {
            if worktree == id {
                found = Target::Starting;
            }
            continue;
        }
        let engine = engine.as_str().ok_or(io::ErrorKind::InvalidData)?;
        if !matches!(phase, "active" | "retiring" | "quarantined")
            || !hex(engine, 32)
            || !engines.insert(engine)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if worktree == id {
            found = Target::Settled(match phase {
                "active" => Registration::Active(engine.into()),
                "retiring" => Registration::Retiring(engine.into()),
                _ => return Err(io::ErrorKind::InvalidData.into()),
            });
        }
    }
    Ok(found)
}

/// Absence requires a well-formed inventory. A malformed peer might be us.
pub fn registration(stats: &Value, server: &str, id: &str) -> io::Result<Option<String>> {
    match registration_state(stats, server, id)? {
        Registration::Absent => Ok(None),
        Registration::Active(engine) => Ok(Some(engine)),
        Registration::Retiring(_) => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// Start the shipping executable under the same lifetime descriptor or join
/// its existing owner. The child needs only the canonical clone, never a cwd.
pub fn ensure_live(scratch: &Scratch, deadline: Instant) -> io::Result<Ping> {
    match ensure_live_report(scratch, deadline)? {
        LiveLaunch::Ready { owner, .. } => Ok(owner),
        LiveLaunch::Starting { .. } => Err(ErrorKind::TimedOut.into()),
    }
}

/// The public start command distinguishes its own still-starting process
/// from a timed-out join. Only the reaper knows whether that child exited.
pub enum LiveLaunch {
    Ready { owner: Ping, launched: bool },
    Starting { pid: u32 },
}

pub fn ensure_live_report(scratch: &Scratch, deadline: Instant) -> io::Result<LiveLaunch> {
    match live(scratch, deadline, None, None)? {
        Live::Ready { owner, launched } => Ok(LiveLaunch::Ready { owner, launched }),
        Live::Starting { pid: Some(pid), .. } => Ok(LiveLaunch::Starting { pid }),
        Live::Starting { .. } => Err(ErrorKind::TimedOut.into()),
    }
}

/// 032 D16, SessionStart only: the same launch or join as `ensure_live`
/// until `handoff`. From then, a bound endpoint still Starting is returned
/// so the caller can hand off inside its unchanged deadline. Before that,
/// and for any healthy launch, nothing changes.
pub fn ensure_live_or_starting(
    scratch: &Scratch,
    deadline: Instant,
    handoff: Instant,
) -> io::Result<Result<Ping, Ping>> {
    ready_or_starting(live(scratch, deadline, Some(handoff), None)?)
}

fn ready_or_starting(live: Live) -> io::Result<Result<Ping, Ping>> {
    match live {
        Live::Ready { owner, .. } => Ok(Ok(owner)),
        Live::Starting {
            owner: Some(owner), ..
        } => Ok(Err(owner)),
        Live::Starting { .. } => Err(ErrorKind::TimedOut.into()),
    }
}

/// The same launch or join for a call that can speak (032-902). `Hung` is the
/// error if the clone's daemon has not greeted by `look` and surely hangs.
/// `handoff` is that of `ensure_live_or_starting`.
pub fn ensure_live_or_hung(
    scratch: &Scratch,
    deadline: Instant,
    handoff: Option<Instant>,
    look: Instant,
) -> io::Result<Result<Ping, Ping>> {
    let ungreeted = crate::socket::Ungreeted {
        at: look,
        ask: &|pid| hung::look(scratch, pid),
    };
    ready_or_starting(live(scratch, deadline, handoff, Some(&ungreeted))?)
}

enum Live {
    Ready {
        owner: Ping,
        launched: bool,
    },
    Starting {
        owner: Option<Ping>,
        pid: Option<u32>,
    },
}

pub(crate) const POOLS_PATH: &str = "SQUEAL_LAUNCH_POOLS_PATH";

pub(crate) fn pools_path() -> std::path::PathBuf {
    use squeal_presence::host::{HostEnv, user_config_path};
    user_config_path(&HostEnv::of_process()).with_file_name(squeal_remote::settings::POOLS_FILE)
}

fn live(
    scratch: &Scratch,
    deadline: Instant,
    handoff: Option<Instant>,
    ungreeted: Option<&crate::socket::Ungreeted>,
) -> io::Result<Live> {
    if !scratch.is_live() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut launch = Launch::new(&squeal_presence::host::program()?);
    launch.args = vec!["--serve-live-inherited".into(), scratch.common_dir().into()];
    launch.runtime_dir = std::env::var_os("XDG_RUNTIME_DIR");
    launch.bus_address = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let mut child = None;
    let deadline = deadline.min(Instant::now() + Duration::from_secs(30));
    let probe = &mut |scratch: &Scratch, end| crate::socket::ping_or(scratch, end, ungreeted);
    let ready = match ensure_inner(scratch, &launch, deadline, handoff, probe, &mut child) {
        // An old hook must not tell the user to stop the newly selected daemon.
        Err(e) if OtherVersion::of(&e).is_some() && !selected(&launch.program) => {
            return Err(ErrorKind::WouldBlock.into());
        }
        Err(e) if e.kind() == ErrorKind::TimedOut && Instant::now() >= deadline => {
            if let Some((started, _)) = child {
                started.check(|pid| scratch.ended(pid))?;
                if let Ok(pid) = started.pid.try_recv() {
                    return Ok(Live::Starting {
                        owner: None,
                        pid: Some(pid),
                    });
                }
            }
            return Err(e);
        }
        Ok(Observed::Starting(owner)) => {
            return Ok(Live::Starting {
                owner: Some(owner),
                pid: None,
            });
        }
        Ok(Observed::Ready(ready)) => ready,
        Err(e) => return Err(e),
    };
    Ok(Live::Ready {
        launched: ready.launched.is_some(),
        owner: Ping {
            version: VERSION.into(),
            clone_id: scratch.clone_id().into(),
            incarnation: ready.incarnation,
            lifecycle: Lifecycle::Ready,
        },
    })
}

/// Development fixture only (feature `dev-harness`, never the shipping CLI,
/// 032-455): `ensure` for an explicit launch with the 032 D16 handoff of
/// `ensure_live_or_starting`. `Err` is a bound endpoint still Starting at or
/// after `handoff`. Before that, and for any healthy launch, `ensure`.
#[cfg(feature = "dev-harness")]
pub fn ensure_or_starting(
    scratch: &Scratch,
    launch: &Launch,
    deadline: Instant,
    handoff: Instant,
    mut probe: impl FnMut(&Scratch, Instant) -> io::Result<Ping>,
) -> io::Result<Result<Ready, Ping>> {
    match ensure_inner(
        scratch,
        launch,
        deadline,
        Some(handoff),
        &mut probe,
        &mut None,
    )? {
        Observed::Ready(ready) => Ok(Ok(ready)),
        Observed::Starting(owner) => Ok(Err(owner)),
    }
}

#[cfg(test)]
mod inventory_tests {
    use super::*;
    use squeal_json::{Value, object};

    const SERVER: &str = "0123456789abcdef0123456789abcdef";
    const WT: &str = "0123456789abcdef";
    const OTHER: &str = "fedcba9876543210";
    const REG1: &str = "11111111111111111111111111111111";
    const REG2: &str = "22222222222222222222222222222222";

    fn stats(roots: Vec<Value>) -> Value {
        object! { "server" => SERVER, "roots" => Value::Array(roots) }
    }

    #[test]
    fn registration_state_accepts_valid_retiring_and_rejects_malformed_rows() {
        let retiring = stats(vec![
            object! { "worktree" => WT, "phase" => "retiring", "registration" => REG1 },
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ]);
        assert_eq!(
            registration_state(&retiring, SERVER, WT).unwrap(),
            Registration::Retiring(REG1.into())
        );
        assert_eq!(
            registration(&retiring, SERVER, WT).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );

        let missing_reg = stats(vec![object! { "worktree" => WT, "phase" => "retiring" }]);
        assert_eq!(
            registration_state(&missing_reg, SERVER, WT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );

        let dup_after_retiring = stats(vec![
            object! { "worktree" => WT, "phase" => "retiring", "registration" => REG1 },
            object! { "worktree" => WT, "phase" => "active", "registration" => REG2 },
        ]);
        assert_eq!(
            registration_state(&dup_after_retiring, SERVER, WT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );

        let quarantined = stats(vec![
            object! { "worktree" => WT, "phase" => "quarantined", "registration" => REG1 },
        ]);
        assert_eq!(
            registration_state(&quarantined, SERVER, WT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
    }

    /// 032-369: the target's own `starting` row is `Starting` for a stop
    /// only. Strict callers keep refusing it, and every other row is still
    /// validated in full.
    #[test]
    fn target_state_distinguishes_own_starting_and_keeps_validation() {
        let starting = |wt: &str| object! { "worktree" => wt, "phase" => "starting", "registration" => Value::Null };
        let own = stats(vec![
            starting(WT),
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ]);
        assert_eq!(target_state(&own, SERVER, WT).unwrap(), Target::Starting);
        for strict in [
            registration_state(&own, SERVER, WT).unwrap_err(),
            registration(&own, SERVER, WT).unwrap_err(),
        ] {
            assert_eq!(strict.kind(), io::ErrorKind::InvalidData);
        }

        // A sibling's starting row is not the target: absent, as before.
        let sibling = stats(vec![starting(OTHER)]);
        assert_eq!(
            target_state(&sibling, SERVER, WT).unwrap(),
            Target::Settled(Registration::Absent)
        );
        assert_eq!(registration(&sibling, SERVER, WT).unwrap(), None);
        let active = stats(vec![
            object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
            starting(OTHER),
        ]);
        assert_eq!(
            target_state(&active, SERVER, WT).unwrap(),
            Target::Settled(Registration::Active(REG1.into()))
        );

        // Malformed anywhere stays malformed, before or after the target.
        let malformed = [
            // Own row twice: starting then active, and the reverse.
            stats(vec![
                starting(WT),
                object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
            ]),
            stats(vec![
                object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
                starting(WT),
            ]),
            stats(vec![starting(WT), starting(WT)]),
            // A starting row that already carries a registration.
            stats(vec![
                object! { "worktree" => WT, "phase" => "starting", "registration" => REG1 },
            ]),
            // A missing registration key, even on a starting row.
            stats(vec![object! { "worktree" => WT, "phase" => "starting" }]),
            // Later rows: a bad worktree id, a duplicate registration.
            stats(vec![
                starting(WT),
                object! { "worktree" => "nothex", "phase" => "active", "registration" => REG2 },
            ]),
            stats(vec![
                starting(WT),
                object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
                object! { "worktree" => "00000000000000ff", "phase" => "active", "registration" => REG2 },
            ]),
            stats(vec![
                starting(WT),
                object! { "worktree" => OTHER, "phase" => "bogus", "registration" => REG2 },
            ]),
        ];
        for bad in &malformed {
            assert_eq!(
                target_state(bad, SERVER, WT).unwrap_err().kind(),
                io::ErrorKind::InvalidData,
                "{bad:?}"
            );
        }
        // Another incarnation's inventory proves nothing.
        assert_eq!(
            target_state(&own, "ffffffffffffffffffffffffffffffff", WT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
    }
}
