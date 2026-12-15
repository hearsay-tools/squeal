//! The native equivalent of the live adapter proxy. A member reads its target
//! at call time. Only async members join an in-progress walk (026 D20.7).
use super::*;

names!(AsyncMember {
    Invalidate => "invalidate", InvalidateIfLive => "invalidateIfLive", Recheck => "recheck",
    Affected => "affected", Closure => "closure", Enumerate => "enumerate", TestFiles => "testFiles",
    GlobalSetups => "globalSetups", Environment => "environment", Run => "run",
    ReleaseLane => "releaseLane", Close => "close",
});
#[derive(Debug)]
pub enum Dispatch<T: ?Sized> {
    Call(Arc<T>),
    NoRecreatedProjects,
    UnboundRun {
        summary: String,
        waits_for_lease: bool,
    },
    UnboundPlan {
        summary: String,
        waits_for_lease: bool,
    },
}
pub(super) trait Entry<R>: Send + Sync {
    fn prepare(&self, remote: &Arc<R>);
    fn discard(&self);
}
type Build<R, T> = dyn Fn(&Arc<R>) -> Arc<T> + Send + Sync;
struct Target<R, T: ?Sized> {
    build: Box<Build<R, T>>,
    made: Mutex<Option<(Weak<R>, Arc<T>)>>,
    closed: AtomicBool,
}
impl<R: PoolRemote, T: ?Sized + Send + Sync> Target<R, T> {
    fn get(&self, remote: &Arc<R>) -> Arc<T> {
        let mut made = self.made.lock().unwrap();
        if let Some((owner, target)) = &*made
            && owner.ptr_eq(&Arc::downgrade(remote))
        {
            return target.clone();
        }
        let target = (self.build)(remote);
        *made = Some((Arc::downgrade(remote), target.clone()));
        target
    }
}
impl<R: PoolRemote, T: ?Sized + Send + Sync> Entry<R> for Target<R, T> {
    fn prepare(&self, remote: &Arc<R>) {
        if !self.closed.load(Ordering::Acquire) {
            self.get(remote);
        }
    }
    fn discard(&self) {
        self.made.lock().unwrap().take();
    }
}
pub struct Routed<R: PoolRemote, T: ?Sized> {
    core: Arc<Core<R>>,
    base: Arc<T>,
    target: Arc<Target<R, T>>,
}
impl<R: PoolRemote> PoolRouter<R> {
    pub fn wrap<T: ?Sized + Send + Sync + 'static>(
        &self,
        base: Arc<T>,
        build: impl Fn(&Arc<R>) -> Arc<T> + Send + Sync + 'static,
    ) -> Routed<R, T> {
        let target = Arc::new(Target {
            build: Box::new(build),
            made: Mutex::default(),
            closed: AtomicBool::new(false),
        });
        let mut s = self.core.state.lock().unwrap();
        if !s.bound {
            let entry: Arc<dyn Entry<R>> = target.clone();
            s.entries.retain(|e| e.strong_count() > 0);
            s.entries.push(Arc::downgrade(&entry));
        }
        let remote = s.remote.clone();
        drop(s);
        if let Some(remote) = remote {
            target.prepare(&remote)
        }
        Routed {
            core: self.core.clone(),
            base,
            target,
        }
    }
}
impl<R: PoolRemote, T: ?Sized + Send + Sync> Routed<R, T> {
    /// Also used for traits: do not snapshot the local runner's traits before binding.
    pub fn current(&self) -> Arc<T> {
        self.core
            .remote()
            .map_or_else(|| self.base.clone(), |r| self.target.get(&r))
    }
    pub fn dispatch(&self, member: AsyncMember) -> Dispatch<T> {
        let s = self.core.state.lock().unwrap();
        let s = self.core.settled.wait_while(s, |s| s.walking).unwrap();
        if s.bound {
            let remote = s.remote.clone();
            drop(s);
            return Dispatch::Call(
                remote.map_or_else(|| self.base.clone(), |r| self.target.get(&r)),
            );
        }
        let waits_for_lease = s.waiting;
        match member {
            AsyncMember::Close => {
                self.target.closed.store(true, Ordering::Release);
                Dispatch::Call(self.base.clone())
            }
            AsyncMember::ReleaseLane => Dispatch::Call(self.base.clone()),
            AsyncMember::Run => Dispatch::UnboundRun {
                summary: s.line.clone(),
                waits_for_lease,
            },
            AsyncMember::Invalidate | AsyncMember::InvalidateIfLive | AsyncMember::Recheck => {
                Dispatch::NoRecreatedProjects
            }
            _ => Dispatch::UnboundPlan {
                summary: s.line.clone(),
                waits_for_lease,
            },
        }
    }
}
