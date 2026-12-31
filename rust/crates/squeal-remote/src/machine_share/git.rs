//! Runs may overlap. Once a writer queues, later runs wait for the writer.
use super::*;
use std::sync::Condvar;

#[derive(Default)]
struct Access {
    readers: usize,
    writing: bool,
}
#[derive(Default)]
pub(super) struct Gate {
    access: Mutex<Access>,
    change: Condvar,
}
pub struct GitLease(Option<Arc<Gate>>);
pub(super) struct Writer(Arc<Gate>);
impl Drop for GitLease {
    fn drop(&mut self) {
        if let Some(gate) = &self.0 {
            gate.access.lock().unwrap().readers -= 1;
            gate.change.notify_all();
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.0.access.lock().unwrap().writing = false;
        self.0.change.notify_all()
    }
}
impl Gate {
    pub fn notify(&self) {
        self.change.notify_all()
    }
    // The owner serializes writers. Exit interrupts a wait, not a write in flight.
    pub fn writer(
        self: &Arc<Self>,
        exit: &AtomicBool,
        cancel: Option<&AtomicBool>,
    ) -> Result<Writer> {
        let mut a = self.access.lock().unwrap();
        a.writing = true;
        loop {
            if exit.load(Ordering::Acquire) || cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
                a.writing = false;
                self.change.notify_all();
                return Err(if exit.load(Ordering::Acquire) {
                    ENDING
                } else {
                    "its lane closed"
                }
                .into());
            }
            if a.readers == 0 {
                return Ok(Writer(self.clone()));
            }
            a = self
                .change
                .wait_timeout(a, Duration::from_millis(20))
                .unwrap()
                .0;
        }
    }
}
impl SharedMachine {
    pub fn git_current(&self) -> bool {
        self.shared
            .current
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|m| m.git_current)
    }
    /// Squeal keeps a repository there, also while this one is behind ours.
    pub fn manages_git(&self) -> bool {
        let current = self.shared.current.lock().unwrap();
        current.as_ref().is_some_and(|m| m.managed_git)
    }
    pub fn git_lease(&self) -> GitLease {
        if !self.manages_git() {
            return GitLease(None);
        }
        let gate = &self.shared.git;
        let mut a = gate.access.lock().unwrap();
        while a.writing {
            a = gate.change.wait(a).unwrap()
        }
        a.readers += 1;
        GitLease(Some(gate.clone()))
    }
    pub fn refresh_git_with(&self, cancel: Option<Arc<AtomicBool>>) -> Result<()> {
        let read = cancel.clone();
        let generation = self.call(move |o| {
            let awake = o.awake();
            let stale = o
                .machine
                .as_mut()
                .is_some_and(|m| m.sync_git(None, read.as_deref()) == Some(false));
            o.publish(awake);
            Ok((awake && stale && !o.ended()).then_some(o.incarnation))
        })?;
        let Some(generation) = generation else {
            return Ok(());
        };
        let write = cancel.clone();
        self.serial_work(cancel.as_deref(), || {
            self.call(move |o| {
                if !o.awake() || o.incarnation != generation {
                    return Ok(());
                }
                let _guard = o.shared.git.writer(&o.shared.exit, write.as_deref())?;
                let ssh = o
                    .shared
                    .current
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .ssh
                    .clone();
                o.machine
                    .as_mut()
                    .unwrap()
                    .sync_git(Some(&ssh), write.as_deref());
                o.publish(true);
                Ok(())
            })
        })
    }
}
