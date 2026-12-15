//! Tentative inventory never enters the scheduler as runnable work. Wake
//! always goes through ordinary discovery, even after a complete lookup.
mod list;
use super::*;
use crate::install::DiskInstall;
use squeal_keys::packages::installed_dependencies;
use squeal_remote::{
    dormant::stack_dormant_machine, registry::verified_reader, settings::EnvironmentMode,
};
use squeal_wire::HostRunner;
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
    omitted: usize,
    install: Install,
}
#[derive(Default)]
pub(in crate::assembly) struct Dormant {
    walks: Option<Walks>,
    results: Option<Results>,
    pub inherited: HashMap<TestFileRef, Known>,
    enabled: bool,
    machine: Option<MachineCore>,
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
    pub fn unresolved_dormant(&self, file: &TestFileRef) -> bool {
        self.tentative_inventory() && self.scan.incomplete.contains_key(file)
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
    pub(in crate::assembly) fn poll_dormant(&mut self) {
        if let Err(e) = self.lookup() {
            eprintln!("dormant listing: {e}");
            self.leave_dormant();
            self.state = State::Dirty;
        }
    }
    fn lookup(&mut self) -> io::Result<()> {
        let d = &mut self.remote.lookup;
        if std::mem::take(&mut d.enabled)
            && self.inventory.index.is_none()
            && self
                .config
                .hosts
                .iter()
                .all(|s| matches!(s, Spec::Js(HostRunner::Vitest | HostRunner::NodeTest, _)))
            && squeal_policy::keying_deferred(&self.config.loaded.policy) == Ok(false)
        {
            d.revision = self.ledger.number();
            self.project_nodes = self.config.project_nodes()?;
            let job = list::Job {
                env: self.config.effective.clone(),
                cli: self.reg.cli.clone(),
                specs: self.config.hosts.clone(),
                policy: self.config.policy.clone(),
                machine: d.machine.take(),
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
            d.omitted = Some(answer.omitted);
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
            || !self.config.same_settings(&Config::read(&self.reg)?)
            || !self.check_project_nodes()
        {
            return Err(io::Error::other("listing expired"));
        }
        let Some(index) = self.refresh()? else {
            self.watch.request_reconcile();
            return Ok(());
        };
        let mut candidates = HashMap::new();
        if let Some(read) = &self.remote.lookup.results {
            let files = self
                .scan
                .closures
                .iter()
                .filter_map(|c| {
                    let f = &c.test_file;
                    if self.outcomes.known(&self.ledger, f).is_some()
                        || self.scan.incomplete.contains_key(f)
                    {
                        return None;
                    }
                    Some((f.clone(), index.get(&self.ledger, f)?.key.clone()))
                })
                .collect::<Vec<_>>();
            if !files.is_empty() {
                candidates = read(&files)?;
            }
        }
        let mut inherited = HashMap::new();
        let mut miss = false;
        let mut held = false;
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
            held |= hit.is_some_and(|k| k.states.iter().any(|s| s.outcome == Outcome::Fail));
            if hit.is_some() {
                if let Some(k) = candidates.remove(f) {
                    inherited.insert(f.clone(), k);
                }
            } else {
                miss = true;
                if !key.excluded.is_empty() {
                    self.scan
                        .incomplete
                        .insert(f.clone(), "unverified runtime inputs".into());
                }
            }
        }
        let r = self.remote.handle.as_ref().unwrap();
        if held || (miss && self.config.facts.baseline_on_start() == "lookup-then-run-missing") {
            start_background(r);
            self.leave_dormant();
            return Ok(());
        }
        if !r.dormant() {
            self.leave_dormant();
            return Ok(());
        }
        self.publishing =
            Some(
                self.inventory
                    .replace(&self.scan, index, &mut self.ledger, &self.config)?,
            );
        self.remote.lookup.inherited = inherited;
        self.state = State::Publish;
        self.submit()
    }
}
