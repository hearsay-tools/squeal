//! Scan durable registrations, including consumers not yet enrolled after
//! restart. Probe OS evidence outside SQL. Owner repeats the durable checks.
use super::*;
use crate::{
    consumers::{Candidate, Cleanup},
    waiter_lock,
};
use squeal_json::object;
use squeal_presence::host;
use squeal_states::HarnessProcess;
use std::path::PathBuf;

fn evidence(
    scratch: &Scratch,
    socket: &mut Option<PathBuf>,
    c: &Candidate,
    at: i64,
) -> Result<Option<Cleanup>> {
    let last = c.last_seen_at.max(c.last_delivered_at.unwrap_or(0));
    let idle = at.saturating_sub(last);
    if idle > 43_200_000 || c.leaving_at.is_some_and(|t| at.saturating_sub(t) > 10_000) {
        return Ok(Some(Cleanup::default()));
    }
    if let Some(p) = &c.process {
        let pid = i64::from(p.pid);
        let fact = HarnessProcess {
            pid,
            record: object! {"pid"=>pid,"startTime"=>p.start_time,"pidNamespace"=>&p.namespace},
        };
        if host::harness_gone(&fact, host::pid_namespace().as_deref()) {
            return Ok(Some(Cleanup {
                gone: Some(p.clone()),
                free_lock: false,
            }));
        }
    }
    if idle > 600_000 {
        let socket = match socket {
            Some(proven) => proven,
            None => socket.insert(scratch.socket().map_err(unavailable)?),
        };
        let state = waiter_lock::state_at(scratch, socket.clone(), c.pin.key());
        if state.map_err(unavailable)? == waiter_lock::State::Free {
            return Ok(Some(Cleanup {
                free_lock: true,
                gone: None,
            }));
        }
    }
    Ok(None)
}

impl Service {
    pub(in crate::service) fn expire_consumers(&self, at: i64, end: Instant) -> Result<()> {
        let bindings = self.registry.lock().unwrap().bindings();
        if bindings.is_empty() {
            return Ok(());
        }
        // One read and one proof of the clone for all worktrees. One that
        // cannot be read refuses at its turn, after those before it.
        let all: Vec<_> = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let read = |b: &Active| consumers::candidates(tx, b.book.worktree());
            Ok(bindings.iter().map(read).collect())
        })
        .map_err(|_| Refusal::Failed)?;
        let mut socket = None;
        for (binding, candidates) in bindings.into_iter().zip(all) {
            registry::check(end)?;
            let candidates = candidates.map_err(|_| Refusal::Failed)?;
            let mut gone = vec![];
            let mut held = false;
            for c in candidates {
                registry::check(end)?;
                match evidence(&self.scratch, &mut socket, &c, at)? {
                    Some(facts) => gone.push((c, facts)),
                    None => held = true,
                }
            }
            if let Active::Engine(engine) = &binding {
                self.registry.lock().unwrap().hold(engine, held);
            }
            for (c, facts) in gone {
                registry::check(end)?;
                let harness = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
                    if c.pin.current(tx)? {
                        c.pin.harness(tx).map(Some)
                    } else {
                        Ok(None)
                    }
                })
                .map_err(|_| Refusal::Failed)?;
                let Some(harness) = harness else { continue };
                let mut fence = LiveFence::active(self, &binding, harness);
                fence.reserve_expiry(end)?;
                fence.check(end)?;
                self.lifecycle.expire(
                    &binding.settings.root,
                    &c.pin,
                    at,
                    facts,
                    &mut fence,
                    end,
                )?;
            }
        }
        Ok(())
    }
}
