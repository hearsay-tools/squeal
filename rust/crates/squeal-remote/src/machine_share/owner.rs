use super::*;
use crate::{disk_recheck::DiskRecheck, provider::MachineRequest, ssh};

// Only a fresh provider answer can be pending. A machine that lost a
// confirmed lease must never be registered again as a fresh allocation.
pub(super) struct PendingFresh {
    pub machine: Box<dyn RemoteMachine>,
    pub stale: Option<MachineRecord>,
}

pub(super) struct Owner<'a> {
    pub o: Arc<ShareOptions>,
    pub shared: Arc<Shared>,
    pub provider: &'static dyn RemoteMachineProvider,
    pub db: Registry<'a>,
    pub lease: ShareLease<'a>,
    pub slot: Option<Arc<LeaseSlot>>,
    pub claimant: Claimant<'a>,
    pub live: &'a dyn Fn(&Path) -> Liveness,
    pub template: &'a str,
    pub machine: Option<Box<dyn RemoteMachine>>,
    pub pending: Option<PendingFresh>,
    pub target: SshTarget,
    pub incarnation: u64,
    pub disk: DiskRecheck,
    pub budget: ReplacementBudget,
    pub degraded: bool,
}

pub(super) fn run(
    o: Arc<ShareOptions>,
    provider: &'static dyn RemoteMachineProvider,
    shared: Arc<Shared>,
    events: mpsc::Sender<Message>,
    recv: mpsc::Receiver<Message>,
) {
    let path = registry_path(&o.env);
    let db = Registry::new(&path);
    let template = (provider.traits().template)(&o.lane.provider_config);
    let live = |root: &Path| {
        o.daemon_live
            .as_ref()
            .map_or_else(|| recorded_daemon_liveness(root, (o.now)()), |f| f(root))
    };
    let pool = o.pool.as_ref().map(JsString::from);
    let claimant = Claimant {
        worktree_id: &o.worktree_id,
        worktree_root: o.env.root(),
        group: MachineGroup {
            provider: &o.lane.provider.clone().into(),
            repository_key: &o.repository_key.clone().into(),
            template: &template.clone().into(),
            pool: pool.as_ref(),
        },
    };
    let slot = o.slot.as_ref().map(|inner| {
        Arc::new(LeaseSlot {
            inner: inner.clone(),
            releasing: AtomicBool::new(false),
        })
    });
    let lease = ShareLease::new(share::ShareOptions {
        registry: db,
        claimant,
        scope: machine_scope(),
        cap: KeepCap {
            keep: o.lane.keep,
            keep_hours: o.lane.keep_hours,
        },
        daemon_live: &live,
        heartbeat: o.heartbeat,
        now: o.now.clone(),
        slot: slot.clone().map(|s| s as Arc<dyn CarriedSlot>),
        notify: Arc::new(move |event| {
            let _ = events.send(Message::Event(event));
        }),
    });
    let mut owner = Owner {
        o: o.clone(),
        shared,
        provider,
        db,
        lease,
        slot,
        claimant,
        live: &live,
        template: &template,
        machine: None,
        pending: None,
        target: SshTarget::default(),
        incarnation: 0,
        disk: DiskRecheck::default(),
        budget: ReplacementBudget::default(),
        degraded: false,
    };
    loop {
        let msg = match owner.idle_after() {
            Some(wait) => match recv.recv_timeout(wait) {
                Ok(msg) => msg,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    owner.idle();
                    continue;
                }
            },
            None => match recv.recv() {
                Ok(msg) => msg,
                Err(_) => break,
            },
        };
        match msg {
            Message::Run(job) => job(&mut owner),
            Message::Event(event) => owner.event(event),
            Message::Exit => break,
        }
    }
    owner.exit();
}

impl Owner<'_> {
    pub fn ended(&self) -> bool {
        self.shared.exit.load(Ordering::Acquire)
    }
    pub fn log(&self, s: impl AsRef<str>) {
        (self.o.log)(s.as_ref())
    }
    pub fn track(&self, result: std::io::Result<()>) {
        if let Err(e) = result {
            self.log(format!("remote machines file not written: {e}"))
        }
    }
    pub fn request(&self) -> MachineRequest<'_> {
        let o = &self.o;
        MachineRequest {
            repository_key: &o.repository_key,
            worktree_id: &o.worktree_id,
            common_dir: &o.common_dir,
            remote_urls: &o.remote_urls,
            node_version: &o.node_version,
            log: o.log.clone(),
            env: &o.env,
            cancelled: Some(&self.shared.exit),
            claimed: None,
            pool: o.pool.as_deref(),
            slot_index: held_slot_index(o.slot.as_deref()),
        }
    }
    pub fn publish(&self, awake: bool) -> Option<Machine> {
        *self.shared.slept.lock().unwrap() = None;
        let view = self.machine.as_ref().map(|m| {
            let git = m.git_current();
            let capabilities = m.capabilities();
            let mut ssh = self.target.clone();
            if let Some(socket) = socket(&self.o, &ssh, m.id()) {
                let minutes = self
                    .o
                    .lane
                    .idle_sleep_minutes_of(capabilities.sleep_on_idle);
                ssh = ssh::multiplexed(
                    &ssh,
                    &socket,
                    if minutes > 0. { minutes * 60. } else { 600. },
                );
            }
            Machine {
                id: m.id().into(),
                provider: m.provider().into(),
                ssh,
                places: m.places().clone(),
                capabilities,
                awake,
                incarnation: self.incarnation,
                git_current: capabilities.has_git_repository && git.unwrap_or(true),
                managed_git: git.is_some(),
            }
        });
        *self.shared.current.lock().unwrap() = view.clone();
        view
    }
    pub fn awake(&self) -> bool {
        self.shared
            .current
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|m| m.awake)
    }
    pub fn lost(&mut self) {
        self.publish(false);
        self.disk.wake();
        if let Some(m) = &self.machine {
            close(&self.o, &self.target, m.id());
        }
    }
}
fn socket(o: &ShareOptions, target: &SshTarget, id: &str) -> Option<PathBuf> {
    ssh::control_socket(target, id, o.env.root(), o.env.temp())
}
pub(super) fn close(o: &ShareOptions, target: &SshTarget, id: &str) {
    if let Some(socket) = socket(o, target, id) {
        ssh::close_master(&o.env, target, &socket, ssh::CLOSE_MASTER_MS)
    }
}

// ShareLease stops its heartbeat before its atomic machine + slot release.
// Do not hand the slot back to the router's heartbeat in that interval: a
// renewal seeing the deleted slot would claim it again just before forget().
pub(super) struct LeaseSlot {
    inner: Arc<dyn CarriedSlot>,
    pub releasing: AtomicBool,
}
impl CarriedSlot for LeaseSlot {
    fn held(&self) -> Option<String> {
        self.inner.held()
    }
    fn claim(&self, cancel: Option<&AtomicBool>) -> std::io::Result<bool> {
        self.inner.claim(cancel)
    }
    fn forget(&self) {
        self.inner.forget()
    }
    fn carry(&self, on: bool) {
        if on || !self.releasing.load(Ordering::Acquire) {
            self.inner.carry(on)
        }
    }
}

impl PendingFresh {
    pub(super) fn record(&self, owner: &Owner<'_>, wait: Duration) -> std::io::Result<bool> {
        let mut record = crate::provider::record_of(
            &*self.machine,
            &owner.request(),
            (owner.o.now)(),
            Some(owner.template),
        );
        owner.db.try_change_within(wait, |rows| {
            // A private claim is not a shared lease. Compare the entire persisted
            // claim (including its lease stamp) again on every publication attempt.
            if let Some(old) = self.stale.as_ref().filter(|m| !m.shareable()) {
                let mut candidates = rows.iter().enumerate().filter(|(_, m)| {
                    MachineKey::of(old).matches(m)
                        || (m.provider == record.provider
                            && m.worktree_id == record.worktree_id
                            && !m.shareable())
                });
                let Some((index, current)) = candidates.next() else {
                    return false;
                };
                if candidates.next().is_some()
                    || current.worktree_id != record.worktree_id
                    || current.worktree_root != record.worktree_root
                    || current.status != crate::provider::MachineStatus::Awake
                    || crate::registry::record_json(current) != crate::registry::record_json(old)
                {
                    return false;
                }
                if current.id == record.id {
                    record.created_at = current.created_at;
                }
                rows.remove(index);
            }
            // A replacement may have a new ID, never an existing shared ID.
            if rows.iter().any(|m| {
                MachineKey::of(&record).matches(m) && (record.shareable() || m.shareable())
            }) {
                return false;
            }
            let stale = self
                .stale
                .as_ref()
                .filter(|old| old.shareable())
                .filter(|old| {
                    !rows.iter().any(|m| {
                        MachineKey::of(old).matches(m)
                            && m.status == crate::provider::MachineStatus::Deleting
                    })
                });
            share::recording_acquired(rows, record, stale);
            true
        })
    }
}
