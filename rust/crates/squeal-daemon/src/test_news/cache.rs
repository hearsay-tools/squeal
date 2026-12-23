//! One bounded, successful news projection per Main epoch. Never cache an
//! effect, the observation time, consumer authority or any external probes.
use super::*;
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub(crate) struct Epoch {
    pub(crate) verified: HashSet<Arc<str>>,
    seed: Option<Seed>,
    base: OnceLock<Arc<Base>>,
    news: OnceLock<Cached>,
    pub(super) durable: OnceLock<(String, Arc<evidence::Durable>, Arc<budget::Rows>)>,
    pub(crate) current: OnceLock<Arc<Evidence>>,
    pub(crate) context: OnceLock<(String, Arc<crate::context::Inventory>)>,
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
    let wt = &pin.key().identity().worktree_id;
    let (prior, mut read) = if let Some(e) = &epoch {
        let base = match e.base.get().filter(|base| base.pin == *pin) {
            Some(base) => base.clone(),
            None => Arc::new(Base::load(
                tx,
                pin,
                e.seed()
                    .as_ref()
                    .filter(|s| &s.base.pin.key().identity().worktree_id == wt),
            )?),
        };
        let projection = project_rows(tx, pin, proof, Some(&base))?;
        let _ = e.base.set(base);
        projection
    } else {
        scan(tx, pin, proof)?
    };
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
    project_rows(tx, pin, proof, None)
}

fn project_rows(
    tx: &Transaction<'_>,
    pin: &Pin,
    proof: Option<&Evidence>,
    base: Option<&Base>,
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
    rows::collect(
        tx,
        pin,
        rows::Target::Full(&prior, &mut read),
        base.map(|v| &v.records),
        &mut budget,
    )?;
    proof::verify(tx, wt, &mut read, &mut budget, proof, base)?;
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
            Effect::Settlement => {
                next.verified.clone_from(&self.verified);
                next.seed = self.seed();
                next.context.clone_from(&self.context);
                next.current.clone_from(&self.current);
                next.durable.clone_from(&self.durable);
            }
            Effect::Files { dirty, inventory } => {
                next.verified.clone_from(&self.verified);
                if let Some(mut seed) = self
                    .seed()
                    .filter(|s| s.base.pin.key().identity().worktree_id == root.as_ref())
                {
                    seed.dirty.extend(dirty);
                    seed.revision = inventory.or(seed.revision);
                    if seed.dirty.len() <= FILES {
                        next.seed = Some(seed);
                    }
                }
            }
            Effect::Unknown | Effect::Unchanged => (),
        }
        next
    }

    /// Holds a worktree's decoded checks.
    pub(crate) fn warm(&self) -> bool {
        self.base.get().is_some() || self.seed.is_some()
    }

    fn seed(&self) -> Option<Seed> {
        self.base
            .get()
            .map(|base| Seed {
                base: base.clone(),
                dirty: HashSet::new(),
                revision: base.revision,
            })
            .or_else(|| self.seed.clone())
    }
    #[cfg(test)]
    pub(super) fn refetched(&self) -> usize {
        self.base.get().unwrap().fetched
    }

    pub(crate) fn evidence(&self) -> Option<&Arc<Evidence>> {
        self.news.get()?.evidence.as_ref()
    }

    pub(crate) fn admitted(&self, wt: &str) -> bool {
        self.news
            .get()
            .is_some_and(|c| c.rows.guard.pin.key().identity().worktree_id == wt)
    }
}

pub(super) struct Witness {
    pub file: TestFileRef,
    pub key: Option<String>,
    pub pending: bool,
    pub feed: budget::Feed,
    pub witness: Option<(String, String)>,
    pub known: Option<Arc<squeal_engine::outcomes::Known>>,
}

/// One immutable worktree image. Never chain old epochs: pending deltas
/// accumulate against the last successful image until the next reader.
pub(super) struct Base {
    pin: Pin,
    pub records: records::Records,
    pub witnesses: Vec<Arc<Witness>>,
    pub revision: Option<i64>,
    #[cfg(test)]
    fetched: usize,
}
#[derive(Clone)]
pub(super) struct Seed {
    pub base: Arc<Base>,
    pub dirty: HashSet<TestFileRef>,
    revision: Option<i64>,
}
impl Base {
    fn load(tx: &Transaction<'_>, pin: &Pin, seed: Option<&Seed>) -> Result<Self> {
        let wt = &pin.key().identity().worktree_id;
        let records = records::load(tx, pin, seed)?;
        let mut witnesses = vec![];
        let mut limit = crate::sql_budget::SqlBudget::guard(FILES);
        let revision = seed.and_then(|s| s.revision);
        Budget::default().inventory_witnesses(
            tx,
            wt,
            seed.map(|s| &s.dirty),
            |r, file, known, witness| {
                witnesses.push(Arc::new(Witness {
                    file,
                    key: r.get(2)?,
                    pending: r.get_ref(3)?.as_str_or_null()?.is_some(),
                    known: known.map(Arc::new),
                    witness,
                    feed: budget::Feed::capture(&mut limit, r)?,
                }));
                Ok(())
            },
        )?;
        #[cfg(test)]
        let fetched = witnesses.len();
        if let Some(seed) = seed {
            witnesses.extend(
                seed.base
                    .witnesses
                    .iter()
                    .filter(|w| !seed.dirty.contains(&w.file))
                    .cloned(),
            );
            witnesses.sort_unstable_by(|a, b| {
                (&a.file.project, &a.file.path).cmp(&(&b.file.project, &b.file.path))
            });
        }
        if witnesses.len() > FILES {
            return Err(Error::InvalidQuery);
        }
        Ok(Self {
            pin: pin.clone(),
            records,
            witnesses,
            revision,
            #[cfg(test)]
            fetched,
        })
    }
}
