//! One transfer from a trusted pre-endpoint observer, never an ordinary hook input.
//! The daemon must authenticate the event, unchanged policy, elapsed clock, durable turn
//! and handoff nonce, and retain the Git cache. Consumption is not replay protection.
use super::{HANDOFF_MS, Harness, MAX_WAIT_MS, OUTER_MS, Required, Slow, View, names_fit};

pub const MAX_ASKED_NAMES: usize = 1024;
pub const MAX_ASKED_BYTES: usize = 256 * 1024;

/// Private integration fields. Encode times and IEEE-754 bits losslessly. Bound the frame
/// separately and reject excess names/bytes before allocating. No sorting on decode.
pub struct SlowProgress {
    pub harness: Harness,
    pub started_ms: u64,
    /// Last completed policy step, or entry before the first poll. Not the transfer time.
    pub last_ms: u64,
    /// `to_bits()` of the effective group wait (0..=MAX_WAIT_MS), not rounded ms.
    pub wait_bits: u64,
    pub phase: SlowPhase,
}

pub enum SlowPhase {
    AwaitHandoff,
    /// ReadTree already issued. The observer must finish the probe (even on failure) and supply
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

fn malformed(name: &str) -> bool {
    name.is_empty() || name.contains('\0')
}

fn valid_names(asked: &[String], wait_ms: f64, required: &Required<'_>) -> bool {
    // Only tests can be open solely for refinement. With a whole ms available,
    // the first open lint group would have spent a name.
    if asked.is_empty() {
        return wait_ms < 1.0 || !required.tests.is_empty();
    }
    wait_ms >= 1.0
        && names_fit(asked.iter(), MAX_ASKED_NAMES, MAX_ASKED_BYTES)
        && asked.windows(2).all(|pair| pair[0] < pair[1])
        && asked.iter().all(|name| {
            !malformed(name)
                && (required.tests.contains(&name.as_str())
                    || required.lint.contains(&name.as_str()))
        })
}

impl Slow {
    /// A peer can replace an inactive book before the first engine admission.
    /// Only after checking the original durable turn, registration, handoff and
    /// policy, supply this observation's local receipt turn. Binding is final,
    /// even before the first endpoint poll. This never renews transfer rights.
    pub fn rebind_unbound(mut self, local_turn: u64, bind: bool) -> Option<Self> {
        if self.done || self.bound {
            return None;
        }
        self.turn = local_turn;
        self.bound = bind;
        Some(self)
    }

    /// Freeze only after a checked observation. Before retaining a machine across polls,
    /// check `fits(MAX_ASKED_NAMES, MAX_ASKED_BYTES)` as for a parked continuation.
    pub fn into_progress(self) -> Option<SlowProgress> {
        if self.done
            || self.bound
            || !self.exportable
            || self.started.checked_add(OUTER_MS).is_none()
            || !self.fits(MAX_ASKED_NAMES, MAX_ASKED_BYTES)
            || self.asked.iter().any(|name| malformed(name))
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
    /// Do not record the wait again. Inner deadlines may pass in transit: poll immediately
    /// with fresh evidence to decide. Failure must not restart this entry.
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
            || now >= started.checked_add(OUTER_MS)?
        {
            return None;
        }
        let mut slow = Slow::begin(harness, started, view.turn, wait_ms, required)?;
        slow.exportable = false;
        slow.bound = view.endpoint;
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
                    || !valid_names(&asked, wait_ms, required)
                {
                    return None;
                }
                slow.asked.extend(asked);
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
