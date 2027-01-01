//! Tentative inventory never enters the scheduler as runnable work. Wake
//! always goes through ordinary discovery, even after a complete lookup.
mod list;
use super::*;
use crate::install::DiskInstall;
use squeal_keys::packages::installed_dependencies;
use squeal_remote::{
    dormant::stack_dormant_machine,
    pools::RemotePool,
    registry::{places_meta_key, verified_reader},
    settings::{EnvironmentMode, RemoteTier},
};
use squeal_wire::runner::Places;
use std::{thread, time::SystemTime};

type Walks =
    Arc<dyn Fn(&[TestFileRef]) -> io::Result<HashMap<TestFileRef, Vec<String>>> + Send + Sync>;
type Results =
    Arc<dyn Fn(&[(TestFileRef, String)]) -> io::Result<HashMap<TestFileRef, Known>> + Send + Sync>;
type Install = (String, Option<SystemTime>);
fn install(env: &WorktreeEnv) -> io::Result<Install> {
    let disk = DiskInstall::new(env.root())?;
    let fingerprint = installed_dependencies(&disk, "")?.fingerprint;
    disk.finish()?;
    let stamp = match env.root().join("node_modules").symlink_metadata() {
        Ok(m) => Some(m.modified()?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    Ok((fingerprint, stamp))
}
struct Listed {
    scan: Scan,
    omitted: Option<usize>,
    install: Install,
}
#[derive(Default)]
pub(in crate::assembly) struct Dormant {
    walks: Option<Walks>,
    pub(in crate::assembly) results: Option<Results>,
    pub(in crate::assembly) committed: Option<carry::Committed>,
    pub inherited: HashMap<TestFileRef, Known>,
    enabled: bool,
    machine: Option<MachineCore>,
    /// `squeal_remote::places::text`, with the lanes of that pool.
    places: Option<(Option<String>, Vec<RemoteTier>)>,
    thread: Option<thread::JoinHandle<io::Result<Listed>>>,
    stop: Arc<AtomicBool>,
    revision: i64,
    install: Option<Install>,
    pub omitted: Option<usize>,
    pub provisional: bool,
    pub baseline: bool,
}
impl Drop for Dormant {
    fn drop(&mut self) {
        self.abort();
    }
}
impl Dormant {
    pub(in crate::assembly) fn abort(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
    }
    // Only exit waits. During ordinary operation the owner just signals the
    // listing, which retains its child and permit through cleanup.
    pub(in crate::assembly) fn drain(&mut self, budget: Duration) {
        let Some(t) = self.thread.take() else { return };
        let start = std::time::Instant::now();
        while !t.is_finished() {
            if start.elapsed() >= budget.min(Duration::from_secs(2)) {
                eprintln!("dormant listing: shutdown deadline");
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
        if t.join().is_err() {
            eprintln!("dormant listing panicked");
        }
    }
    pub(super) fn configure(
        &mut self,
        options: &DaemonOptions,
        entry: &str,
        stack: &squeal_remote::pools::RemoteStack,
    ) {
        if !stack.list_when_dormant {
            return;
        }
        let read = verified_reader(|k| (options.get_meta)(k));
        self.places = stack.pools.iter().find_map(|pool| {
            let RemotePool::Remote(pool) = pool else {
                return None;
            };
            let key = places_meta_key(entry, pool, options.env.root());
            let kept = key.and_then(|key| (options.get_meta)(&key));
            Some((kept, pool.lane.lanes.clone()))
        });
        self.machine = stack_dormant_machine(Some(&read), entry, stack);
        self.enabled = self.machine.is_some()
            || stack.pools.iter().all(|p| {
                p.lane()
                    .is_none_or(|l| l.environment_mode == EnvironmentMode::MatchLocal)
            });
    }
}
impl WorktreeEngine {
    pub fn dormant_walks(
        &mut self,
        read: impl Fn(&[TestFileRef]) -> io::Result<HashMap<TestFileRef, Vec<String>>>
        + Send
        + Sync
        + 'static,
    ) {
        self.remote.lookup.walks = Some(Arc::new(read));
    }
    /// Short snapshot lookup for both local startup and dormant listing.
    pub fn dormant_results(
        &mut self,
        read: impl Fn(&[(TestFileRef, String)]) -> io::Result<HashMap<TestFileRef, Known>>
        + Send
        + Sync
        + 'static,
    ) {
        self.remote.lookup.results = Some(Arc::new(read));
    }
    pub fn pending_inherited(&self) -> &HashMap<TestFileRef, Known> {
        &self.remote.lookup.inherited
    }
    pub fn tentative_inventory(&self) -> bool {
        self.remote.lookup.provisional
    }
    pub(in crate::assembly) fn leave_dormant(&mut self) {
        let d = &mut self.remote.lookup;
        d.abort();
        if d.provisional {
            d.provisional = false;
            d.baseline = true;
            self.scan = Scan::default();
            self.state = State::Dirty;
            self.scheduler.remote_dormant(false);
        }
    }
    pub(super) fn can_list_dormant(&self) -> bool {
        self.remote.lookup.enabled
            && self.inventory.index.is_none()
            && self.config.hosts.iter().all(|s| s.at().dormant_listing())
            && squeal_policy::keying_deferred(&self.config.loaded.policy) == Ok(false)
    }

    pub(in crate::assembly) fn poll_dormant(&mut self) {
        if let Err(e) = self.lookup() {
            eprintln!("dormant listing: {e}");
            if self.unlisted_debt()
                && let Some(remote) = self.remote().filter(|r| r.dormant())
            {
                start_background(remote);
            }
            self.leave_dormant();
            self.state = State::Dirty;
        }
    }
    fn lookup(&mut self) -> io::Result<()> {
        let list = self.can_list_dormant();
        let d = &mut self.remote.lookup;
        d.enabled = false;
        if list {
            d.revision = self.ledger.number();
            let (nodes, bad) = self.config.project_nodes();
            if let Some((_, e)) = bad.into_iter().next() {
                return Err(e);
            }
            self.project_nodes = nodes;
            let job = list::Job {
                env: self.config.effective.clone(),
                cli: self.reg.cli.clone(),
                nice: squeal_hosts::process::runner_nice(&self.config.loaded),
                specs: self.config.hosts.clone(),
                policy: self.config.policy.clone(),
                machine: d.machine.take(),
                places: match d.places.take() {
                    None => Places::default(),
                    Some((kept, lanes)) => squeal_remote::places::known(
                        kept.as_deref(),
                        self.reg.env.root(),
                        &lanes,
                        &self.config.loaded,
                    ),
                },
                walks: d.walks.clone(),
                stop: d.stop.clone(),
            };
            d.thread = Some(
                thread::Builder::new()
                    .name("dormant-list".into())
                    .spawn(move || job.run())?,
            );
        }
        if let Some(t) = &d.thread {
            if d.revision != self.ledger.number() {
                d.abort();
            }
            if !t.is_finished() {
                return Ok(());
            }
            let answer = d
                .thread
                .take()
                .unwrap()
                .join()
                .map_err(|_| io::Error::other("listing panicked"))??;
            if d.stop.load(Ordering::Acquire) || d.revision != self.ledger.number() {
                return Ok(());
            }
            d.install = Some(answer.install);
            d.omitted = answer.omitted;
            self.scan = answer.scan;
            d.provisional = true;
            self.watch.request_reconcile();
            return Ok(());
        }
        if !d.provisional {
            return Ok(());
        }
        if (self.inventory.index.is_none() && d.revision != self.ledger.number())
            || d.stop.load(Ordering::Acquire)
            || self.restart
            || d.install.as_ref() != Some(&install(&self.config.effective)?)
            || !self.config.same_settings(&self.config.reload(&self.reg)?)
            || !self.check_project_nodes()
        {
            return Err(io::Error::other("listing expired"));
        }
        let Some(index) = self.refresh()? else {
            self.watch.request_reconcile();
            return Ok(());
        };
        let (mut candidates, unconfirmed) = self.peer_results(&index)?;
        let mut inherited = HashMap::new();
        let fill = self.config.facts.baseline_on_start() == "lookup-then-run-missing";
        // A failure of before the restart runs once more (032-904).
        let looks = &self.second;
        let mut wake = (looks.iter()).any(|(f, key)| self.second_look_due(&index, f, key));
        for c in &self.scan.closures {
            let f = &c.test_file;
            let key = index
                .get(&self.ledger, f)
                .ok_or_else(|| io::Error::other("missing dormant key"))?;
            let runtime_ok = key.excluded.iter().all(|id| {
                let Some(path) = self
                    .ledger
                    .paths()
                    .resolve(*id)
                    .and_then(|b| str::from_utf8(b).ok())
                else {
                    return false;
                };
                match self.reg.env.root().join(path).symlink_metadata() {
                    Ok(m) => m.is_file(),
                    Err(e) => e.kind() == io::ErrorKind::NotFound && key.created.contains(id),
                }
            });
            let runtime_ok = runtime_ok && !index.conflicts.contains_key(f);
            let hit = self
                .outcomes
                .known(&self.ledger, f)
                .or_else(|| candidates.get(f))
                .filter(|k| {
                    runtime_ok
                        && !self.scan.incomplete.contains_key(f)
                        && k.key.as_deref() == Some(&key.key)
                        && !k.states.is_empty()
                        && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
                });
            wake |= runtime_ok && unconfirmed.contains(f);
            wake |= hit.is_some_and(|k| k.states.iter().any(|s| s.outcome == Outcome::Fail));
            if hit.is_some() {
                if let Some(k) = candidates.remove(f) {
                    inherited.insert(f.clone(), k);
                }
            } else {
                wake |= (fill || self.owed.contains_key(f)) && !self.manual(f);
                if !key.excluded.is_empty() || index.conflicts.contains_key(f) {
                    self.scan.incomplete.insert(
                        f.clone(),
                        host::Gap::Unverified("unverified runtime inputs".into()),
                    );
                }
            }
        }
        let r = self.remote.handle.as_ref().unwrap();
        if wake {
            start_background(r);
            self.leave_dormant();
            return Ok(());
        }
        if !r.dormant() {
            self.leave_dormant();
            return Ok(());
        }
        self.publishing = Some(self.inventory.replace(
            None,
            &self.scan,
            index,
            &mut self.ledger,
            &self.config,
        )?);
        self.remote.lookup.inherited = inherited;
        self.state = State::Publish;
        self.submit()
    }
}
