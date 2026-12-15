//! Eviction release I/O runs without the registry lock. Only a successful release may
//! forget a claim; after an exit timeout even a late success leaves it for the next prune.
use crate::{
    provider::{MachineRecord, MachineResult},
    registry::{Registry, forgetting_claim},
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const EXIT_EVICT_MS: u64 = 20_000;

fn finish(db: Registry<'_>, r: &MachineRecord, result: MachineResult<()>) -> String {
    let id = &r.id;
    match result.and_then(|()| Ok(db.change(|rows| forgetting_claim(rows, r))?)) {
        Ok(()) => format!("remote machine {id} released: over the lane's keep cap"),
        Err(e) => {
            format!("remote machine {id} not released, left deleting for the next prune: {e}")
        }
    }
}
impl Registry<'_> {
    pub fn release_evicted(
        self,
        records: &[MachineRecord],
        release: impl Fn(&MachineRecord, Option<&AtomicBool>) -> MachineResult<()> + Sync,
        mut log: impl FnMut(&str),
    ) {
        thread::scope(|s| {
            let (tx, rx) = mpsc::channel();
            for record in records {
                let send = tx.clone();
                let release = &release;
                s.spawn(move || {
                    let message = finish(self, record, release(record, self.cancelled));
                    let _ = send.send(message);
                });
            }
            drop(tx);
            for message in rx {
                log(&message);
            }
        });
    }
}

/// At daemon exit the deadline covers all releases together, including registry waits.
pub fn release_evicted_at_exit(
    path: &Path,
    records: &[MachineRecord],
    bound: Duration,
    release: impl Fn(&MachineRecord, &AtomicBool) -> MachineResult<()> + Send + Sync + 'static,
    mut log: impl FnMut(&str),
) {
    let start = Instant::now();
    let release = Arc::new(release);
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let mut open = vec![true; records.len()];
    for (i, r) in records.iter().enumerate() {
        let path = path.to_owned();
        let release = release.clone();
        let stop = stop.clone();
        let send = tx.clone();
        let r = r.clone();
        thread::spawn(move || {
            let db = Registry::new(&path).cancellable(&stop);
            let result = release(&r, &stop);
            let message = finish(db, &r, result);
            let _ = send.send((i, message)); // caller may have already left at the deadline
        });
    }
    drop(tx);
    while let Ok((i, message)) = rx.recv_timeout(bound.saturating_sub(start.elapsed())) {
        open[i] = false;
        log(&message);
    }
    stop.store(true, Ordering::Release);
    for (record, unfinished) in records.iter().zip(open) {
        if unfinished {
            log(&format!(
                "remote machine {} not released within {} s of the daemon's exit, left deleting for the next prune",
                record.id,
                squeal_json::number(bound.as_secs_f64())
            ));
        }
    }
}
