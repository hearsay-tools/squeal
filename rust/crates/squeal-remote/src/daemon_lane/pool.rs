use super::*;
#[derive(Default)]
struct Health {
    degraded: Option<String>,
    idle: Option<f64>,
    released: bool,
}
struct Tracked {
    lane: Weak<Lane>,
    counted: bool,
    wakes: bool,
}
pub struct Pool {
    pub(super) o: Arc<DaemonOptions>,
    pub(super) key: String,
    pub(super) config: LanePool,
    pub(super) share: Arc<SharedMachine>,
    pub(super) slot: Option<Arc<RouterSlot>>,
    pub(super) execs: ExecLanes,
    lanes: Mutex<Vec<Tracked>>,
    health: Mutex<Health>,
    asleep: AtomicBool,
    publish: Log,
}
impl Pool {
    pub(super) fn new(
        o: Arc<DaemonOptions>,
        key: String,
        config: LanePool,
        ctx: Option<PoolContext>,
    ) -> Result<Arc<Self>> {
        // Only for the text that a provider hands to its machine at its start: a
        // Node that moves later (032-1275) does not reach this one.
        let node = &o.machine.lock().unwrap().node_version.clone();
        let mut opts = if let Some(c) = &ctx {
            c.share_options(node)
        } else {
            let id =
                squeal_store::layout::worktree_id_of_real_path(&o.env.root().to_string_lossy());
            let mut s = ShareOptions::new(o.env.clone(), config.lane.clone(), &key, &id, node);
            s.log = o.log.clone();
            s.daemon_live = o.daemon_live.clone();
            s.now = o.now.clone();
            s.heartbeat = o.heartbeat;
            s
        };
        opts.common_dir = o.common_dir.clone();
        opts.remote_urls = remote_urls(&o.common_dir);
        // The machine outlives individual runners. Its callbacks must never retain
        // the pool or synchronously send work to the machine mailbox.
        let owner = Arc::new(OnceLock::<Weak<Pool>>::new());
        let disk = owner.clone();
        let idle = owner.clone();
        opts.note = Arc::new(move |line| {
            if let Some(p) = disk.get().and_then(Weak::upgrade) {
                p.o.say(line, REMOTE_DISK_TOPIC);
                p.health.lock().unwrap().degraded = line
                    .split_once(" degraded disk: ")
                    .and_then(|(_, s)| s.split_once("; runs go there anyway"))
                    .map(|(s, _)| format!("degraded disk: {s}"));
                p.summarize()
            }
        });
        opts.idle_released = Arc::new(move |minutes| {
            if let Some(p) = idle.get().and_then(Weak::upgrade) {
                p.health.lock().unwrap().idle = Some(minutes);
                p.summarize()
            }
        });
        let share = share_machine(opts)?;
        let asleep =
            AtomicBool::new(ctx.is_none() && config.lane.start_of() == LaneStart::OnDemand);
        let slot = ctx.as_ref().map(|c| c.slot.clone());
        let publish: Log = if let Some(c) = ctx {
            c.summary
        } else {
            let out = o.clone();
            Arc::new(move |text| out.say(text, REMOTE_SUMMARY_TOPIC))
        };
        let execs = host::execs(o.clone(), share.clone(), &config, slot.clone());
        let pool = Arc::new(Self {
            o,
            key,
            config,
            share,
            slot,
            execs,
            lanes: Mutex::default(),
            health: Mutex::default(),
            asleep,
            publish,
        });
        owner.set(Arc::downgrade(&pool)).unwrap();
        Ok(pool)
    }
    pub fn kept_eager_by(&self) -> Option<RemoteRunner> {
        let l = &self.config.lane;
        if self.slot.is_some() || l.start_of() != LaneStart::OnDemand {
            return None;
        }
        runners_used(self.o.env.root(), &(self.o.policy)())
            .into_iter()
            .find(|r| !l.runners.contains(r))
    }
    pub fn dormant(&self) -> bool {
        self.asleep.load(Ordering::Acquire) && self.kept_eager_by().is_none()
    }
    pub fn wake(&self) {
        if self.asleep.swap(false, Ordering::AcqRel) {
            self.o.say(
                &format!("remote {}: woken for test work", self.config.lane.label()),
                REMOTE_TOPIC,
            );
            self.connect_wakes();
            self.summarize()
        }
    }
    fn tracked(&self, which: impl Fn(&Tracked) -> bool) -> Vec<Arc<Lane>> {
        self.lanes
            .lock()
            .unwrap()
            .iter()
            .filter(|l| which(l))
            .filter_map(|l| l.lane.upgrade())
            .collect()
    }
    pub fn own_lanes(&self) -> Vec<Arc<Lane>> {
        self.tracked(|l| l.counted)
    }
    pub(super) fn reach(&self) -> Reach {
        let lanes = self.own_lanes();
        let reports: Vec<_> = lanes.iter().map(|l| (l.target(), l.report())).collect();
        let of = |state, word: &str| {
            let (target, report) = reports.iter().find(|(_, r)| r.state == state)?;
            let why = report.reason.as_deref().map(|why| format!(" ({why})"));
            Some(format!("remote {target} {word}{}", why.unwrap_or_default()))
        };
        if of(LaneState::Connecting, "").is_some() {
            Reach::Trying
        } else if let Some(why) = of(LaneState::Unreachable, "unreachable") {
            Reach::Lost(why)
        } else if let Some(why) = of(LaneState::Refused, "refused") {
            Reach::Refused(why)
        } else {
            Reach::Open
        }
    }
    pub(super) fn track(&self, lane: &Arc<Lane>, counted: bool, wakes: bool) {
        let mut lanes = self.lanes.lock().unwrap();
        lanes.retain(|l| l.lane.strong_count() > 0);
        lanes.push(Tracked {
            lane: Arc::downgrade(lane),
            counted,
            wakes,
        });
        drop(lanes);
        if wakes && !self.dormant() {
            lane.connect_now()
        }
        if counted {
            self.summarize()
        }
    }
    pub fn summary(&self) -> String {
        let l = &self.config.lane;
        if self.dormant() {
            let core = dormant_machine(
                Some(&verified_reader(|k| (self.o.get_meta)(k))),
                &self.key,
                &self.config,
            );
            return dormant_line(&l.provider, core.as_ref());
        }
        let reports = self
            .own_lanes()
            .iter()
            .map(|l| l.report())
            .collect::<Vec<_>>();
        let mut h = self.health.lock().unwrap();
        if reports.iter().any(|r| r.state != LaneState::Asleep) {
            h.idle = None
        }
        if !h.released
            && let Some(n) = h.idle
        {
            return format!("{IDLE_RELEASED_PREFIX}{n} min idle; the next run claims one");
        }
        let m = self.share.current();
        remote_summary_line(&SummaryInput {
            provider: &l.provider,
            machine: m.as_ref().map(|m| m.id.as_str()).or(l.target.as_deref()),
            lanes: &l.lanes.iter().map(|t| t.as_str()).collect::<Vec<_>>(),
            runners: &l.runners.iter().map(|r| r.id()).collect::<Vec<_>>(),
            planning: l.planning,
            environment_mode: l.environment_mode,
            reports: &reports,
            degraded_disk: h.degraded.as_deref(),
            released: h.released,
            sleeps_on_idle: m.as_ref().is_some_and(|m| m.capabilities.sleep_on_idle),
        })
        .unwrap_or_else(|_| format!("{}: invalid remote timestamp", l.label()))
    }
}
impl PoolRemote for Pool {
    fn share(&self) -> &SharedMachine {
        &self.share
    }
    fn first_connect(&self) -> Option<LaneReport> {
        self.own_lanes().first().map(Lane::first_connect)
    }
    fn connect_wakes(&self) {
        for lane in self.tracked(|l| l.wakes) {
            lane.connect_now()
        }
    }
    fn exec_lanes(&self) -> Option<&ExecLanes> {
        Some(&self.execs)
    }
    fn reach_now(&self) {
        for lane in self.own_lanes() {
            lane.reach_now()
        }
    }
    fn summarize(&self) {
        (self.publish)(&self.summary())
    }
    fn release(&self) -> Result<()> {
        self.begin_exit();
        self.execs.reconcile(&HashSet::new());
        for l in self.tracked(|_| true) {
            if let Err(e) = l.shutdown(false) {
                (self.o.log)(&format!("remote host close: {e}"))
            }
        }
        self.share.release()?;
        self.health.lock().unwrap().released = true;
        self.summarize();
        Ok(())
    }
}
