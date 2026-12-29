//! 032-1130: ps sees one count and a claimant, not a row per queued file.
//! Nothing here schedules a run. Status asks the owner for exact keys instead.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Job, Priority},
};

#[derive(Default)]
pub(super) struct Display {
    next: u64,
    retry: bool,
    shown: Option<(usize, String)>,
    pending: Option<Request<()>>,
}

impl Display {
    pub fn still(&self) -> bool {
        self.pending.is_none()
    }
    pub fn tick(&mut self, pool: &Pool, e: &mut WorktreeEngine) {
        if let Some(write) = self.pending.take() {
            match write.poll(&pool.writer) {
                Ok(Step::Pending(write)) => {
                    self.pending = Some(write);
                    return;
                }
                Ok(Step::Committed(())) => (),
                Err(err) => {
                    eprintln!("claim status: {err}");
                    self.retry = true;
                }
            }
        }
        let now = pool.now();
        if now < self.next {
            return;
        }
        let row = e.peer_wait(now);
        let changed = std::mem::take(&mut self.retry) || row != self.shown;
        if changed || row.is_some() {
            self.next = now.saturating_add(1000);
        }
        if changed {
            let id = e.worktree().to_owned();
            let key = format!("claim-wait:{id}");
            let value = row
                .as_ref()
                .map(|(n, peer)| format!("{n}:{peer}"))
                .unwrap_or_default();
            self.shown = row;
            self.pending = Some(Request::new(
                Job::new(id, Priority::Ledger, move |tx| notes::set(tx, &key, &value)).settlement(),
            ));
        }
    }
}
