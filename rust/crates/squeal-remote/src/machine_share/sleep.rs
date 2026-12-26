use super::*;
use crate::{provider::MachineStatus, registry::Patch};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SleepOutcome {
    None(String),
    AlwaysOn {
        provider: String,
        machine: String,
    },
    Busy {
        provider: String,
        machine: String,
        reason: String,
    },
    Slept {
        provider: String,
        machine: String,
    },
}
pub fn exec_busy_text(count: usize) -> String {
    if count == 1 {
        "a squeal exec command runs on it".into()
    } else {
        format!("{count} squeal exec commands run on it")
    }
}
/// A lane holds its sleep barrier through `next`, returning a busy reason instead
/// of calling `next` if work raced the initial busy check.
pub trait SharedLane: Send + Sync {
    fn busy(&self) -> Option<String>;
    fn sleep(&self, next: &mut dyn FnMut() -> Result<Option<String>>) -> Result<Option<String>>;
}
pub(super) struct Joined(Arc<dyn SharedLane>);
#[must_use = "drop the registration to leave the machine's sleep chain"]
pub struct LaneRegistration {
    _lane: Arc<Joined>,
}
/// The lane and its connector see the same permit. A reconnect keeps its
/// lane across scans, so the weak reference must follow the current scan.
#[derive(Clone, Default)]
pub struct ListingScope(Arc<Mutex<Weak<ListingRetry>>>);
impl ListingScope {
    pub fn set(&self, retry: Option<&Arc<ListingRetry>>) {
        *self.0.lock().unwrap() = retry.map(Arc::downgrade).unwrap_or_default();
    }
    pub(crate) fn current(&self) -> Option<Arc<ListingRetry>> {
        self.0.lock().unwrap().upgrade()
    }
}

/// A timed listing retry may use an awake machine, not extend its idle time.
/// The permit covers lane creation too, before a planning call counts as busy.
pub struct ListingRetry(Option<Arc<SharedMachine>>);
impl Drop for ListingRetry {
    fn drop(&mut self) {
        let Some(machine) = &self.0 else { return };
        let mut retries = machine.shared.retries.lock().unwrap();
        let count = retries.as_mut().expect("an active retry prevents sleep");
        *count -= 1;
        if *count == 0 {
            // Recheck the original idle deadline, even if it passed during the call.
            let _ = machine.send.send(Message::Run(Box::new(|o| o.idle())));
        }
    }
}
impl ListingRetry {
    /// A real request joined this retry while it was connecting or listing.
    pub fn activity(&self) {
        if let Some(machine) = &self.0 {
            machine.activity();
        }
    }
    pub(crate) fn begin(machine: Option<Arc<SharedMachine>>) -> Option<Arc<Self>> {
        // Never block the engine on a sleep hook. A local pool has no such barrier.
        if let Some(m) = &machine {
            *m.shared.retries.try_lock().ok()?.as_mut()? += 1;
        }
        Some(Arc::new(Self(machine)))
    }
}
impl SharedMachine {
    pub fn join(&self, lane: Arc<dyn SharedLane>) -> LaneRegistration {
        let lane = Arc::new(Joined(lane));
        let mut lanes = self.shared.lanes.lock().unwrap();
        lanes.retain(|l| l.strong_count() > 0);
        lanes.push(Arc::downgrade(&lane));
        LaneRegistration { _lane: lane }
    }
    pub fn sleep(&self) -> Result<SleepOutcome> {
        if (self.ending() || self.shared.removing.load(Ordering::Acquire))
            && let Some(m) = self.current()
        {
            let reason = if self.ending() {
                "the daemon's exit is releasing it"
            } else {
                "its slow disk's removal is in flight"
            };
            return Ok(SleepOutcome::Busy {
                provider: m.provider,
                machine: m.id,
                reason: reason.into(),
            });
        }
        self.call(|o| {
            let Some(m) = &o.machine else {
                return Ok(SleepOutcome::None(format!(
                    "remote {} reached no machine yet",
                    o.o.lane.label()
                )));
            };
            let provider = m.provider().into();
            let machine = m.id().into();
            let reason = if o.ended() {
                Some("the daemon's exit is releasing it".into())
            } else if !m.capabilities().sleep_on_idle {
                return Ok(SleepOutcome::AlwaysOn { provider, machine });
            } else {
                o.sleep_all()?
            };
            Ok(if let Some(reason) = reason {
                SleepOutcome::Busy {
                    provider,
                    machine,
                    reason,
                }
            } else {
                SleepOutcome::Slept { provider, machine }
            })
        })
    }
}
impl Shared {
    pub(super) fn close_lanes(
        &self,
        stands: impl Fn() -> bool,
        mut finish: impl FnMut() -> Result<()>,
    ) -> Result<Option<String>> {
        let busy = || {
            let n = self.tokens.lock().unwrap().len();
            (n > 0).then(|| exec_busy_text(n))
        };
        if let Some(why) = busy() {
            return Ok(Some(why));
        }
        let lanes: Vec<_> = {
            let mut list = self.lanes.lock().unwrap();
            list.retain(|l| l.strong_count() > 0);
            list.iter()
                .filter_map(Weak::upgrade)
                .map(|l| l.0.clone())
                .collect()
        };
        if let Some(reason) = lanes.iter().find_map(|l| l.busy()) {
            return Ok(Some(reason));
        }
        fn chain(
            lanes: &[Arc<dyn SharedLane>],
            stands: &dyn Fn() -> bool,
            finish: &mut dyn FnMut() -> Result<Option<String>>,
        ) -> Result<Option<String>> {
            if !stands() {
                return Ok(None);
            }
            match lanes.split_first() {
                Some((lane, rest)) => lane.sleep(&mut || chain(rest, stands, finish)),
                None => finish(),
            }
        }
        chain(&lanes, &stands, &mut || {
            if let Some(reason) = busy() {
                return Ok(Some(reason));
            }
            finish()?;
            Ok(None)
        })
    }
}
#[derive(Default)]
pub(super) struct Loss {
    pub(super) at: Option<u64>,
    pub(super) running: bool,
}
impl Loss {
    pub fn pending(&self) -> bool {
        self.at.is_some() && !self.running
    }
}
impl Owner<'_> {
    fn idle_ms(&self) -> i64 {
        self.machine.as_ref().map_or(0, |m| {
            (self
                .o
                .lane
                .idle_sleep_minutes_of(m.capabilities().sleep_on_idle)
                * 60_000.) as i64
        })
    }
    pub fn idle_after(&self) -> Option<Duration> {
        self.idle_wait(*self.shared.retries.lock().unwrap())
    }
    fn idle_wait(&self, retries: Option<usize>) -> Option<Duration> {
        let idle = self.idle_ms();
        if retries != Some(0) || idle <= 0 || self.ended() {
            return None;
        }
        // A dropped connection leaves the machine running. Only sleep
        // (retries == None) or losing ownership ends its idle timer.
        let m = self.machine.as_ref()?;
        if self.provider.traits().shareable(m.capabilities()) && !self.lease.holds(&m.id().into()) {
            return None;
        }
        let due = self
            .shared
            .last
            .load(Ordering::Acquire)
            .saturating_add(idle);
        Some(Duration::from_millis(
            due.saturating_sub((self.o.now)()).max(0) as u64,
        ))
    }
    pub fn idle(&mut self) {
        let state = self.shared.clone();
        let mut retries = state.retries.lock().unwrap();
        if self.idle_wait(*retries) != Some(Duration::ZERO) {
            return;
        }
        let m = self.machine.as_ref().unwrap();
        let id = m.id().to_owned();
        let shared = self.provider.traits().shareable(m.capabilities());
        let minutes = self.idle_ms() as f64 / 60_000.;
        let awake = self.awake();
        match self.sleep_lanes(&mut retries) {
            Ok(None) => {
                self.log(format!("remote machine {id}: idle {minutes} min; asleep"));
                if shared {
                    (self.o.idle_released)(minutes)
                }
            }
            other => {
                if let Err(e) = other {
                    self.log(format!("remote machine {id} did not sleep when idle: {e}"));
                    self.publish(awake);
                }
                self.shared.last.store((self.o.now)(), Ordering::Release);
            }
        }
    }
    pub(super) fn sleep_all(&mut self) -> Result<Option<String>> {
        let shared = self.shared.clone();
        let mut retries = shared.retries.lock().unwrap();
        if retries.is_some_and(|n| n > 0) {
            return Ok(Some("a listing retry is running".into()));
        }
        self.sleep_lanes(&mut retries)
    }
    fn sleep_lanes(&mut self, retries: &mut Option<usize>) -> Result<Option<String>> {
        self.shared.clone().close_lanes(
            || true,
            || {
                self.lost();
                let m = self.machine.as_mut().unwrap();
                let id = JsString::from(m.id());
                let caps = m.capabilities();
                if !self.provider.traits().shareable(caps) || self.lease.holds(&id) {
                    let now = (self.o.now)();
                    m.sleep().map_err(|e| e.to_string())?;
                    *retries = None;
                    self.shared.wake.lock().unwrap().pause(now);
                    if self.provider.traits().shareable(caps) {
                        self.detach(&id, Release::Sleeping)
                    } else if caps.sleep_on_idle {
                        let record = crate::provider::record_of(
                            &**self.machine.as_ref().unwrap(),
                            &self.request(),
                            (self.o.now)(),
                            None,
                        );
                        self.track(self.db.update(
                            &record,
                            Patch {
                                status: Some(MachineStatus::Sleeping),
                                ..Default::default()
                            },
                        ));
                    }
                    *self.shared.slept.lock().unwrap() = Some(self.incarnation);
                }
                Ok(())
            },
        )
    }
}
