//! One bounded, successful news projection per Main epoch. Never cache an
//! effect, the observation time, consumer authority or any external probes.
use super::{images::Images, *};
use crate::consumers::Key;
#[cfg(test)]
use crate::writer::steps;
use squeal_states::counted::Counts;
use std::{sync::OnceLock, time::Instant};

#[derive(Default)]
pub(crate) struct Epoch {
    pub(crate) shared: Arc<crate::inventory::replay::History>,
    pub(crate) verified: HashSet<Arc<str>>,
    /// Which commit of `images` this is.
    pub(super) commit: u64,
    pub(super) images: Arc<Images>,
    /// Over every write that says what it touches.
    pub(super) installs: Arc<super::changes::Installs>,
    base: OnceLock<Arc<Base>>,
    news: OnceLock<Arc<Cached>>,
    /// The finished read of an epoch before this one, with only writes to
    /// consumer rows between them (032-577). A newer read replaces it.
    carried: Mutex<Option<Arc<Cached>>>,
    pub(super) durable: OnceLock<(String, Arc<evidence::Durable>, Arc<budget::Rows>)>,
    /// Of the last read for a message, which `news` never is.
    told: OnceLock<Arc<Evidence>>,
    pub(crate) current: OnceLock<Arc<Evidence>>,
    pub(crate) context: OnceLock<(String, Arc<crate::context::Inventory>)>,
    /// The worktree whose engine first differed on a file's phase, and when.
    pub(crate) disputed: OnceLock<(String, Instant)>,
}
struct Cached {
    rows: Arc<Collected>,
    guard: Guard,
    evidence: Option<Arc<Evidence>>,
}
impl Cached {
    fn answers(&self, pin: &Pin, proof: Option<&Evidence>, marked: bool) -> bool {
        self.guard.pin == *pin && self.guard.marked == marked && self.evidence.as_deref() == proof
    }

    fn read(&self, prior: View, at: i64) -> Read {
        Read {
            prior,
            rest: Default::default(),
            passes: false,
            confirmed: None,
            installed: self.rows.installed,
            rows: self.rows.clone(),
            guard: self.guard.clone(),
            at,
        }
    }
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

pub(crate) fn project(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    proof: Option<&Evidence>,
    owned: Option<&Arc<Evidence>>,
    marked: bool,
) -> Result<Read> {
    let epoch = crate::writer::epoch(tx);
    if let Some(cached) = epoch.as_ref().and_then(|e| e.news.get())
        && cached.answers(pin, proof, marked)
    {
        return Ok(cached.read(pin.view(tx)?, at));
    }
    if let Some(epoch) = &epoch
        && let Some((prior, cached)) = epoch.carried(tx, pin, proof, marked)?
    {
        return Ok(cached.read(prior, at));
    }
    let wt = &pin.key().identity().worktree_id;
    let (prior, mut read) = if let Some(e) = &epoch {
        let base = e.base(tx, pin.key())?;
        let projection = project_rows(tx, pin, proof, Some(&base), marked);
        e.images.fitted(wt, projection.is_ok());
        projection?
    } else {
        let base = Registering::base(tx, pin.key())?;
        project_rows(tx, pin, proof, base.as_ref(), marked)?
    };
    if let Some(epoch) = &epoch {
        read.guard.epoch = Arc::downgrade(epoch);
    }
    let cached = Arc::new(Cached {
        guard: read.guard.clone(),
        rows: Arc::new(read),
        evidence: owned.cloned(),
    });
    if let Some(epoch) = epoch
        && (proof.is_none() || owned.is_some())
    {
        let _ = epoch.news.set(cached.clone());
        epoch.carried.lock().unwrap().take();
    }
    Ok(cached.read(prior, at))
}

/// For a message between tool calls: only the files that it can speak of are
/// read and proven, where the store can name them (032-577).
pub(crate) fn told(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    evidence: Option<&Arc<Evidence>>,
    marked: bool,
) -> Result<Read> {
    let proof = evidence.map(AsRef::as_ref);
    let Some(all) = concerned::files(tx, pin, false)? else {
        return project(tx, pin, at, proof, evidence, marked);
    };
    let known = || {
        let sql = "SELECT count(*) FROM main.known_states INDEXED BY known_states_non_pass
            WHERE worktree_id=? AND outcome!='pass' AND outcome='fail'";
        let count = tx.query_row(sql, [&pin.key().identity().worktree_id], |r| r.get(0));
        count.map(|n: i64| n as usize)
    };
    let (most_files, most_checks) = concerned::most();
    // Beside a busy engine no fix is told: its proof is a later hook's.
    let part = concerned::part(tx, pin, at, proof.is_some())?;
    let (files, mut rest, whole) = match part {
        Some((files, rest)) => (files, rest, false),
        // A failure that was told is read only for the names of what still
        // fails. A hook has no time to read so many of them (032-668).
        None if all.len() > most_files || known()? > most_checks => {
            let news = concerned::files(tx, pin, true)?.unwrap_or_default();
            (news, Default::default(), false)
        }
        None => (all, Default::default(), true),
    };
    let mut read = limited(tx, pin, at, files, proof, marked)?;
    if proof.is_some() {
        let rows = Arc::get_mut(&mut read.rows).expect("a new read is not shared");
        rows.withheld.extend(rest.files.iter().cloned());
    }
    if !whole {
        rest.failing = concerned::unread(tx, pin, &read)?;
    }
    read.rest = rest;
    #[cfg(test)]
    {
        read.guard.others = Some(steps::without(|| others(tx, pin))?);
    }
    if let Some(epoch) = crate::writer::epoch(tx)
        && let Some(evidence) = evidence
    {
        let _ = epoch.told.set(evidence.clone());
    }
    Ok(read)
}

/// Decodes and counts a worktree's results beside its hooks, for its next Stop
/// (032-577). A commit of the same files meanwhile makes that worthless, never
/// wrong: `Images` counts them. A failure only leaves the work to the Stop.
#[cfg(feature = "daemon-allocator")]
pub(crate) fn decode_beside(scratch: &crate::scratch::Scratch, pin: &Pin) {
    let (scratch, pin) = (scratch.clone(), pin.clone());
    #[cfg(test)]
    let run = DECODING.take();
    let decode = move || {
        #[cfg(test)]
        DECODING.set(run);
        crate::writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| {
            decode(tx, pin.key())
        })
    };
    let _ = std::thread::Builder::new()
        .name("decode".into())
        .spawn(decode);
}

#[cfg(feature = "daemon-allocator")]
pub(super) fn decode(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    let wt = &key.identity().worktree_id;
    let Some(epoch) = crate::writer::epoch(tx) else {
        return Ok(());
    };
    let kept = epoch.images.seed(wt, epoch.commit);
    let Some(_until_kept) = epoch.images.begin(wt, epoch.commit) else {
        return Ok(());
    };
    let images = &epoch.images;
    let ahead = kept.is_none() && images.fits(wt) && images.admit(wt, records::count(tx, key)?);
    #[cfg(test)]
    if let Some(run) = DECODING.take() {
        run();
    }
    if ahead {
        images.keep_ahead(wt, epoch.commit, &Base::load(tx, key, None)?.into());
    }
    if epoch.context.get().is_none() {
        let store = squeal_store::Snapshot::borrowed(tx, squeal_store::StoreKind::Main);
        let facts = epoch.facts(&store, wt)?;
        let _ = epoch.context.set((wt.clone(), facts.into()));
    }
    Ok(())
}

/// Whether the next Stop would have to decode or to count every result, and
/// that can be done now. For a hook of an agent at work.
#[cfg(feature = "daemon-allocator")]
pub(crate) fn cold(tx: &Transaction<'_>, pin: &Pin) -> bool {
    let wt = &pin.key().identity().worktree_id;
    crate::writer::epoch(tx).is_some_and(|e| {
        e.images.used(pin.key());
        e.images.missing(wt, e.context.get().is_none())
    })
}

/// The recorded results of these files alone, for the planner. No other read
/// may take it for a whole one.
pub(super) fn limited(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    files: HashSet<TestFileRef>,
    proof: Option<&Evidence>,
    marked: bool,
) -> Result<Read> {
    let base = Base::of(tx, pin, &files)?;
    let (prior, mut read) = project_rows(tx, pin, proof, Some(&base), marked)?;
    read.guard.files = Some(files.into());
    if let Some(epoch) = crate::writer::epoch(tx) {
        read.guard.epoch = Arc::downgrade(&epoch);
    }
    Ok(Read {
        passes: concerned::Births::of(tx, &prior)?.is_some(),
        confirmed: None,
        prior,
        rest: Default::default(),
        installed: read.installed,
        guard: read.guard.clone(),
        rows: Arc::new(read),
        at,
    })
}

/// What a message counts of the files that it did not read. The guard does not
/// compare it: `rows::prior` reads the mark that every write of these rows
/// moves (032-871). A test build checks that here, for all tests.
#[cfg(test)]
pub(super) fn others(tx: &Transaction<'_>, pin: &Pin) -> Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for sql in [
        "SELECT check_id,outcome,validity,pending_phase FROM known_states WHERE worktree_id=? ORDER BY check_id",
        "SELECT project,path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY project,path",
    ] {
        let mut q = tx.prepare(sql)?;
        let mut rows = q.query([&pin.key().identity().worktree_id])?;
        while let Some(row) = rows.next()? {
            for i in 0..4 {
                hash.update(format!("{:?}", row.get_ref(i)?));
            }
        }
    }
    Ok(hash.finalize().into())
}

/// The guard digest of this snapshot, from the image where one is pinned.
pub(super) fn digest(tx: &Transaction<'_>, guard: &Guard) -> Result<[u8; 32]> {
    let (pin, marked) = (&guard.pin, guard.marked);
    #[cfg(test)]
    DIGESTS.set(DIGESTS.get() + 1);
    if let Some(files) = &guard.files {
        let base = Base::of(tx, pin, files)?;
        let read = proof::digest(tx, pin, Some(&base), marked)?;
        #[cfg(test)]
        if read == guard.digest
            && let Some(before) = guard.others
        {
            assert_eq!(
                steps::without(|| others(tx, pin))?,
                before,
                "changed under one mark"
            );
        }
        return Ok(read);
    }
    let base = crate::writer::epoch(tx)
        .map(|e| e.base(tx, pin.key()))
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
    #[cfg(test)]
    BUILT.set(BUILT.get() + 1);
    let mut budget = Budget::default();
    budget.marked = marked;
    let wt = &pin.key().identity().worktree_id;
    let (prior, mark, revision) = rows::prior(tx, pin, base.and_then(Base::part), &mut budget)?;
    let mut read = Collected {
        told: budget.so_far(),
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
        guard: Guard::new(pin, marked),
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

/// What a registration needs of its worktree's results, read in its own
/// transaction before it writes anything. The epoch is not to be used after the
/// first write, and a registration writes no result (`Effect::no_result`), so
/// its reads use these rows and the next hook finds them kept (032-1018).
pub(crate) struct Registering {
    worktree: String,
    facts: crate::context::Inventory,
    /// None: the time for the proof was over.
    base: Option<Arc<Base>>,
}
thread_local! {
    static REGISTERING: std::cell::RefCell<Option<Registering>> = const { std::cell::RefCell::new(None) };
}

impl Registering {
    /// None without an epoch. The registration then reads for itself.
    pub(crate) fn read(
        tx: &Transaction<'_>,
        key: &Key,
        by: Option<Instant>,
    ) -> Result<Option<Self>> {
        let Some(epoch) = crate::writer::epoch(tx) else {
            return Ok(None);
        };
        let worktree = key.identity().worktree_id.clone();
        // First: it waits for a decode beside it, which also counts.
        let base = budget::within(by, || epoch.base(tx, key))?;
        let store = squeal_store::Snapshot::borrowed(tx, squeal_store::StoreKind::Main);
        let facts = epoch.facts(&store, &worktree)?;
        Ok(Some(Self {
            worktree,
            facts,
            base,
        }))
    }

    /// Only around the registration, in the transaction that read this.
    pub(crate) fn during<T>(ahead: Option<Self>, register: impl FnOnce() -> T) -> T {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                REGISTERING.take();
            }
        }
        REGISTERING.set(ahead);
        let _reset = Reset;
        register()
    }

    pub(crate) fn facts(worktree: &str) -> Option<crate::context::Inventory> {
        REGISTERING.with_borrow(|a| {
            let ahead = a.as_ref().filter(|a| a.worktree == worktree)?;
            Some(ahead.facts.clone())
        })
    }

    /// For the consumer as it is now in `tx`: only its own rows are read again.
    fn base(tx: &Transaction<'_>, key: &Key) -> Result<Option<Base>> {
        let base = REGISTERING.with_borrow(|a| {
            let ahead = a.as_ref();
            let ahead = ahead.filter(|a| a.worktree == key.identity().worktree_id)?;
            ahead.base.clone()
        });
        let seed = base.map(|base| Seed {
            revision: base.revision,
            base,
            dirty: HashSet::new(),
        });
        seed.map(|seed| Base::load(tx, key, Some(&seed)))
            .transpose()
    }
}

impl Epoch {
    /// Whether all that it keeps for the next hook is without use by now.
    pub(crate) fn unread(&self) -> bool {
        self.images.age()
    }

    /// Without all that was read. The rows are as they were.
    pub(crate) fn rested(&self) -> Self {
        Self {
            verified: self.verified.clone(),
            shared: Arc::new(self.shared.rested()),
            ..Self::default()
        }
    }

    pub(crate) fn successor(&self, root: &Arc<str>, effect: crate::writer::Effect) -> Self {
        use crate::writer::Effect;
        let mut next = Self {
            verified: self.verified.clone(),
            shared: self.shared.clone(),
            commit: self.commit + 1,
            images: self.images.clone(),
            installs: self.installs.clone(),
            ..Self::default()
        };
        // Both are facts of one worktree's own results and keys.
        if (self.context.get()).is_some_and(|(wt, _)| effect.spares(root, wt)) {
            next.context.clone_from(&self.context);
        }
        if (self.current.get()).is_some_and(|e| effect.spares(root, &e.worktree)) {
            next.current.clone_from(&self.current);
        }
        if (self.disputed.get()).is_some_and(|(wt, _)| effect.spares(root, wt)) {
            next.disputed.clone_from(&self.disputed);
        }
        let (effect, taken) = match effect {
            Effect::Shared { own, taken, step } => {
                if let Some(step) = step {
                    next.shared = Arc::new(self.shared.next(step));
                }
                (*own, taken)
            }
            effect => (effect, vec![]),
        };
        match effect {
            Effect::Import { observations } => {
                // No evidence, projection or image survives a placement.
                // Keep only the proof of classifications already made, never
                // grant it to a root withdrawn between two groups.
                return Self {
                    verified: next.verified,
                    shared: if observations {
                        Arc::default()
                    } else {
                        next.shared
                    },
                    installs: next.installs,
                    ..Self::default()
                };
            }
            // Of a session, not of a file: a withdrawal here or in any other
            // worktree still has the proof that it can name its files.
            Effect::NoObservations => {
                return Self {
                    verified: next.verified,
                    shared: next.shared,
                    installs: next.installs,
                    ..Self::default()
                };
            }
            // Nothing carries over an arbitrary write.
            Effect::Unknown | Effect::Unchanged | Effect::Shared { .. } => {
                return Self::default();
            }
            Effect::Settlement => {
                next.durable.clone_from(&self.durable);
                let last = || self.carried.lock().unwrap().clone();
                next.carried = Mutex::new(self.news.get().cloned().or_else(last));
            }
            Effect::Files { dirty, inventory } => {
                self.images.touch(root, next.commit, dirty, inventory);
            }
            Effect::TurnEnded(session) => self.images.turn_ended(root, &session),
            Effect::Worktree => {
                next.verified.remove(root);
                self.images.end(root, next.commit);
            }
            Effect::Verified => {
                self.images.end(root, next.commit);
                next.verified.insert(root.clone());
            }
        }
        // They stay verified: a row without a key says itself that it is to be
        // looked at again.
        for (wt, files) in taken {
            self.images.taken(&wt, next.commit, files);
        }
        next
    }

    /// The carried read, when this consumer was told nothing since. From here on
    /// it is the read of this epoch. The write that ended the epoch before said
    /// that it touched consumer rows only, and those are compared here.
    fn carried(
        self: &Arc<Self>,
        tx: &Transaction<'_>,
        pin: &Pin,
        proof: Option<&Evidence>,
        marked: bool,
    ) -> Result<Option<(View, Arc<Cached>)>> {
        let old = self.carried.lock().unwrap().clone();
        let Some(old) = old.filter(|c| c.answers(pin, proof, marked)) else {
            return Ok(None);
        };
        let mut told = Budget::default();
        let (prior, ..) = rows::prior(tx, pin, None, &mut told)?;
        if told.finish() != old.rows.told {
            return Ok(None);
        }
        self.images.used(pin.key());
        let cached = Arc::new(Cached {
            rows: old.rows.clone(),
            guard: Guard {
                epoch: Arc::downgrade(self),
                ..old.guard.clone()
            },
            evidence: old.evidence.clone(),
        });
        let _ = self.news.set(cached.clone());
        self.carried.lock().unwrap().take();
        Ok(Some((prior, cached)))
    }

    fn base(&self, tx: &Transaction<'_>, key: &Key) -> Result<Arc<Base>> {
        // One commit holds one generation of a consumer.
        if let Some(base) = self.base.get().filter(|base| base.key == *key) {
            return Ok(base.clone());
        }
        let wt = &key.identity().worktree_id;
        let seed = self.images.seed(wt, self.commit);
        if seed.is_none() {
            self.images.room(wt, records::count(tx, key)?);
        }
        let base = Arc::new(Base::load(tx, key, seed.as_ref())?);
        // Its rows are what this snapshot holds, also when the proof of the
        // read then finds that the engine has published since.
        self.images.keep(wt, self.commit, &base);
        let _ = self.base.set(base.clone());
        Ok(base)
    }

    /// `context::facts`. Of the states only the files are counted that a commit
    /// touched since the last count (032-692).
    pub(crate) fn facts(
        &self,
        s: &squeal_store::Snapshot<'_>,
        wt: &str,
    ) -> Result<crate::context::Inventory> {
        let failed = |_| Error::InvalidQuery;
        let counts = match self.images.counts(wt, self.commit) {
            Some((counts, touched)) if touched.is_empty() => counts,
            // More of them are read sooner all at once.
            Some((counts, touched)) if touched.len() * 4 <= counts.files() => {
                #[cfg(test)]
                COUNTED.set(COUNTED.get() + touched.len());
                let mut counts = (*counts).clone();
                counts.reread(s, wt, &touched).map_err(failed)?;
                Arc::new(counts)
            }
            _ => {
                let counts = Counts::read(s, wt).map_err(failed)?;
                #[cfg(test)]
                COUNTED.set(COUNTED.get() + counts.files());
                counts.into()
            }
        };
        let states = counts.states();
        #[cfg(test)]
        {
            let text = |s: &squeal_states::states::WorktreeStates| {
                format!("{:?} {:?} {:?}", s.groups, s.files, s.notable)
            };
            let whole = Counts::read(s, wt).unwrap().states();
            assert_eq!(text(&states), text(&whole), "the carried count");
        }
        self.images.keep_counts(wt, self.commit, counts);
        let keys = squeal_store::repos::test_file_keys(s, wt).map_err(failed)?;
        Ok((states, keys))
    }

    /// Holds a worktree's decoded checks, or decodes them.
    pub(crate) fn warm(&self) -> bool {
        self.images.warm()
    }

    #[cfg(test)]
    pub(super) fn refetched(&self) -> usize {
        self.base.get().unwrap().fetched
    }

    pub(crate) fn evidence(&self) -> Option<&Arc<Evidence>> {
        let whole = self.news.get().and_then(|c| c.evidence.as_ref());
        self.told.get().or(whole)
    }

    pub(crate) fn admitted(&self, wt: &str) -> bool {
        self.told.get().is_some_and(|e| e.worktree == wt)
            || self
                .news
                .get()
                .is_some_and(|c| c.guard.pin.key().identity().worktree_id == wt)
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
    /// `concerned::most` of this thread, where it is set.
    pub(crate) static PART: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Files read from the store for images on this thread.
    pub(crate) static FETCHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Files whose states were counted on this thread.
    pub(crate) static COUNTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// In the next decode that a hook of this thread starts.
    pub(crate) static DECODING: std::cell::Cell<Option<Box<dyn FnOnce() + Send>>> = const { std::cell::Cell::new(None) };
    /// Guards compared by their digest on this thread.
    pub(super) static DIGESTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Projections built from every check of a worktree on this thread.
    pub(crate) static BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One immutable worktree image, as one consumer read it.
pub(super) struct Base {
    pub key: Key,
    pub records: records::Records,
    pub witnesses: Vec<Arc<Witness>>,
    pub revision: Option<i64>,
    /// Holds every file of the worktree.
    pub whole: bool,
    #[cfg(test)]
    fetched: usize,
}
pub(super) struct Seed {
    pub base: Arc<Base>,
    pub dirty: HashSet<TestFileRef>,
    pub revision: Option<i64>,
}
impl Base {
    /// Its checks, where it is not the whole worktree.
    pub fn part(&self) -> Option<&records::Records> {
        (!self.whole).then_some(&self.records)
    }

    /// Only these files, and the checks that are gone.
    fn of(tx: &Transaction<'_>, pin: &Pin, files: &HashSet<TestFileRef>) -> Result<Self> {
        let nothing = Self {
            key: pin.key().clone(),
            records: vec![],
            witnesses: vec![],
            revision: None,
            whole: false,
            #[cfg(test)]
            fetched: 0,
        };
        let seed = Seed {
            base: Arc::new(nothing),
            dirty: files.clone(),
            revision: None,
        };
        Self::load(tx, pin.key(), Some(&seed))
    }

    pub fn load(tx: &Transaction<'_>, key: &Key, seed: Option<&Seed>) -> Result<Self> {
        let wt = &key.identity().worktree_id;
        let records = records::load(tx, key, seed)?;
        #[cfg(test)]
        if seed.is_none() {
            let counted = steps::without(|| records::count(tx, key))?;
            assert_eq!(records.len(), counted, "what `Images` is told");
        }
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
            key: key.clone(),
            records,
            witnesses,
            revision,
            whole: seed.is_none_or(|s| s.base.whole),
            #[cfg(test)]
            fetched,
        })
    }

    #[cfg(test)]
    pub fn sized(tx: &Transaction<'_>, pin: &Pin, checks: usize) -> Result<Self> {
        let mut base = Self::load(tx, pin.key(), None)?;
        base.records = vec![base.records[0].clone(); checks];
        Ok(base)
    }
}
