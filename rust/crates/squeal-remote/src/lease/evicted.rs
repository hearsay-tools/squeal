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
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const EXIT_EVICT_MS: u64 = 20_000;
const FAN_OUT: usize = 4;

fn worker() -> thread::Builder {
    thread::Builder::new().name("eviction-release".into())
}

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
        let next = AtomicUsize::new(0);
        thread::scope(|s| {
            let (tx, rx) = mpsc::channel();
            for _ in 0..records.len().min(FAN_OUT) {
                let send = tx.clone();
                let release = &release;
                let next = &next;
                if let Err(e) = worker().spawn_scoped(s, move || {
                    while !self.aborted() {
                        let Some(record) = records.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            break;
                        };
                        let message = finish(self, record, release(record, self.cancelled));
                        if send.send(message).is_err() {
                            break;
                        }
                    }
                }) {
                    log(&format!(
                        "could not start eviction worker: {e}; unfinished claims left deleting for the next prune"
                    ));
                    break;
                }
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
    // Hand a worker just one record at a time. Even a very large queue never needs
    // to be cloned in full, and a hung worker cannot take another claim with it.
    let mut workers = Vec::new();
    let mut queue = records.iter().enumerate();
    for id in 0..records.len().min(FAN_OUT) {
        if start.elapsed() >= bound {
            break;
        }
        let path = path.to_owned();
        let release = release.clone();
        let stop = stop.clone();
        let send = tx.clone();
        let (dispatch, work) = mpsc::channel::<(usize, MachineRecord)>();
        if let Err(e) = worker().spawn(move || {
            let db = Registry::new(&path).cancellable(&stop);
            for (i, r) in work {
                if db.aborted() || start.elapsed() >= bound {
                    break;
                }
                let result = release(&r, &stop);
                if db.aborted() || start.elapsed() >= bound {
                    break;
                }
                let message = finish(db, &r, result);
                if send.send((id, i, message)).is_err() {
                    break;
                }
            }
        }) {
            log(&format!("could not start eviction worker: {e}"));
            break;
        }
        workers.push(dispatch);
    }
    drop(tx);
    let mut busy = 0;
    let mut dispatch = |id: usize| {
        if start.elapsed() >= bound {
            return false;
        }
        let Some((i, r)) = queue.next() else {
            return false;
        };
        workers[id].send((i, r.clone())).is_ok()
    };
    for id in 0..workers.len() {
        busy += usize::from(dispatch(id));
    }
    while busy > 0 && start.elapsed() < bound {
        let Ok((id, i, message)) = rx.recv_timeout(bound.saturating_sub(start.elapsed())) else {
            break;
        };
        open[i] = false;
        log(&message);
        if !dispatch(id) {
            busy -= 1;
        }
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
