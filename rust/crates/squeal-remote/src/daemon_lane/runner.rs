use super::*;
#[derive(Clone)]
pub struct LaneSpec {
    pub runner: RemoteRunner,
    pub name: Option<String>,
    pub local: Arc<dyn Adapter>,
    pub here: Option<Arc<dyn Adapter>>,
    pub tiers: Option<Vec<RemoteTier>>,
    pub per_pass: bool,
    pub retry: machine_share::ListingScope,
    pub options: Value,
    pub policy: Arc<dyn Fn() -> Value + Send + Sync>,
    pub event: connect::EventHook,
    pub listed: crate::lane::Listed,
    pub before_force: connect::BeforeForceHook,
    /// What its connection waits for, whichever host it has at the time.
    pub open_calls: connect::OpenCalls,
}
impl LaneSpec {
    pub fn new(
        runner: RemoteRunner,
        local: Arc<dyn Adapter>,
        options: Value,
        policy: Arc<dyn Fn() -> Value + Send + Sync>,
    ) -> Self {
        Self {
            runner,
            local,
            options,
            policy,
            here: None,
            name: None,
            tiers: None,
            per_pass: false,
            retry: Default::default(),
            event: Arc::new(|_| {}),
            listed: Arc::new(|_| {}),
            before_force: Arc::new(|_, _, done| done()),
            open_calls: Default::default(),
        }
    }
    /// Pass None for the fast adapter, or the per-pass lane id and its local
    /// instance. The fast adapter still owns planning and width decisions.
    pub fn vitest(mut self, pass: Option<(&str, Arc<dyn Adapter>)>) -> Self {
        use RemoteTier::*;
        self.runner = RemoteRunner::Vitest;
        if let Some((id, here)) = pass {
            self.per_pass = true;
            self.here = Some(here);
            let beside = id.starts_with("beside:");
            self.name = Some(format!("vitest {}", if beside { "beside" } else { id }));
            self.tiers = Some(vec![if beside {
                Edit
            } else if id.starts_with("slow:") {
                Slow
            } else {
                Group
            }]);
        } else {
            self.tiers = Some(vec![Edit, Background])
        }
        self
    }
    fn here(&self) -> Arc<dyn Adapter> {
        self.here.clone().unwrap_or_else(|| self.local.clone())
    }
}
struct Bound {
    here: Arc<dyn Adapter>,
    local_core: Option<Value>,
    lane: Option<Arc<Lane>>,
    _joined: Option<machine_share::LaneRegistration>,
}
impl Bound {
    fn local(spec: &LaneSpec) -> Self {
        Self {
            here: spec.here(),
            local_core: None,
            lane: None,
            _joined: None,
        }
    }
    fn close(&self) -> Result<()> {
        self.lane
            .as_ref()
            .map_or_else(|| self.here.close(), |l| l.close())
    }
}
impl Drop for Bound {
    fn drop(&mut self) {
        // Discarding an unsuccessful pool must not close the adapter used by the next one.
        if let Some(lane) = &self.lane {
            let _ = lane.shutdown(false);
        }
    }
}
impl Pool {
    fn bind(self: &Arc<Self>, spec: &LaneSpec, export: connect::Export) -> Arc<Bound> {
        let mut bound = Bound::local(spec);
        let mut config = self.config.lane.clone();
        if !config.runners.contains(&spec.runner) {
            return Arc::new(bound);
        }
        if let Some(tiers) = &spec.tiers {
            config.lanes.retain(|t| tiers.contains(t))
        }
        if config.lanes.is_empty() {
            if config.environment_mode == EnvironmentMode::RemoteKey {
                let m = self.o.machine.lock().unwrap();
                bound.local_core = Some(
                    object! {"nodeVersion"=>&m.node_version,"platform"=>&m.platform,"arch"=>&m.arch,"squealVersion"=>squeal_wire::BUNDLE_VERSION,"installedDependencies"=>"","env"=>object!{}},
                )
            }
            return Arc::new(bound);
        }
        let mut l = LaneOptions::new(
            self.o.env.clone(),
            config,
            self.o.machine.lock().unwrap().clone(),
            spec.local.clone(),
            self.connector(spec.clone(), export),
        );
        l.eager = false;
        l.retry = spec.retry.clone();
        l.await_connect = spec.per_pass && self.share.awake();
        l.runner = spec.runner.id().into();
        l.here = spec.here();
        l.policy = self.o.policy.clone();
        l.host_policy = Some(spec.policy.clone());
        l.listed = spec.listed.clone();
        l.share = Some(self.share.clone());
        l.slot = self.slot.clone();
        l.hooks = self.o.hooks.clone();
        l.log = self.o.log.clone();
        l.now = self.o.now.clone();
        let counted = !spec.per_pass;
        let topic = spec.name.as_ref().map_or_else(
            || REMOTE_TOPIC.to_owned(),
            |name| format!("{REMOTE_TOPIC}:{name}"),
        );
        let owner = Arc::downgrade(self);
        l.note = Arc::new(move |line, kind| {
            if let Some(pool) = owner.upgrade() {
                if kind == REMOTE_TOPIC {
                    pool.o.say(line, &topic);
                    if counted {
                        pool.summarize()
                    }
                } else {
                    pool.o.say(line, kind)
                }
            }
        });
        if counted {
            let owner = Arc::downgrade(self);
            spec.open_calls.on_step(Arc::new(move || {
                if let Some(pool) = owner.upgrade() {
                    pool.summarize()
                }
            }));
        }
        l.open_calls = spec.open_calls.clone();
        let owner = Arc::downgrade(self);
        l.verified = Arc::new(move |machine| {
            if let Some(pool) = owner.upgrade() {
                record_verified_machine(
                    &pool.key,
                    &pool.config,
                    machine,
                    (pool.o.now)() as f64,
                    |k, v| (pool.o.set_meta)(k, v),
                )
            }
        });
        if let Some(key) = places_meta_key(&self.key, &self.config, self.o.env.root()) {
            let (o, name) = (self.o.clone(), key.clone());
            l.keep_places = Arc::new(move |text| (o.set_meta)(name.clone(), text));
            let o = self.o.clone();
            l.kept_places = Arc::new(move || (o.get_meta)(&key));
        }
        let lane = Lane::new(l);
        bound._joined = Some(self.share.join(lane.clone()));
        self.track(&lane, counted, counted && self.o.eager(spec.runner));
        bound.lane = Some(lane);
        Arc::new(bound)
    }
}
/// A live dispatch handle. Do not cache a lane across a pool walk.
pub struct Runner {
    route: Route,
    export: connect::Export,
}
enum Route {
    One(Arc<Bound>),
    Stack(Routed<Pool, Bound>),
}
impl Runner {
    pub(super) fn wrap(remote: &DaemonRemote, spec: LaneSpec) -> Self {
        let export = connect::Export::new(spec.per_pass);
        let receipt = export.clone();
        let route = match remote {
            DaemonRemote::Legacy(p) => Route::One(p.bind(&spec, receipt)),
            DaemonRemote::Stack(r) => {
                Route::Stack(r.wrap(Arc::new(Bound::local(&spec)), move |p| {
                    p.bind(&spec, receipt.clone())
                }))
            }
        };
        Self { route, export }
    }
    /// Before adopting a prepared host, check the tree that preceded the
    /// first invalidations. Pending only while building that tree.
    pub fn activate(
        &self,
        matches: impl FnOnce(crate::tree::Blobs) -> bool,
    ) -> std::task::Poll<bool> {
        self.export.activate(matches)
    }
    /// A newly created active host has missed no prior invalidations.
    pub fn activate_fresh(&self) {
        self.export.dismiss();
    }
    fn dispatch(&self, which: AsyncMember) -> Dispatch<Bound> {
        match &self.route {
            Route::One(l) => Dispatch::Call(l.clone()),
            Route::Stack(r) => r.dispatch(which),
        }
    }
    pub fn lane(&self) -> Option<Arc<Lane>> {
        match &self.route {
            Route::One(l) => l.lane.clone(),
            Route::Stack(r) => r.current().lane.clone(),
        }
    }
    pub fn runs_remotely(
        &self,
        tier: RemoteTier,
        file: &Value,
        policy: &std::cell::OnceCell<RemotePolicy>,
    ) -> bool {
        self.lane()
            .is_some_and(|l| l.runs_remotely(tier, file, policy))
    }
    pub fn remote_grant(&self) -> Option<usize> {
        self.lane()?.remote_grant()
    }
    pub fn plan(&self, m: Method, args: Vec<Value>) -> std::result::Result<Value, PlanError> {
        let member = AsyncMember::parse(m.as_str())
            .filter(|_| !matches!(m, Method::Run | Method::Close))
            .ok_or_else(|| connect::Error::from("not a planning call"))?;
        match self.dispatch(member) {
            Dispatch::Call(b) => match &b.lane {
                Some(l) if m == Method::Invalidate => Ok(l.invalidate(
                    args.first()
                        .and_then(Value::as_array)
                        .map_or(&[], Vec::as_slice),
                )?),
                Some(l) => l.plan(m, args),
                None => Ok(b.here.call(m, args)?),
            },
            Dispatch::NoRecreatedProjects => Ok(object! {"recreatedProjects"=>array![]}),
            Dispatch::UnboundPlan {
                summary,
                waits_for_lease,
            } => Err(PlanError {
                error: format!("remote {summary}; not planned here").into(),
                reason: Some(
                    object! {"kind"=>"unbound","summary"=>summary,"waitsForLease"=>waits_for_lease,"call"=>"plan"},
                ),
            }),
            _ => unreachable!(),
        }
    }
    pub fn invalidate(&self, items: &[Value]) -> std::result::Result<Value, PlanError> {
        self.plan(Method::Invalidate, vec![items.into()])
    }
    pub fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value> {
        match self.dispatch(AsyncMember::Run) {
            Dispatch::Call(b) => {
                if let Some(l) = &b.lane {
                    return l.run(files, run);
                }
                let report = b.here.run(files, run)?;
                Ok(if let Some(core) = &b.local_core {
                    remote_key::tag_report_core(&report, core)
                } else {
                    report
                })
            }
            Dispatch::UnboundRun {
                summary,
                waits_for_lease,
            } => Ok(
                object! {"end"=>"crashed","durationMs"=>0,"completedFiles"=>array![],"results"=>array![],"fileErrors"=>array![],"failure"=>format!("remote {summary}; not run here"),"notRun"=>object!{"kind"=>"unbound","summary"=>summary,"waitsForLease"=>waits_for_lease,"call"=>"run"}},
            ),
            _ => unreachable!(),
        }
    }
    pub fn close(&self) -> Result<()> {
        match self.dispatch(AsyncMember::Close) {
            Dispatch::Call(b) => b.close(),
            _ => unreachable!(),
        }
    }
}
