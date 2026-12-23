//! A routed dispatch's local permits (032-361). The entitlement is typed and
//! staged by run id at launch; it never travels in run options.
use super::local::DispatchEvidence;
use squeal_remote::lane::{Permits, RunRequest};
use squeal_scheduler::Kind;
use squeal_scheduler::capacity::{Back, Entitlement, Permit};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often a return waiting for local slots looks again (unchanged).
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// By run id: a routed host runs several dispatches at a time.
#[derive(Default)]
pub(super) struct Staged(Mutex<HashMap<String, Entitlement>>);
impl Staged {
    pub(super) fn put(&self, run: &str, entitlement: Entitlement) {
        self.0.lock().unwrap().insert(run.to_owned(), entitlement);
    }
    /// Only the exact run's entitlement, once.
    pub(super) fn take(&self, run: Option<&str>) -> Option<Entitlement> {
        self.0.lock().unwrap().remove(run?)
    }
}

pub(super) struct ReturnPermit {
    pub(super) permit: Permit,
    pub(super) evidence: Arc<Mutex<DispatchEvidence>>,
}
impl Permits for ReturnPermit {
    fn away(&self) {
        self.permit.away()
    }
    /// Busy waits; a retired dispatch or an impossible minimum never runs
    /// here, and nothing narrower than the minimum runs uncharged.
    fn back(&self, run: &RunRequest) -> Option<usize> {
        let ended = || run.cancelled() || run.stopping();
        if self.permit.entitlement().queues() {
            self.evidence.lock().unwrap().returned = true;
            return None;
        }
        while !ended() {
            match self.permit.back() {
                Back::Leased(n) | Back::Unleased(n) if !ended() => return Some(n),
                Back::Leased(_) | Back::Unleased(_) => break,
                Back::Busy => std::thread::sleep(LOOK_EVERY),
                Back::Unsatisfiable | Back::Retired => break,
            }
        }
        self.permit.cancel();
        None
    }
    /// TS `lane.ts`: background runs and leased named batches size the
    /// next remote backlog tier; ordinary edits do not.
    fn sizes_remote_grant(&self) -> bool {
        let entitlement = self.permit.entitlement();
        entitlement.kind() == Kind::Batch && entitlement.leased()
    }
}
