use super::*;
use crate::{
    disk_recheck::DiskDecision,
    lane::{ConnectError, Connector},
    provider::{RemotePlaces, SshTarget},
};
impl DaemonOptions {
    fn launch(&self, ssh: SshTarget, places: RemotePlaces, runner: RemoteRunner) -> Result<Launch> {
        let mut l = Launch::new(
            self.env.clone(),
            ssh,
            places,
            self.cli.clone().ok_or("no runner host launch")?,
            HostRunner::try_from(runner.id())?,
        );
        l.nice = self.nice;
        l.deadlines = self.deadlines;
        l.setup = RemotePolicy::from(&(self.policy)())
            .setup
            .map(|s| s.to_string());
        let log = self.log.clone();
        l.log = Arc::new(move |line| log(&line.to_string()));
        Ok(l)
    }
    fn format(&self) -> Result<squeal_keys::files::ObjectFormat> {
        let e = &self.env;
        let env = e
            .vars()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Vec<_>>();
        Ok(squeal_wire::tree::Tree {
            root: e.root(),
            git: e.git(),
            temp_dir: e.temp(),
            env: &env,
            timeout: Duration::from_secs(30),
        }
        .object_format()?)
    }
}
pub(super) fn execs(
    o: Arc<DaemonOptions>,
    share: Arc<SharedMachine>,
    config: &LanePool,
    slot: Option<Arc<RouterSlot>>,
) -> ExecLanes {
    let log = o.log.clone();
    let runner = config
        .lane
        .runners
        .first()
        .copied()
        .unwrap_or(RemoteRunner::Vitest);
    let lost = config.lane.when_lost;
    let exit = share.exit_signal();
    ExecLanes::new(
        share,
        config.name.clone().map(Into::into),
        move || slot.as_ref().map_or(lost, |s| s.when_lost(lost)),
        move |m| {
            let mut launch = o.launch(m.ssh.clone(), m.places.clone(), runner)?;
            launch.exit = exit.clone();
            (o.open_exec)(&launch)
        },
        Arc::new(move |line| log(&line.to_string())),
    )
}
impl Pool {
    pub(super) fn connector(&self, spec: LaneSpec, export: connect::Export) -> Connector {
        let o = self.o.clone();
        let share = self.share.clone();
        let coverage = self.config.lane.coverage;
        Arc::new(move |cancel| {
            let mut disk = None;
            let result = share.serial_work(Some(cancel), || {
                let gone = || cancel.load(Ordering::Acquire) || share.ending();
                for attempt in 0..=1 {
                    let retry = spec.retry.current();
                    let machine = share.connect_machine(retry.is_some())?;
                    if gone() {
                        return Err("its lane closed".into());
                    }
                    let mut launch = o.launch(machine.ssh, machine.places, spec.runner)?;
                    launch.export = export.clone();
                    launch.before_force = spec.before_force.clone();
                    launch.exit = share.exit_signal();
                    launch.open_calls = spec.open_calls.clone();
                    let let_in = launch.let_in.clone();
                    let mut opts = connect::RemoteHostOptions::new(
                        launch.clone(),
                        spec.options.clone(),
                        (spec.policy)(),
                    );
                    opts.event = spec.event.clone();
                    opts.commands = RemotePolicy::from(&(o.policy)()).commands;
                    opts.coverage = coverage;
                    if coverage == Coverage::Remote {
                        opts.coverage_format = Some(o.format()?)
                    }
                    // The transport owns when to measure (after the bundle check, before
                    // syncing). Preserve typed refusal/replacement beyond its error channel.
                    let decision = Arc::new(OnceLock::new());
                    let out = decision.clone();
                    let owner = share.clone();
                    let probe = o.probe.clone();
                    // The check fails only for a machine that changed, or for the exit.
                    // A probe that fails is a decision: the disk is not measured.
                    let moved = Arc::new(AtomicBool::new(false));
                    let changed = moved.clone();
                    opts.disk_check = Some(Box::new(move || {
                        let d = owner
                            .check_disk(machine.incarnation, move || probe(&launch))
                            .inspect_err(|_| changed.store(true, Ordering::Release))?;
                        let reason = match &d {
                            DiskDecision::Held(r) | DiskDecision::Refused { refusal: r, .. } => {
                                r.text.clone()
                            }
                            DiskDecision::FreshMachine { text } => text.clone(),
                            _ => return Ok(()),
                        };
                        out.set(d).unwrap();
                        Err(connect::Error::RemoteRefusal(reason.into()))
                    }));
                    let result = (o.start_host)(opts);
                    if let_in.load(Ordering::Acquire) {
                        share.wake_answered();
                    }
                    // A lane that lost its connection says so after another one
                    // began to connect. The machine is well: reach it again.
                    if moved.load(Ordering::Acquire) && attempt == 0 && !gone() {
                        continue;
                    }
                    match decision.get() {
                        Some(DiskDecision::FreshMachine { .. }) if attempt == 0 && !gone() => {
                            continue;
                        }
                        Some(DiskDecision::Held(r) | DiskDecision::Refused { refusal: r, .. }) => {
                            disk = Some(r.clone())
                        }
                        _ => {}
                    }
                    let host = result?;
                    if gone() {
                        if let Err(e) = host.close() {
                            (o.log)(&e.to_string())
                        }
                        return Err("its lane closed while its host started".into());
                    }
                    return Ok(host);
                }
                unreachable!()
            });
            result.map_err(|e| disk.map_or(ConnectError::Host(e), ConnectError::Disk))
        })
    }
}
