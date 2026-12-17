//! Keep the producer of a published inventory, not the last selection of
//! a live worker. Quiet has no live workers and must compare the same proof.
use super::*;
use squeal_hosts::{
    container,
    pytest::{Project, environment::read_environment_cancellable},
};
use std::{
    sync::mpsc::{self, TryRecvError},
    time::Instant,
};

pub(in crate::assembly) enum Admission {
    Python {
        tree: Arc<WorktreeEnv>,
        project: Project,
        hash: String,
        fingerprint: Arc<str>,
    },
    PeerPython(Box<super::routed::PeerInstall>),
    Container(
        Arc<WorktreeEnv>,
        container::Admission,
        Option<Arc<super::container::Proof>>,
    ),
}
impl Admission {
    pub(in crate::assembly) fn local_selection(&self) -> Option<&Arc<str>> {
        match self {
            Self::Python { fingerprint, .. } => Some(fingerprint),
            Self::Container(..) | Self::PeerPython(_) => None,
        }
    }

    fn current(&self, stop: &AtomicBool, deadline: Instant, quiet: bool) -> io::Result<bool> {
        if stop.load(Ordering::Acquire) || Instant::now() >= deadline {
            return Ok(false);
        }
        match self {
            Self::Python {
                tree,
                project,
                hash,
                fingerprint,
            } => {
                let env = read_environment_cancellable(tree, project, Some(stop))?;
                Ok(fingerprint.as_ref() == env.fingerprint
                    && *hash == env.hash
                    && env.is_current()?)
            }
            Self::PeerPython(proof) => proof.current(quiet),
            Self::Container(tree, proof, mounted) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                // Rounding down can turn caller expiry into an early refusal.
                let timeout_ms = remaining.as_nanos().div_ceil(1_000_000) as u64;
                if !proof
                    .is_current(tree, stop, timeout_ms)
                    .map_err(|e| io::Error::other(e.note))?
                {
                    return Ok(false);
                }
                mounted
                    .as_ref()
                    .map_or(Ok(true), |p| p.current(tree, stop, deadline))
            }
        }
    }
}

pub(in crate::assembly) struct Probe {
    worker: Worker,
    result: mpsc::Receiver<io::Result<bool>>,
    deadline: Instant,
    caller: Option<Instant>,
    token: u64,
}
impl WorktreeEngine {
    pub fn abandon_confirmation(&mut self) {
        if self.probe.as_ref().is_some_and(|p| p.caller.is_some()) {
            self.stop_probe();
        }
    }
    pub(in crate::assembly) fn stop_probe(&mut self) {
        if let Some(mut probe) = self.probe.take() {
            probe.worker.stop();
            self.retiring.push(probe.worker);
        }
    }
    // A caller polls with its original absolute deadline. A quiet comparison
    // uses the registration budget. Never reuse an earlier call's reply.
    pub(in crate::assembly) fn producers_current(
        &mut self,
        caller: Option<Instant>,
    ) -> io::Result<Option<bool>> {
        if self.inventory.admissions.is_empty() {
            return Ok(Some(true));
        }
        if self
            .probe
            .as_ref()
            .is_some_and(|p| p.caller != caller || p.token != self.token)
        {
            self.stop_probe();
            return Ok(Some(false));
        }
        if self.probe.is_none() {
            let limit = Instant::now() + self.reg.call_timeout;
            let deadline = caller.map_or(limit, |end| end.min(limit));
            let saved = self.inventory.admissions.clone();
            let quiet = self.state == State::Quiet;
            let (tx, result) = mpsc::channel();
            let worker = Worker::start(move |_, stop| {
                let current = saved.values().try_fold(true, |ok, proof| {
                    Ok(ok && proof.current(&stop, deadline, quiet)?)
                });
                let _ = tx.send(current);
                Ok(())
            })?;
            self.probe = Some(Probe {
                worker,
                result,
                deadline,
                caller,
                token: self.token,
            });
        }
        let probe = self.probe.as_ref().unwrap();
        let result = probe.result.try_recv();
        // A caller can expire between the owner poll and this receive. Its
        // deadline also bounds the worker, so a late refusal is not a loss.
        let expired = Instant::now() >= probe.deadline;
        if caller.is_some() && expired {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let current = match result {
            Err(TryRecvError::Empty) if !expired => return Ok(None),
            Ok(Ok(ok)) => ok && !expired,
            Ok(Err(e)) if caller.is_some() && e.kind() == io::ErrorKind::TimedOut => return Err(e),
            Ok(Err(e)) => {
                self.last_loss = Some(format!("producer comparison: {e}"));
                false
            }
            Err(_) => false,
        };
        self.stop_probe();
        Ok(Some(current))
    }
}
