use super::*;
use squeal_remote::{
    lease::Liveness,
    pool_router::prune_pools,
    presence::machine_scope,
    prune::{PruneOptions, registry_path},
};
use std::{
    ffi::OsStr,
    sync::atomic::{AtomicBool, Ordering},
};

impl Owner {
    pub(in crate::registration) fn configure(
        &self,
        e: &mut WorktreeEngine,
        seat: &Admission,
    ) -> io::Result<()> {
        let store = Store::new(self);
        let outages = store.outages()?;
        let pool = Arc::downgrade(&self.pool);
        e.remote_capacity(seat.handoff());
        let saved = store.clone();
        e.dormant_walks(move |files| saved.walks(files));
        let scratch = self.pool.scratch.clone();
        let id = self.id.clone();
        e.dormant_results(move |files| {
            crate::writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| {
                crate::results::dormant::lookup(tx, &id, files)
            })
        });
        let scratch = self.pool.scratch.clone();
        e.clone_times(move |files| {
            crate::writer::snapshot(&scratch, squeal_store::StoreKind::Main, |tx| {
                crate::results::times::newest(tx, files)
            })
        });
        // 032-1082. Tests and the nightly also walk each file and compare.
        let mut check = cfg!(feature = "dev-harness");
        e.configure_remote(|o| {
            store.attach(o, !outages.is_empty());
            o.daemon_live = Some(Arc::new(move |path| {
                let Ok(id) = layout::worktree_id_for(path) else {
                    return Liveness::Unknown;
                };
                if pool
                    .upgrade()
                    .is_some_and(|p| p.roots.lock().unwrap().contains_key(&id))
                {
                    Liveness::Alive
                } else {
                    Liveness::Unknown
                }
            }));
            check &= o.env.vars().contains_key(OsStr::new("SQUEAL_CHECK_WALKS"));
            self.pool.prune.start(o.env.clone());
        })?;
        let walks = crate::walks::Walks::new(&self.pool.scratch)?;
        e.share_walks(Arc::new(walks), check);
        e.retry_outages(outages);
        Ok(())
    }
}

/// The first registration supplies the clone's explicit HOME and XDG roots.
/// No registry means no provider work and no directory creation.
#[derive(Default)]
pub(in crate::registration) struct Prune {
    job: Mutex<Option<thread::JoinHandle<()>>>,
    cancelled: Arc<AtomicBool>,
}
impl Prune {
    fn start(&self, env: Arc<WorktreeEnv>) {
        if !registry_path(&env).exists() {
            return;
        }
        let mut job = self.job.lock().unwrap();
        if job.is_some() {
            return;
        }
        let cancelled = self.cancelled.clone();
        match thread::Builder::new()
            .name("remote-prune".into())
            .spawn(move || {
                let opts = PruneOptions {
                    scope: Some(machine_scope()),
                    cancelled: Some(cancelled),
                    daemon_live: Some(&|_| Liveness::Unknown),
                    ..Default::default()
                };
                match prune_pools(env, opts, |_, outcome| {
                    if let squeal_remote::prune::Outcome::Failed(_, why) = outcome {
                        eprintln!("remote prune: {why:?}");
                    }
                }) {
                    Err(e) => eprintln!("remote prune: {e}"),
                    Ok(result) => {
                        if let Some(problem) = result.problem {
                            eprintln!("remote prune skipped: {problem}");
                        }
                    }
                }
            }) {
            Ok(j) => *job = Some(j),
            Err(e) => eprintln!("remote prune start: {e}"),
        }
    }
}
impl Drop for Prune {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
