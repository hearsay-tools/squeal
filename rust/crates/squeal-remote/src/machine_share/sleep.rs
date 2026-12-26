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
        let idle = self.idle_ms();
        if idle <= 0 || !self.awake() || self.ended() {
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
        if self.idle_after() != Some(Duration::ZERO) {
            return;
        }
        let m = self.machine.as_ref().unwrap();
        let id = m.id().to_owned();
        let shared = self.provider.traits().shareable(m.capabilities());
        let minutes = self.idle_ms() as f64 / 60_000.;
        match self.sleep_all() {
            Ok(None) => {
                self.log(format!("remote machine {id}: idle {minutes} min; asleep"));
                if shared {
                    (self.o.idle_released)(minutes)
                }
            }
            other => {
                if let Err(e) = other {
                    self.log(format!("remote machine {id} did not sleep when idle: {e}"));
                    self.publish(true);
                }
                self.shared.last.store((self.o.now)(), Ordering::Release);
            }
        }
    }
    pub(super) fn sleep_all(&mut self) -> Result<Option<String>> {
        let shared = self.shared.clone();
        shared.close_lanes(
            || true,
            || {
                self.lost();
                let m = self.machine.as_mut().unwrap();
                let id = JsString::from(m.id());
                let caps = m.capabilities();
                if !self.provider.traits().shareable(caps) || self.lease.holds(&id) {
                    m.sleep().map_err(|e| e.to_string())?;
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
