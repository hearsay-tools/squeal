//! P v1. Fixed-width integers are big-endian. Only Git OIDs and group names
//! vary in size. No general JSON parser or unbounded array of intermediate values.
mod reader;
use super::{Original, ROOM};
use crate::{
    consumers::HandoffStamp,
    observer_proof::{Binding, Verified},
    observer_time::Local,
};
use reader::Reader;
use squeal_hooks::{
    Harness,
    stop::{Required, Slow, SlowPhase, SlowProgress, View},
};
use std::time::Instant;

// Lowercase hex inside the later JSON finish frame. Enforce before hex decoding too.
pub(crate) const MAX_PROGRESS: usize = ROOM / 2;

type Git = Option<Option<String>>;

pub(crate) struct Authenticated {
    binding: Binding,
    end: Instant,
    local: Local,
    progress: SlowProgress,
    clean_head: Git,
    mark: Option<[u8; 65]>,
}

pub(crate) struct Resumed {
    pub machine: Slow,
    pub clean_head: Git,
    pub handoff: Option<HandoffStamp>,
    pub local: Local,
    pub admit_by: Instant,
}

fn harness(h: Harness) -> Option<u8> {
    match h {
        Harness::ClaudeCode => Some(1),
        Harness::Codex => Some(2),
        Harness::Antigravity => Some(3),
        _ => None,
    }
}

fn oid(bytes: &[u8]) -> bool {
    matches!(bytes.len(), 40 | 64) && bytes.iter().all(u8::is_ascii_hexdigit)
}

fn accepted(phase: &SlowPhase) -> Option<u64> {
    match phase {
        SlowPhase::AwaitHandoff => None,
        SlowPhase::ReadTree { handoff_ms } | SlowPhase::Groups { handoff_ms, .. } => {
            Some(*handoff_ms)
        }
    }
}

// Setup time debits the budget. It cannot contain a completed observation.
fn possible(p: &SlowProgress, git: &Git, epoch_ms: u64) -> bool {
    match p.phase {
        SlowPhase::AwaitHandoff => {
            git.is_none() && (p.last_ms == p.started_ms || p.last_ms >= epoch_ms)
        }
        SlowPhase::ReadTree { .. } => git.is_some() && p.last_ms >= epoch_ms,
        SlowPhase::Groups { since_ms, .. } => since_ms >= epoch_ms,
    }
}

impl Original {
    /// Freeze once after all checked polls and any requested Git probe. Supply
    /// the first accepted stamp, not the most recently observed one.
    pub(crate) fn freeze(
        &self,
        machine: Slow,
        stamp: Option<HandoffStamp>,
        git: Git,
        local: Local,
    ) -> Option<Vec<u8>> {
        let p = machine.into_progress()?;
        if self.clock != local.evidence
            || p.harness != self.harness
            || p.started_ms != self.clock.started_ms
            || !possible(&p, &git, self.clock.epoch_ms)
            || accepted(&p.phase) != stamp.map(|s| s.at() as u64)
        {
            return None;
        }
        let freeze = local.freeze_ns().ok()?;
        if p.last_ms > self.at_tick(freeze)? {
            return None;
        }
        let mut bytes = vec![1, harness(p.harness)?];
        for n in [freeze, p.started_ms, p.last_ms, p.wait_bits] {
            bytes.extend(n.to_be_bytes());
        }
        match git {
            None => bytes.push(0),
            Some(None) => bytes.push(1),
            Some(Some(head)) if oid(head.as_bytes()) => {
                bytes.push(head.len() as u8);
                bytes.extend(head.as_bytes());
            }
            _ => return None,
        }
        bytes.push(match p.phase {
            SlowPhase::AwaitHandoff => 0,
            SlowPhase::ReadTree { .. } => 1,
            SlowPhase::Groups { .. } => 2,
        });
        if let Some(s) = stamp {
            if s.generation() != self.generation {
                return None;
            }
            bytes.extend(s.at().to_be_bytes());
            bytes.extend(s.generation().as_bytes());
            bytes.extend(s.nonce().as_bytes());
        }
        if let SlowPhase::Groups {
            since_ms,
            down_since_ms,
            asked,
            ..
        } = p.phase
        {
            bytes.extend(since_ms.to_be_bytes());
            // Epoch ms are safe JS integers. MAX cannot denote a time.
            bytes.extend(down_since_ms.unwrap_or(u64::MAX).to_be_bytes());
            bytes.extend(u32::try_from(asked.len()).ok()?.to_be_bytes());
            let size = asked
                .iter()
                .try_fold(bytes.len(), |n, s| n.checked_add(4 + s.len()))?;
            if size > MAX_PROGRESS {
                return None;
            }
            bytes.reserve_exact(size - bytes.len());
            for name in asked {
                bytes.extend((name.len() as u32).to_be_bytes());
                bytes.extend(name.as_bytes());
            }
        }
        Some(bytes)
    }

    fn at_tick(&self, tick: u64) -> Option<u64> {
        self.clock
            .epoch_ms
            .checked_add(tick.checked_sub(self.clock.origin_ns)? / 1_000_000)
    }

    /// Spend the challenge even on bad evidence. Never parse attacker-controlled
    /// progress first or admit an ordinary Prepare with a progress suffix.
    #[cfg(test)]
    pub(crate) fn finish(
        &self,
        challenges: &crate::observer_proof::Challenges,
        server: &str,
        answer: crate::observer_proof::Finish<'_>,
    ) -> Option<Authenticated> {
        let (_, proof) =
            challenges.redeem(server, answer.nonce, &answer.secret, answer.progress)?;
        self.authenticate(proof)
    }

    pub(crate) fn authenticate(&self, proof: Verified<'_>) -> Option<Authenticated> {
        let (bytes, end) = proof.for_binding(self.binding)?;
        if bytes.len() > MAX_PROGRESS {
            return None;
        }
        let mut r = Reader(bytes);
        if r.byte()? != 1 || r.byte()? != harness(self.harness)? {
            return None;
        }
        let tick = r.word()?;
        let local = self.clock.resume(tick).ok()?;
        let started_ms = r.word()?;
        let last_ms = r.word()?;
        let wait_bits = r.word()?;
        if started_ms != self.clock.started_ms || last_ms > self.at_tick(tick)? {
            return None;
        }
        let clean_head = r.git()?;
        let (phase, mark) = r.phase()?;
        let progress = SlowProgress {
            harness: self.harness,
            started_ms,
            last_ms,
            wait_bits,
            phase,
        };
        if !r.0.is_empty()
            || !possible(&progress, &clean_head, self.clock.epoch_ms)
            || Instant::now() >= end
        {
            return None;
        }
        Some(Authenticated {
            binding: self.binding,
            end,
            local,
            clean_head,
            mark,
            progress,
        })
    }
}

impl Authenticated {
    /// Recompute Original under the new owner. Use *its* receipt turn in
    /// View, effective wait and required groups from the new observation.
    /// An entry still awaiting handoff has not yet accepted even a current mark.
    pub(crate) fn restore(
        self,
        current: &Original,
        actual: Option<HandoffStamp>,
        wait_ms: f64,
        view: &View<'_>,
        required: &Required<'_>,
    ) -> Option<Resumed> {
        if self.binding != current.binding {
            return None;
        }
        let handoff = if let Some(mark) = self.mark {
            let stamp = actual?;
            if stamp.generation() != current.generation
                || mark[..33] != *stamp.generation().as_bytes()
                || mark[33..] != *stamp.nonce().as_bytes()
                || accepted(&self.progress.phase)? != stamp.at() as u64
            {
                return None;
            }
            Some(stamp)
        } else {
            None
        };
        let now = current
            .clock
            .epoch_ms
            .checked_add(self.local.anchor.elapsed().as_millis().try_into().ok()?)?;
        let machine = self.progress.restore(
            current.harness,
            current.clock.started_ms,
            wait_ms,
            now,
            view,
            required,
        )?;
        let admit_by = self.end.min(self.local.deadline);
        (Instant::now() < admit_by).then_some(Resumed {
            admit_by,
            machine,
            clean_head: self.clean_head,
            handoff,
            local: self.local,
        })
    }
}
