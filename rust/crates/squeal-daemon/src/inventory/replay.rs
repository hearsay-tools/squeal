//! The shared inputs of one proven Main image. A journal keeps just its
//! stamp and the identity of the uninterrupted series of commits it saw.
use super::{
    sets::Family,
    shared::{Growth, Report, Shared, read},
};
use rusqlite::{Result, Transaction};
use squeal_keys::js::{compare_utf16, sort_utf16};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

const STEPS: usize = 16;
/// Of all kept steps together: a run in a young store can teach more at once
/// than a run later on, and each full read is one of every test file (032-1332).
/// Charge for both the text and the number of entries, including empty names.
const BUDGET: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Additions {
    report: Report,
    cost: usize,
    forgotten: bool,
    /// Folders that the store has already, and that this write names again as
    /// it asks for all below them: project, test file and folder.
    known: BTreeSet<(String, String, String)>,
}

/// A folder below the test file itself: the mark of `Reads::follow`.
fn below(name: &str, path: &str) -> bool {
    path.ends_with('/') && path.strip_prefix(name).is_some_and(|p| p.starts_with('/'))
}

impl Additions {
    pub(super) fn forget(&mut self) {
        self.forgotten = true;
        self.cost = BUDGET;
    }

    pub(super) fn record(
        &mut self,
        family: Family,
        project: &str,
        name: &str,
        old: &[String],
        adds: &[String],
        // What the same write asks for with all below it, for this test file.
        whole: &[String],
    ) {
        if self.cost >= BUDGET {
            return;
        }
        // Both readers of a stored entry sort and deduplicate its paths.
        let mut new = Vec::new();
        for path in adds {
            if old.binary_search_by(|p| compare_utf16(p, path)).is_ok() {
                // A mark is never repeated. A reader that gets one forgets
                // what the step does not name, and the store still has that.
                if family == Family::Reads && whole.contains(path) && !below(name, path) {
                    self.cost += 64 + path.len();
                    let known = (project.to_owned(), name.to_owned(), path.clone());
                    self.known.insert(known);
                }
                continue;
            }
            // Reads::follow treats directories below the test itself as
            // forgetting marks. It must see *all* names still held there.
            if family == Family::Reads && below(name, path) {
                self.forget();
                return;
            }
            self.cost += 64 + path.len();
            if new.is_empty() {
                self.cost += 512 + project.len() + name.len();
            }
            if self.cost >= BUDGET {
                return;
            }
            new.push(path.clone());
        }
        if !new.is_empty() {
            sort_utf16(&mut new);
            new.dedup();
            self.report.add(family, project, name.to_owned(), new);
        }
    }

    pub(crate) fn step(mut self, growth: Growth) -> Option<Step> {
        if growth.before == growth.after {
            return None;
        }
        // A recursive promotion of an already named directory: the step names
        // it once more, as the store had it in this very transaction. Where
        // the write did not name it, the full read verifies that pair.
        for (project, name, path) in &self.known {
            self.report.named_before(project, name, path);
        }
        let cost = self.cost;
        let added = if self.forgotten {
            Err("forget")
        } else if self.cost >= BUDGET {
            Err("budget")
        } else {
            self.report
                .finish(growth.after)
                .map(Arc::new)
                .map_err(|_| "recursive")
        };
        Some(Step {
            before: growth.before,
            cost: if added.is_ok() { cost } else { 0 },
            added,
        })
    }
}

#[derive(Clone)]
pub(crate) struct Step {
    before: u64,
    cost: usize,
    added: Result<Arc<Shared>, &'static str>,
}

#[derive(Default)]
pub(crate) struct History {
    pub(crate) origin: Arc<()>,
    steps: Vec<Step>,
    /// Older ones made place for these.
    expired: bool,
    full: Mutex<Option<Arc<Shared>>>,
}

impl History {
    pub(crate) fn at(tx: &Transaction<'_>) -> Arc<Self> {
        crate::writer::epoch(tx)
            .map(|e| e.shared.clone())
            .unwrap_or_default()
    }

    // Only Epoch::successor after COMMIT. Old snapshots retain their own
    // immutable steps. Never wait for a full read under the writer fence.
    pub(crate) fn next(&self, step: Step) -> Self {
        let mut next = self.rested();
        next.steps.push(step);
        let mut cost: usize = next.steps.iter().map(|s| s.cost).sum();
        while next.steps.len() > STEPS || cost > BUDGET {
            cost -= next.steps.remove(0).cost;
            next.expired = true;
        }
        next
    }

    // A verified checkpoint keeps the small steps, not a decoded full union.
    pub(crate) fn rested(&self) -> Self {
        Self {
            origin: self.origin.clone(),
            steps: self.steps.clone(),
            expired: self.expired,
            ..Default::default()
        }
    }

    pub(crate) fn since(&self, from: u64, to: u64) -> Result<Vec<Arc<Shared>>, &'static str> {
        let index = self
            .steps
            .iter()
            .position(|s| s.before == from)
            .ok_or(if self.expired { "expired" } else { "gap" })?;
        let mut stamp = from;
        let mut reports = Vec::new();
        for step in &self.steps[index..] {
            if step.before != stamp {
                return Err("gap");
            }
            let added = step.added.clone()?;
            stamp = added.stamp;
            reports.push(added);
        }
        if stamp != to {
            return Err("gap");
        }
        Ok(reports)
    }

    pub(crate) fn full(
        &self,
        tx: &Transaction<'_>,
        stamp: u64,
        reason: &'static str,
        stats: &mut ReplayStats,
    ) -> Result<Arc<Shared>> {
        let mut cached = self.full.lock().unwrap();
        if let Some(report) = &*cached
            && report.stamp == stamp
        {
            stats.loaded(reason, false);
            return Ok(report.clone());
        }
        let report = Arc::new(read(tx, stamp)?);
        stats.loaded(reason, true);
        *cached = Some(report.clone());
        Ok(report)
    }
}

/// Counts per journal. `full` counts consumers, `decoded` counts physical reads.
#[derive(Default, Debug)]
pub struct ReplayStats {
    #[cfg(any(test, feature = "dev-harness"))]
    pub steps: usize,
    #[cfg(any(test, feature = "dev-harness"))]
    pub full: std::collections::BTreeMap<&'static str, usize>,
    #[cfg(any(test, feature = "dev-harness"))]
    pub decoded: usize,
}

impl ReplayStats {
    pub(crate) fn applied(&mut self) {
        #[cfg(any(test, feature = "dev-harness"))]
        {
            self.steps += 1;
        }
    }

    fn loaded(&mut self, reason: &'static str, decoded: bool) {
        #[cfg(any(test, feature = "dev-harness"))]
        {
            *self.full.entry(reason).or_default() += 1;
            self.decoded += usize::from(decoded);
        }
        #[cfg(not(any(test, feature = "dev-harness")))]
        let _ = (reason, decoded);
    }
}

#[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
#[derive(PartialEq)]
pub(crate) struct Inputs {
    pub shared: Vec<[u8; 32]>,
    // A replacement inventory catching up with a peer can revise its own
    // withdrawal without adding a shared observation (journal::shared::publish).
    pub own_withdrawal: Option<[u8; 32]>,
}

/// Check the declared effect in test builds, never in release measurements.
/// Hash values separately: the query need not sort their contents or even
/// return rows in the same order. No paths or values in assertion output.
#[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
pub(crate) fn digest(tx: &Transaction<'_>, root: &str) -> Result<Inputs> {
    use sha2::{Digest, Sha256};
    let mut rows = tx.prepare(&format!(
        "{} OR key='dev.inventory.growth' OR key GLOB 'dev.inventory.project.*'
            OR key GLOB 'dev.inventory.withdrawn.*'",
        super::shared::UNION
    ))?;
    let own = format!("dev.inventory.withdrawn.{root}");
    let mut inputs = Inputs {
        shared: vec![],
        own_withdrawal: None,
    };
    let mut rows = rows.query([])?;
    while let Some(row) = rows.next()? {
        let mut hash = Sha256::new();
        for column in 0..2 {
            let bytes = row.get_ref(column)?.as_bytes()?;
            hash.update(bytes.len().to_le_bytes());
            hash.update(bytes);
        }
        let sum = hash.finalize().into();
        if row.get_ref(0)?.as_bytes()? == own.as_bytes() {
            inputs.own_withdrawal = Some(sum);
        } else {
            inputs.shared.push(sum);
        }
    }
    inputs.shared.sort_unstable();
    Ok(inputs)
}
