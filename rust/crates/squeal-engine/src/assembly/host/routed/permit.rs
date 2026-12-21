//! A routed dispatch's local permits (032-361). The entitlement is typed and
//! staged by run id at launch; it never travels in run options.
use squeal_remote::lane::{Permits, RunRequest};
use squeal_scheduler::Kind;
use squeal_scheduler::capacity::{Back, Entitlement, Permit};
use std::sync::Mutex;
use std::time::Duration;

/// How often a return waiting for local slots looks again (unchanged).
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// One routed host runs one dispatch at a time.
#[derive(Default)]
pub(super) struct Staged(Mutex<Option<(String, Entitlement)>>);
impl Staged {
    pub(super) fn put(&self, run: &str, entitlement: Entitlement) {
        *self.0.lock().unwrap() = Some((run.to_owned(), entitlement));
    }
    /// Only the exact run's entitlement; anything else is discarded.
    pub(super) fn take(&self, run: Option<&str>) -> Option<Entitlement> {
        let (id, entitlement) = self.0.lock().unwrap().take()?;
        (Some(id.as_str()) == run).then_some(entitlement)
    }
}

pub(super) struct ReturnPermit(pub(super) Permit);
impl Permits for ReturnPermit {
    fn away(&self) {
        self.0.away()
    }
    /// Busy waits; a retired dispatch or an impossible minimum never runs
    /// here, and nothing narrower than the minimum runs uncharged.
    fn back(&self, run: &RunRequest) -> Option<usize> {
        let ended = || run.cancelled() || run.stopping();
        while !ended() {
            match self.0.back() {
                Back::Leased(n) | Back::Unleased(n) if !ended() => return Some(n),
                Back::Leased(_) | Back::Unleased(_) => break,
                Back::Busy => std::thread::sleep(LOOK_EVERY),
                Back::Unsatisfiable | Back::Retired => break,
            }
        }
        self.0.cancel();
        None
    }
    /// TS `lane.ts`: background runs and leased named batches size the
    /// next remote backlog tier; ordinary edits do not.
    fn sizes_remote_grant(&self) -> bool {
        let entitlement = self.0.entitlement();
        entitlement.kind() == Kind::Batch && entitlement.leased()
    }
}
