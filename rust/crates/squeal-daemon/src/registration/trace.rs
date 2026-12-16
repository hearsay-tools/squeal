//! Passive observations. Never reconcile, wake a host or acquire a store read for stats.
use super::*;
use squeal_engine::assembly::WorktreeEngine;
use squeal_json::{Value, object};
use std::sync::{
    OnceLock,
    atomic::{AtomicU32, Ordering},
};

#[derive(Default)]
struct Publication {
    inventory: Option<i64>,
    published: Option<i64>,
    visible: Option<i64>,
    inherited: i64,
    executed: i64,
    runners: Vec<i64>,
}

pub(super) struct Trace {
    origin: Instant,
    registered: i64,
    pub result: Arc<OnceLock<Instant>>,
    pub lint: [squeal_lint::provider::LivePid; 2],
    pub mapper: Arc<AtomicU32>,
    publication: Mutex<Publication>,
}
impl Trace {
    pub fn new(origin: Instant) -> Self {
        Self {
            origin,
            registered: origin.elapsed().as_millis() as i64,
            result: Default::default(),
            lint: Default::default(),
            mapper: Default::default(),
            publication: Default::default(),
        }
    }
    pub fn inventory_ack(&self) {
        self.publication
            .lock()
            .unwrap()
            .inventory
            .get_or_insert(self.origin.elapsed().as_millis() as i64);
    }
    pub fn observe(&self, e: &WorktreeEngine, changed: bool) {
        let view = e.status_view();
        let mut p = self.publication.lock().unwrap();
        p.runners.clear();
        p.runners.extend(view.hosts().filter(|pid| *pid > 0));
        if !changed
            || !view.control().ready
            || view.control().quiet
            || e.tentative_inventory()
            || p.inventory.is_none()
        {
            return;
        }
        let now = self.origin.elapsed().as_millis() as i64;
        p.published.get_or_insert(now);
        drop(p);
        let mut inherited = 0;
        let mut executed = 0;
        for k in view.files().filter(|f| f.current).filter_map(|f| f.known) {
            if k.run.run_id.starts_with(view.incarnation()) {
                executed += 1;
            } else {
                inherited += 1;
            }
        }
        let mut p = self.publication.lock().unwrap();
        if inherited + executed > 0 {
            p.visible.get_or_insert(now);
        }
        p.inherited = inherited;
        p.executed = executed;
    }
    pub fn fields(&self) -> (Value, Vec<i64>) {
        let p = self.publication.lock().unwrap();
        let mut pids = p.runners.clone();
        pids.extend(
            self.lint
                .iter()
                .filter_map(|probe| probe.get())
                .map(i64::from),
        );
        let mapper = self.mapper.load(Ordering::Acquire);
        if mapper != 0 {
            pids.push(i64::from(mapper));
        }
        let commit = self
            .result
            .get()
            .map(|t| t.duration_since(self.origin).as_millis() as i64);
        (
            object! {"registeredMs"=>self.registered,"firstInventoryAckMs"=>p.inventory,"firstPublicationMs"=>p.published,
            "firstResultCommitMs"=>commit,"firstFreshVisibilityMs"=>p.visible,"inheritedFiles"=>p.inherited,"executedFiles"=>p.executed},
            pids,
        )
    }
}
