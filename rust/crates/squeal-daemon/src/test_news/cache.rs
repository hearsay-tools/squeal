//! One bounded, successful news projection per Main epoch. Never cache an
//! effect, the observation time, consumer authority or any external probes.
use super::*;
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(crate) struct Epoch {
    pub(crate) verified: HashSet<Arc<str>>,
    news: OnceLock<Cached>,
    pub(crate) current: OnceLock<()>,
    pub(crate) context: OnceLock<crate::context::Inventory>,
}
struct Cached {
    rows: Arc<Collected>,
    evidence: Option<Arc<Evidence>>,
}

pub(crate) fn live(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    evidence: &Arc<Evidence>,
) -> Result<Read> {
    project(tx, pin, at, Some(evidence), Some(evidence))
}

pub(super) fn project(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    proof: Option<&Evidence>,
    owned: Option<&Arc<Evidence>>,
) -> Result<Read> {
    let epoch = crate::writer::epoch(tx);
    if let Some(cached) = epoch.as_ref().and_then(|e| e.news.get())
        && cached.rows.guard.pin == *pin
        && cached.evidence.as_deref() == proof
    {
        return Ok(Read {
            prior: pin.view(tx)?,
            installed: cached.rows.installed,
            rows: cached.rows.clone(),
            at,
        });
    }
    let (prior, mut read) = scan(tx, pin, proof)?;
    if let Some(epoch) = &epoch {
        read.guard.epoch = Arc::downgrade(epoch);
    }
    let rows = Arc::new(read);
    if let Some(epoch) = epoch
        && (proof.is_none() || owned.is_some())
    {
        let _ = epoch.news.set(Cached {
            rows: rows.clone(),
            evidence: owned.cloned(),
        });
    }
    Ok(Read {
        prior,
        installed: rows.installed,
        rows,
        at,
    })
}

pub(super) fn scan(
    tx: &Transaction<'_>,
    pin: &Pin,
    proof: Option<&Evidence>,
) -> Result<(View, Collected)> {
    let mut budget = Budget::default();
    let wt = &pin.key().identity().worktree_id;
    let (prior, mark, revision) = rows::prior(tx, pin, &mut budget)?;
    let mut read = Collected {
        mark,
        revision,
        view: vec![],
        states: vec![],
        ids: HashMap::new(),
        producers: HashMap::new(),
        changes: None,
        stored: vec![],
        history_keys: vec![],
        fresh: proof.is_some(),
        installed: None,
        guard: Guard {
            pin: pin.clone(),
            digest: [0; 32],
            epoch: Default::default(),
        },
    };
    rows::collect(tx, pin, rows::Target::Full(&prior, &mut read), &mut budget)?;
    proof::verify(tx, wt, &mut read, &mut budget, proof)?;
    read.guard.digest = budget.finish();
    Ok((prior, read))
}

impl Epoch {
    pub(crate) fn successor(&self, root: &Arc<str>, effect: crate::writer::Effect) -> Self {
        use crate::writer::Effect;
        let mut next = Self::default();
        match effect {
            Effect::Verified => {
                next.verified.insert(root.clone());
            }
            Effect::Files {
                dirty: _,
                inventory: _,
            }
            | Effect::Settlement => next.verified.clone_from(&self.verified),
            Effect::Unknown | Effect::Unchanged => (),
        }
        next
    }

    pub(crate) fn matches(&self, evidence: &Evidence) -> bool {
        self.news.get().and_then(|c| c.evidence.as_deref()) == Some(evidence)
    }

    pub(crate) fn admitted(&self, wt: &str) -> bool {
        self.news
            .get()
            .is_some_and(|c| c.rows.guard.pin.key().identity().worktree_id == wt)
    }
}
