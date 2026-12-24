//! One bounded, successful news projection per Main epoch. Never cache an
//! effect, the observation time, consumer authority or any external probes.
use super::{images::Images, *};
use std::sync::OnceLock;

#[derive(Default)]
pub(crate) struct Epoch {
    pub(crate) verified: HashSet<Arc<str>>,
    /// Which commit of `images` this is.
    commit: u64,
    images: Arc<Images>,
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
    marked: bool,
) -> Result<Read> {
    project(tx, pin, at, Some(evidence), Some(evidence), marked)
}

pub(super) fn project(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    proof: Option<&Evidence>,
    owned: Option<&Arc<Evidence>>,
    marked: bool,
) -> Result<Read> {
    let epoch = crate::writer::epoch(tx);
    if let Some(cached) = epoch.as_ref().and_then(|e| e.news.get())
        && cached.rows.guard.pin == *pin
        && cached.evidence.as_deref() == proof
        && cached.rows.guard.marked == marked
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
        let base = e.base(tx, pin)?;
        let projection = project_rows(tx, pin, proof, Some(&base), marked);
        e.images.fitted(wt, projection.is_ok());
        projection?
    } else {
        project_rows(tx, pin, proof, None, marked)?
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

/// The guard digest of this snapshot, from the image where one is pinned.
pub(super) fn digest(tx: &Transaction<'_>, pin: &Pin, marked: bool) -> Result<[u8; 32]> {
    #[cfg(test)]
    DIGESTS.set(DIGESTS.get() + 1);
    let base = crate::writer::epoch(tx)
        .map(|e| e.base(tx, pin))
        .transpose()?;
    proof::digest(tx, pin, base.as_deref(), marked)
}

#[cfg(test)]
pub(super) fn scan(
    tx: &Transaction<'_>,
    pin: &Pin,
    proof: Option<&Evidence>,
) -> Result<(View, Collected)> {
    project_rows(tx, pin, proof, None, false)
}

fn project_rows(
    tx: &Transaction<'_>,
    pin: &Pin,
    proof: Option<&Evidence>,
    base: Option<&Base>,
    marked: bool,
) -> Result<(View, Collected)> {
    let mut budget = Budget::default();
    budget.marked = marked;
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
        withheld: HashSet::new(),
        guard: Guard {
            pin: pin.clone(),
            digest: [0; 32],
            marked,
            epoch: Default::default(),
            equal: Default::default(),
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
        let mut next = Self {
            verified: self.verified.clone(),
            commit: self.commit + 1,
            images: self.images.clone(),
            ..Self::default()
        };
        // Both are facts of one worktree's own results and keys.
        if (self.context.get()).is_some_and(|(wt, _)| effect.spares(root, wt)) {
            next.context.clone_from(&self.context);
        }
        if (self.current.get()).is_some_and(|e| effect.spares(root, &e.worktree)) {
            next.current.clone_from(&self.current);
        }
        match effect {
            // Nothing carries over an arbitrary write.
            Effect::Unknown | Effect::Unchanged => return Self::default(),
            Effect::Settlement => next.durable.clone_from(&self.durable),
            Effect::Files { dirty, inventory } => {
                self.images.touch(root, next.commit, dirty, inventory);
            }
            Effect::Worktree => {
                next.verified.remove(root);
                self.images.end(root, next.commit);
            }
            Effect::Verified { alone } => {
                if alone {
                    self.images.end(root, next.commit);
                } else {
                    // It also took keys from peers.
                    next = Self::default();
                }
                next.verified.insert(root.clone());
            }
        }
        next
    }

    fn base(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<Arc<Base>> {
        if let Some(base) = self.base.get().filter(|base| base.pin == *pin) {
            return Ok(base.clone());
        }
        let wt = &pin.key().identity().worktree_id;
        let base = Arc::new(Base::load(
            tx,
            pin,
            self.images.seed(wt, self.commit).as_ref(),
        )?);
        // Its rows are what this snapshot holds, also when the proof of the
        // read then finds that the engine has published since.
        self.images.keep(wt, self.commit, &base);
        let _ = self.base.set(base.clone());
        Ok(base)
    }

    /// Holds a worktree's decoded checks.
    pub(crate) fn warm(&self) -> bool {
        self.images.warm()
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

impl Witness {
    pub fn replay(&self, b: &mut Budget, revision: Option<i64>) -> Result<()> {
        self.feed.replay(b, revision)?;
        if let Some((key, value)) = &self.witness {
            b.replay_witness(key, value)?;
        }
        Ok(())
    }
}

#[cfg(test)]
thread_local! {
    /// Files read from the store for images on this thread.
    pub(super) static FETCHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Guards compared by their digest on this thread.
    pub(super) static DIGESTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One immutable worktree image, as one consumer read it.
pub(super) struct Base {
    pin: Pin,
    pub records: records::Records,
    pub witnesses: Vec<Arc<Witness>>,
    pub revision: Option<i64>,
    #[cfg(test)]
    fetched: usize,
}
pub(super) struct Seed {
    pub base: Arc<Base>,
    pub dirty: HashSet<TestFileRef>,
    pub revision: Option<i64>,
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
        #[cfg(test)]
        FETCHED.set(FETCHED.get() + fetched);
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

    #[cfg(test)]
    pub fn sized(tx: &Transaction<'_>, pin: &Pin, checks: usize) -> Result<Self> {
        let mut base = Self::load(tx, pin, None)?;
        base.records = vec![base.records[0].clone(); checks];
        Ok(base)
    }
}
