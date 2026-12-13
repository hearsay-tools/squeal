//! One transfer from a trusted pre-endpoint observer, never an ordinary hook input.
//! D authenticates the event, unchanged policy, elapsed clock, durable turn and handoff
//! nonce, and owns the Git cache. Consuming these values is not replay protection.
use super::{HANDOFF_MS, Harness, MAX_WAIT_MS, Required, Slow, View};

pub const MAX_ASKED_NAMES: usize = 1024;
pub const MAX_ASKED_BYTES: usize = 256 * 1024;

/// Private integration fields. Encode times and IEEE-754 bits losslessly. Bound the frame
/// separately and reject excess names/bytes before allocating. No sorting on decode.
pub struct SlowProgress {
    pub harness: Harness,
    pub started_ms: u64,
    /// Last completed policy step, or entry before the first poll. Not the transfer time.
    pub last_ms: u64,
    pub wait_bits: u64,
    pub phase: SlowPhase,
}

pub enum SlowPhase {
    AwaitHandoff,
    /// ReadTree already issued. D must finish that probe (including failure) and supply
    /// its cached result before the next poll. No group time has been charged yet.
    ReadTree {
        handoff_ms: u64,
    },
    Groups {
        handoff_ms: u64,
        since_ms: u64,
        down_since_ms: Option<u64>,
        /// Strictly increasing UTF-8 byte order. Includes skipped requests.
        asked: Vec<String>,
    },
}

impl Slow {
    pub fn into_progress(self) -> Option<SlowProgress> {
        if self.done
            || !self.unbound
            || !self.wait_ms.is_finite()
            || self.started.checked_add(3_600_000).is_none()
            || !self.fits(MAX_ASKED_NAMES, MAX_ASKED_BYTES)
        {
            return None;
        }
        let phase = match (self.handoff, self.waiting_since) {
            (None, None) => SlowPhase::AwaitHandoff,
            (Some(handoff_ms), None) => SlowPhase::ReadTree { handoff_ms },
            (Some(handoff_ms), Some(since_ms)) => {
                let mut asked: Vec<_> = self.asked.into_iter().collect();
                asked.sort_unstable();
                SlowPhase::Groups {
                    handoff_ms,
                    since_ms,
                    down_since_ms: self.down_since,
                    asked,
                }
            }
            (None, Some(_)) => return None,
        };
        Some(SlowProgress {
            harness: self.harness,
            started_ms: self.started,
            last_ms: self.last_ms,
            wait_bits: self.wait_ms.to_bits(),
            phase,
        })
    }
}

impl SlowProgress {
    /// Use the original normalized start, effective wait and verified current time on the
    /// same timeline. `view.turn` is the new local receipt turn, not the durable epoch.
    /// Inner deadlines may pass in transit: poll immediately with fresh evidence to decide.
    pub fn restore(
        self,
        harness: Harness,
        started: u64,
        wait_ms: f64,
        now: u64,
        view: &View<'_>,
        required: &Required<'_>,
    ) -> Option<Slow> {
        if harness != self.harness
            || started != self.started_ms
            || self.wait_bits != wait_ms.to_bits()
            || !(0.0..=f64::from(MAX_WAIT_MS)).contains(&wait_ms)
            || !(started..=now).contains(&self.last_ms)
            || now >= started.checked_add(3_600_000)?
        {
            return None;
        }
        let mut slow = Slow::begin(harness, started, view.turn, wait_ms, required)?;
        slow.unbound = false;
        slow.last_ms = now;
        let stamp = match self.phase {
            SlowPhase::AwaitHandoff => {
                return (self.last_ms < started + HANDOFF_MS).then_some(slow);
            }
            SlowPhase::ReadTree { handoff_ms } => handoff_ms,
            SlowPhase::Groups {
                handoff_ms,
                since_ms,
                down_since_ms,
                asked,
            } => {
                slow.waiting_since = Some(since_ms);
                slow.down_since = down_since_ms;
                if !(started..=self.last_ms).contains(&since_ms)
                    || down_since_ms.is_some_and(|down| !(since_ms..=self.last_ms).contains(&down))
                    || self.last_ms >= slow.group_deadline(since_ms)
                    || (wait_ms < 1.0 && !asked.is_empty())
                    || asked.len() > MAX_ASKED_NAMES
                    || !asked.windows(2).all(|pair| pair[0] < pair[1])
                {
                    return None;
                }
                for name in asked {
                    if name.is_empty()
                        || name.contains('\0')
                        || !(required.tests.contains(&name.as_str())
                            || required.lint.contains(&name.as_str()))
                    {
                        return None;
                    }
                    slow.asked.insert(name);
                }
                if !slow.fits(MAX_ASKED_NAMES, MAX_ASKED_BYTES) {
                    return None;
                }
                handoff_ms
            }
        };
        if !view.idle
            || view.handoff_ms != Some(stamp)
            || !slow.accepts(stamp, slow.waiting_since.unwrap_or(self.last_ms))
        {
            return None;
        }
        slow.handoff = Some(stamp);
        Some(slow)
    }
}
