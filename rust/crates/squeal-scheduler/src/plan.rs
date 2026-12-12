use super::*;
use width::{allocate, estimate_ms};

impl Entry {
    fn order(&self) -> (Origin, Priority, u64, u64) {
        let catch_up = self.origin == Origin::CatchUp;
        let edited = self.work.priority == Priority::Edited;
        let unknown = if edited && !catch_up { 0 } else { u64::MAX };
        let priority = if catch_up && edited {
            Priority::Direct
        } else {
            self.work.priority
        };
        (
            self.origin,
            priority,
            self.work.duration_ms.unwrap_or(unknown),
            self.seq,
        )
    }
}

fn pick<'a>(queue: &[&'a Entry], kind: Kind, mut size: usize) -> Vec<&'a Entry> {
    let first = &queue[0].work;
    let slot = first.slot.filter(|_| kind != Kind::Edit);
    if let Some(cap) = slot {
        size = size.min(cap.max(1));
    }
    let mut files = Vec::new();
    let mut min = u64::MAX;
    let mut max = 0;
    for &entry in queue {
        if files.len() == size {
            break;
        }
        if entry.work.lane != first.lane || files.len() >= entry.cap {
            continue;
        }
        let time = entry.work.duration_ms.unwrap_or(0);
        if slot.is_some() {
            if !files.is_empty() && (time > 1_000 || max > 1_000 || first.part != entry.work.part) {
                break;
            }
        } else if matches!(kind, Kind::Edit | Kind::Turn) {
            if first.slot.is_some() && entry.origin != Origin::Edit {
                continue;
            }
            if max.max(time) > min.min(time).saturating_mul(4).max(1_000) {
                continue;
            }
        }
        min = min.min(time);
        max = max.max(time);
        size = size.min(entry.cap);
        files.push(entry);
    }
    files
}

impl Scheduler {
    fn busy(&self, entry: &Entry) -> bool {
        let mut slots = 0;
        for f in self
            .flights
            .values()
            .filter(|f| f.tier.lane == entry.work.lane)
        {
            if entry.work.slot.is_none() {
                return true;
            }
            if f.slot {
                slots += 1;
            } else if entry.origin == Origin::Edit {
                return true;
            }
        }
        slots >= self.policy.tier_size && entry.origin != Origin::Edit
    }

    /// One admission per call. The offer callback must not acquire resources:
    /// the fit may shrink an offer or prefer an unleased edit instead.
    pub fn step(&mut self, now: u64, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        let mut wake = queue::Wake::default();
        if let Some(cancel) = self.cancellations(now, &mut wake) {
            return cancel;
        }
        let mut queue: Vec<_> = self.pending().filter(|e| !self.busy(e)).collect();
        queue.sort_unstable_by_key(|e| e.order());
        let first = queue.iter().any(|e| e.origin == Origin::Edit);
        let mut turn = first && self.recent_tiers >= 4;
        if turn {
            queue.sort_by_key(|e| e.origin == Origin::Edit);
        }
        while let Some(&head) = queue.first() {
            let lane = head.work.lane;
            let kind = if !first {
                Kind::Backlog
            } else if turn && head.origin != Origin::Edit {
                Kind::Turn
            } else {
                Kind::Edit
            };
            if self.quiet.holds(now, head, kind, &mut wake) {
                queue.remove(0);
                continue;
            }
            let size = if kind == Kind::Backlog {
                self.policy.backlog_size
            } else {
                self.policy.tier_size
            };
            let eligible: Vec<_> = queue
                .iter()
                .copied()
                .filter(|e| !self.quiet.holds(now, e, kind, &mut wake))
                .collect();
            let mut selected = pick(&eligible, kind, size);
            if let Some(allocation) = allocate(&mut selected, kind, self.policy, &mut grant) {
                let workers = match allocation {
                    Allocation::Local(n) | Allocation::Remote(Some(n)) => n,
                    _ => selected.len(),
                };
                let estimated_end = now as f64 + estimate_ms(&selected, workers);
                let slot = head.work.slot.is_some() && kind != Kind::Edit;
                let took_backlog = selected.iter().any(|e| e.origin != Origin::Edit);
                let files = selected.iter().map(|e| e.work.id).collect();
                let id = RunId(self.sequence());
                let tier = Tier {
                    id,
                    lane,
                    kind,
                    files,
                    allocation,
                    started_at: now,
                    estimated_end,
                    deadline: self.policy.timeout_ms.map(|ms| now.saturating_add(ms)),
                };
                for file in &tier.files {
                    self.files.get_mut(file).unwrap().phase = Phase::Running(id);
                }
                let waiting = self.pending().any(|e| e.origin != Origin::Edit);
                self.recent_tiers = if took_backlog || !waiting {
                    0
                } else {
                    self.recent_tiers + 1
                };
                self.flights.insert(
                    id,
                    Flight {
                        tier: tier.clone(),
                        slot,
                        cancelled: None,
                        ended: BTreeSet::new(),
                    },
                );
                return Step::Start(tier);
            }
            wake.at(now.saturating_add(2_000));
            if turn {
                turn = false;
                queue.retain(|e| e.origin == Origin::Edit);
            } else {
                queue.retain(|e| e.work.lane != lane);
            }
        }
        Step::Idle(wake.0)
    }
}
