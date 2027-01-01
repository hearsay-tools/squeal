//! Which messages to its machine a lane waits for now. Each has a limit of its
//! own, which the channel keeps (`Pending::expiry`): 30 minutes for an install,
//! two minutes for most others. An owner that waits for several of them in a
//! row counts only the time between them as its own (032-1363).
use squeal_wire::Method;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct OpenCalls(Arc<Mutex<Book>>);

/// What can take minutes, for the status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Sending,
    Setup,
    Install,
}
impl Step {
    pub fn text(self) -> &'static str {
        match self {
            Self::Sending => "changed files are on their way to it",
            Self::Setup => "its setup script runs",
            Self::Install => "its package install runs",
        }
    }
}

type Hook = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Book {
    next: u64,
    open: BTreeMap<u64, (Method, Instant)>,
    ended: Option<Instant>,
    step: Option<Step>,
    told: Option<Hook>,
}

/// One message, until its answer or its loss.
pub(super) struct Open {
    calls: OpenCalls,
    id: u64,
}

impl OpenCalls {
    pub(super) fn begin(&self, method: Method) -> Open {
        let mut book = self.0.lock().unwrap();
        let id = book.next;
        book.next += 1;
        book.open.insert(id, (method, Instant::now()));
        Open {
            calls: self.clone(),
            id,
        }
    }
    /// `told` runs when a step begins or ends.
    pub fn on_step(&self, told: Hook) {
        self.0.lock().unwrap().told = Some(told);
    }
    pub fn step(&self) -> Option<Step> {
        self.0.lock().unwrap().step
    }
    pub(super) fn during<T>(&self, step: Step, work: impl FnOnce() -> T) -> T {
        let set = |step| {
            let mut book = self.0.lock().unwrap();
            book.step = step;
            let told = book.told.clone();
            drop(book);
            if let Some(told) = told {
                told();
            }
        };
        set(Some(step));
        let done = work();
        set(None);
        done
    }
    /// The one that waits longest, and since when.
    pub fn oldest(&self) -> Option<(Method, Instant)> {
        self.0.lock().unwrap().open.values().next().copied()
    }
    /// How long nothing has been under way, counted from `since` at the most.
    pub fn idle(&self, since: Instant) -> Duration {
        let book = self.0.lock().unwrap();
        if !book.open.is_empty() {
            return Duration::ZERO;
        }
        book.ended.map_or(since, |at| at.max(since)).elapsed()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut book = self.calls.0.lock().unwrap();
        book.open.remove(&self.id);
        book.ended = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_time_without_a_message_counts() {
        let calls = OpenCalls::default();
        let since = Instant::now();
        let wait = || std::thread::sleep(Duration::from_millis(30));
        wait();
        assert!(calls.idle(since) >= Duration::from_millis(30));
        let install = calls.begin(Method::Install);
        let list = calls.begin(Method::TestFiles);
        wait();
        assert_eq!(calls.idle(since), Duration::ZERO);
        assert_eq!(calls.oldest().unwrap().0, Method::Install);
        drop(install);
        assert_eq!(calls.oldest().unwrap().0, Method::TestFiles);
        assert_eq!(calls.idle(since), Duration::ZERO);
        let before = Instant::now();
        drop(list);
        wait();
        assert!(calls.oldest().is_none());
        let idle = calls.idle(since);
        assert!(idle >= Duration::from_millis(30) && idle <= before.elapsed());
        let told = Arc::new(Mutex::new(vec![]));
        let (out, of) = (told.clone(), calls.clone());
        calls.on_step(Arc::new(move || out.lock().unwrap().push(of.step())));
        calls.during(Step::Install, || {
            assert_eq!(calls.step(), Some(Step::Install))
        });
        assert_eq!(*told.lock().unwrap(), [Some(Step::Install), None]);
        // What began after the last answer counts from its own start.
        assert!(calls.idle(Instant::now()) < Duration::from_millis(30));
    }
}
