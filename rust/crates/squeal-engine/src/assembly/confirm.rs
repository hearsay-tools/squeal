//! Compare a published selection before spending a denial. No store reads or
//! writes while waiting for the producer. Keep the final disk pass for ack.
use super::*;
use crate::{
    install::{DiskInstall, lockfile},
    listing::Pass,
};
use std::time::Instant;

impl WorktreeEngine {
    /// Host retirement keeps a complete listing, but a hook must not open
    /// another planning session on a machine that has gone to sleep.
    pub fn sleeping_pytest(&self) -> bool {
        self.state == State::Quiet
            && self
                .inventory
                .admissions
                .values()
                .any(|a| matches!(&**a, host::Admission::PeerPython(p) if p.asleep()))
    }
    pub(super) fn remote_pytest(&self) -> bool {
        let mut producers = self.inventory.admissions.values();
        producers.any(|a| matches!(**a, host::Admission::PeerPython(_)))
    }
    /// Only live, complete local JS sessions can refresh by comparison alone.
    /// A native graph probe runs between reading the producer and confirming
    /// it for a denial. Skipping that probe can miss a late install or image change.
    pub fn can_confirm_refresh(&self) -> bool {
        !self.tentative_inventory()
            && self.hosts.len() == self.config.hosts.len()
            // Every live JS part gets a cache entry at publication, even
            // if none of its walks are reusable. Drift revokes that proof.
            && self.cache.len() == self.hosts.iter().filter(|h| !matches!(h, Host::Failed)).count()
            && self.hosts.iter().all(|h| match h {
                Host::Js(_) => h.omitted().is_some(),
                Host::Failed => true,
                _ => false,
            })
    }

    /// The same with pytest here, whose session cannot tell. Its import graph
    /// comes from files that the disk pass compares and from the environment
    /// that its admission reads again, so a listing that nothing was withdrawn
    /// from since stands if both do (032-981). Whoever asks this reads the
    /// producers first and the disk after them. For a hook a container is listed
    /// again.
    pub fn can_ask_producers(&self) -> bool {
        self.can_ask(false)
    }
    /// `workers`: a container's worker is asked too. It alone can tell whether
    /// its last listing stands (`container/kept.rs`, 032-982). So is the lane of
    /// a run on a machine: it names its files and environment again (032-1032).
    pub(super) fn can_ask(&self, workers: bool) -> bool {
        let live = |h: &&Host| !matches!(h, Host::Failed);
        let routed = |h: &Host| matches!(h, Host::Routed(r) if r.native.is_none());
        let js = |h: &&Host| matches!(h, Host::Js(_)) || routed(h);
        let awake = || (self.remote()).is_some_and(|r| !r.dormant() && r.why().is_none());
        let peer = |spec: &Spec| {
            let project = spec.required_project();
            let proof = project.and_then(|p| self.inventory.admissions.get(p));
            proof.is_some_and(|a| matches!(&**a, host::Admission::PeerPython(p) if !p.asleep()))
        };
        let admitted = |spec: &Spec| {
            let project = spec.required_project();
            let proof = project.and_then(|p| self.inventory.admissions.get(p));
            proof.is_some_and(|a| a.local_selection().is_some())
        };
        self.can_confirm_refresh()
            || !self.tentative_inventory()
                && !self.inventory.partial
                && self.inventory.withdrawals == Some(self.withdrawals)
                && self.hosts.len() == self.config.hosts.len()
                && self.hosts.iter().any(|h| live(&h))
                && self.cache.len() == self.hosts.iter().filter(js).count()
                && self
                    .hosts
                    .iter()
                    .zip(&self.config.hosts)
                    .all(|(h, spec)| match h {
                        Host::Js(_) => h.omitted().is_some(),
                        Host::Pytest(_) => admitted(spec),
                        Host::Container(_) => workers,
                        Host::Routed(r) => {
                            workers
                                && awake()
                                && h.healthy()
                                && h.omitted().is_some()
                                && (r.native.is_none() || peer(spec))
                        }
                        Host::Failed => true,
                        _ => false,
                    })
    }

    /// A JS listing is due or under way, here or on an awake routed lane. A
    /// reader that arrives now can wait for its publication and compare that
    /// with the producers and disk, as for one published before the call.
    /// Asking for another pass adds no proof, and frequent readers would keep
    /// the listing from ever finishing (032-525). That holds as well for the
    /// listing that follows a failed step: its problem stays until it ends
    /// (032-546). A native graph cannot be compared, so its reader still needs
    /// a new pass.
    pub fn can_join_discovery(&self) -> bool {
        !self.control().ready
            && self.state != State::Quiet
            && !self.held()
            && !self.tentative_inventory()
            && self
                .remote()
                .is_none_or(|r| !r.dormant() && r.why().is_none())
            && self.config.hosts.iter().all(|h| matches!(h, Spec::Js(..)))
    }

    /// Compact status may wait for routed JS discovery and compare its
    /// publication with disk. This does not grant incremental scan reuse,
    /// confirm native graphs or let a tentative dormant listing certify a pass.
    pub fn can_compare_routed_status(&self) -> bool {
        !self.tentative_inventory()
            && self
                .remote()
                .is_some_and(|r| !r.dormant() && r.why().is_none())
            && self.hosts.len() == self.config.hosts.len()
            && self.hosts.iter().all(|h| {
                matches!(h, Host::Routed(r) if r.native.is_none())
                    && h.healthy()
                    && h.omitted().is_some()
            })
    }

    /// Between the engine's pass and journal capture a manifest can redirect
    /// imports without changing a single installed package. Check shared runner
    /// inputs and optional locks too. A tsconfig can extend any JSON file.
    pub(super) fn shared_stands(&self, index: &Index, pass: &Pass) -> io::Result<bool> {
        use crate::revision::{Content, Disk, Source};
        let t=std::time::Instant::now();let c=late_cpu();let info=Touch{t,c};
        if !self.listing.same_checkout(pass)? {emit("CHECKOUT");
            return Ok(false);
        }
        emit(&format!("GIT {} {}",t.elapsed().as_micros(),late_cpu().saturating_sub(c)));
        let mut disk = Disk::new(self.listing.root(), self.listing.format(), || 0)?;
        let mut shared = index.shared.clone();
        for id in self.listing.members().chain(self.keying.exact_inputs()) {
            let path =
                str::from_utf8(self.ledger.paths().require(id)?).map_err(io::Error::other)?;
            if (path.ends_with(".json") || !scan::bytes_alone(path))
                && !path.split('/').any(|p| p == "node_modules")
            {
                shared.insert(id);
            }
        }
        emit(&format!("SIZE {} {} {}",shared.len(),self.listing.members().count(),self.keying.exact_inputs().count()));
        for id in shared {
            let name = self.ledger.paths().require(id)?;
            let stat = disk.stat(name)?;
            match (self.ledger.hash(id), stat) {
                (Content::Absent, None) => (),
                (Content::Present(_), Some(s)) if self.ledger.reuses(id, s) => (),
                (Content::Present(hash), Some(_))
                    if disk.hash(name)?.as_deref() == Some(hash) && disk.stat(name)? == stat =>
                {
                    ()
                }
                _ => {emit(&format!("DROP {:?} {:?} {:?}",String::from_utf8_lossy(name),self.ledger.hash(id),stat));return Ok(false)},
            }
        }
        emit("SHARED");Ok(true)
    }

    /// Synchronous convenience for callers without an owner loop.
    pub fn confirm_inputs(&mut self, at: i64) -> io::Result<bool> {
        let end = Instant::now() + self.reg.call_timeout;
        loop {
            if let Some(ok) = self.poll_confirm_inputs(at, end)? {
                return Ok(ok);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub(super) fn withdraw_producers(&mut self) {
        self.withdraw_next = true;
        self.invalidate_installs();
        self.reconcile();
    }
    /// Packages moved, or something that no comparison could tell.
    fn invalidate_installs(&mut self) {
        let now = self.inventory.index.is_some().then(|| self.installs(None));
        let now = now.and_then(io::Result::ok);
        match now.and_then(|now| self.only_folders_moved(&now)) {
            Some(_) => self.restart_hosts(),
            None => self.invalidate_hosts(),
        }
    }
    pub(super) fn watch_check_pending(&mut self) -> io::Result<bool> {
        if matches!(self.state, State::Quiet | State::Ready)
            && self
                .deferred
                .as_ref()
                .is_some_and(|b| b.reconcile && b.paths.is_empty())
        {
            match self.producers_current(None)? {
                None => return Ok(true),
                Some(false) => {
                    self.withdraw_next = true;
                    self.invalidate_hosts();
                }
                Some(true) => (),
            }
        }
        Ok(false)
    }
    /// Poll with the original absolute deadline until Some. Abandon a pending
    /// request explicitly if its caller goes away.
    pub fn poll_confirm_inputs(&mut self, at: i64, end: Instant) -> io::Result<Option<bool>> {
        self.poll_comparison(at, end, false)
    }
    /// For a caller that asks about files by name, which a first part can
    /// answer too (032-715). Read `named_view` in the same turn.
    pub fn poll_confirm_named(&mut self, at: i64, end: Instant) -> io::Result<Option<bool>> {
        self.poll_comparison(at, end, true)
    }
    fn poll_comparison(&mut self, at: i64, end: Instant, named: bool) -> io::Result<Option<bool>> {
        if Instant::now() >= end {
            self.abandon_confirmation();
            return Err(io::ErrorKind::TimedOut.into());
        }
        let control = self.control();
        if !self.comparable(named) || (control.quiet && !self.can_compare_asleep()) {
            self.abandon_confirmation();
            return Ok(Some(false));
        }
        let result = self.compare(at, end, named);
        if let Err(error) = &result {
            if error.kind() == io::ErrorKind::TimedOut {
                self.abandon_confirmation();
            } else {
                self.withdraw_producers();
            }
        }
        result
    }
    /// Whether an input that the published keys hold as absent exists now, at a
    /// path the listing does not look at: git says nothing when one appears in
    /// a nested checkout. A new publication withholds that read, so one file
    /// withdraws the keys once. A failed look is keying's to report.
    pub(super) fn absent_input_appeared(&self, pass: &Pass) -> io::Result<bool> {
        let Some(index) = &self.inventory.index else {
            return Ok(false);
        };
        // After a pass that took every key, nothing rests on them until the
        // next publication. Any other pass can have left some (032-672).
        if self.bare
            && !index.fresh(&self.ledger)
            && self.state != State::Quiet
            && self.standing() != Standing::Yes
        {
            return Ok(false);
        }
        let mut inputs = pass
            .unseen()
            .iter()
            .filter(|id| index.misses(**id))
            .peekable();
        if inputs.peek().is_none() {
            return Ok(false);
        }
        let source = DiskInstall::new(self.reg.env.root())?;
        for &id in inputs {
            let Ok(path) = str::from_utf8(self.ledger.paths().require(id)?) else {
                continue;
            };
            if !lockfile(path) && source.holds(path).unwrap_or(true) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn comparable(&self, named: bool) -> bool {
        let c = self.control();
        c.ready || c.standing == Standing::Yes || named && c.named() == Standing::Yes
    }
    fn compare(&mut self, at: i64, end: Instant, named: bool) -> io::Result<Option<bool>> {
        let Some(current) = self.producers_current(Some(end))? else {
            return Ok(None);
        };
        // environment_moved includes Config::read and same_settings, even for
        // changes outside the files reported by git.
        let moved = !current || self.environment_moved()? || !self.check_project_nodes();
        if Instant::now() >= end {
            if moved {
                self.withdraw_producers();
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        // Flush even debouncing hints *before* the observation. Events arriving
        // during the pass belong to the next turn. Keep the batch on failure.
        self.watch.request_reconcile();
        let mut batch = self.watch.drain(self.now).expect("forced full watch drain");
        if let Some(deferred) = self.deferred.take() {
            batch.paths.extend(deferred.paths);
            batch.paths.sort_unstable();
            batch.paths.dedup();
            batch.lost = deferred.lost.or(batch.lost);
        }
        // As in `stage`: closed hosts open for an event even if git sees no
        // change, since the next runner may find one.
        let closed = self.state == State::Quiet;
        let hinted = closed && !batch.paths.is_empty();
        self.listing.set_deadline(Some(end));
        let pass = self.observe(&batch, at);
        if pass.is_err() {
            self.deferred = Some(batch);
        }
        self.listing.set_deadline(None);
        // A timeout cannot erase evidence already observed before the disk pass.
        if moved
            && pass
                .as_ref()
                .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut)
        {
            self.withdraw_producers();
        }
        let mut check = match pass {
            // Not confirmed, and the next look takes the hints. The runs go on.
            Err(e) if self.looks_again(&e) => {
                if moved {
                    self.withdraw_producers();
                }
                return Ok(Some(false));
            }
            pass => pass?,
        };
        check.environment_confirmed = !moved;
        if moved {
            self.invalidate_installs();
            check.force_withdrawal = true;
        } else if closed && (hinted || check.withdraws(&self.ledger)) {
            check.force_withdrawal = true;
            self.state = State::Dirty;
        } else if !check.withdraws(&self.ledger) {
            if Instant::now() >= end {
                return Err(io::ErrorKind::TimedOut.into());
            }
            return Ok(Some(self.comparable(named)));
        }
        self.pass = Some(check);
        self.submit()?;
        Ok(Some(false))
    }
}

struct Touch{t:std::time::Instant,c:u64}
impl Drop for Touch{fn drop(&mut self){emit(&format!("LATE {} {}",self.t.elapsed().as_micros(),late_cpu().saturating_sub(self.c)))}}
fn late_cpu()->u64{std::fs::read_to_string("/proc/thread-self/schedstat").unwrap().split_whitespace().next().unwrap().parse::<u64>().unwrap()/1000}
fn emit(msg:&str){use std::io::Write as _;let mut f=std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_LOG")).unwrap();let _=writeln!(f,"{msg}");}
