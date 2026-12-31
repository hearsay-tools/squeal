//! Keep the producer of a published inventory, not the last selection of
//! a live worker. Quiet has no live workers and must compare the same proof.
use super::*;
use crate::assembly::remote::Listed;
use kit::Confirmation;
use squeal_hosts::{
    container,
    pytest::{
        Project,
        environment::{Interpreter, read_environment_cancellable},
    },
};
use squeal_remote::machine_share::ListingRetry;
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, TryRecvError},
    time::Instant,
};
use worker::Asked;

pub(in crate::assembly) enum Admission {
    Python {
        tree: Arc<WorktreeEnv>,
        project: Project,
        hash: String,
        fingerprint: Arc<str>,
        /// A comparison asks it again only if its program changed. A start of
        /// Python is a third of a session's start (032-745).
        interpreter: Interpreter,
    },
    PeerPython(Box<super::routed::PeerInstall>),
    Container(
        Arc<WorktreeEnv>,
        container::Admission,
        Option<Arc<super::container::Proof>>,
        /// Of the listing that it is from. An answer from the same one has it.
        u64,
    ),
}

enum Comparison {
    Current,
    Changed,
    Error(io::Error),
    Expired,
}

impl Admission {
    pub(in crate::assembly) fn local_selection(&self) -> Option<&Arc<str>> {
        match self {
            Self::Python { fingerprint, .. } => Some(fingerprint),
            Self::Container(..) | Self::PeerPython(_) => None,
        }
    }

    /// Whether a container's worker answered from the listing of this one.
    fn is_of(&self, answer: &Self) -> bool {
        matches!((self, answer), (Self::Container(.., a), Self::Container(.., b)) if a == b)
    }

    fn current(
        &self,
        stop: &AtomicBool,
        deadline: Instant,
        quiet: bool,
        retry: Option<&Arc<ListingRetry>>,
    ) -> Comparison {
        let expired = || stop.load(Ordering::Acquire) || Instant::now() >= deadline;
        if expired() {
            return Comparison::Expired;
        }
        // Mounted inputs can return false on expiry; Docker can return a
        // refusal. Classify here, not when the owner gets around to polling.
        match self.check(stop, deadline, quiet, retry) {
            _ if expired() => Comparison::Expired,
            Ok(true) => Comparison::Current,
            Ok(false) => Comparison::Changed,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Comparison::Expired,
            Err(e) => Comparison::Error(e),
        }
    }

    fn check(
        &self,
        stop: &AtomicBool,
        deadline: Instant,
        quiet: bool,
        retry: Option<&Arc<ListingRetry>>,
    ) -> io::Result<bool> {
        match self {
            Self::Python {
                tree,
                project,
                hash,
                fingerprint,
                interpreter,
            } => {
                let known = Some(interpreter);
                let env = read_environment_cancellable(tree, project, known, Some(stop))?;
                Ok(fingerprint.as_ref() == env.fingerprint
                    && *hash == env.hash
                    && env.is_current()?)
            }
            Self::PeerPython(proof) => proof.current(quiet, retry),
            Self::Container(tree, proof, mounted, _) => {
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
    result: mpsc::Receiver<Comparison>,
    deadline: Instant,
    caller: Option<Instant>,
    token: u64,
}

/// Whether the producers are as the published listing found them, for the runs
/// that have ended.
pub(in crate::assembly) struct Proving {
    /// Those that had ended when it was asked. The answer is for each of them.
    ended: Vec<u64>,
    withdrawals: u64,
    probe: Option<Probe>,
    /// Only the worker knows its container, so it answers itself.
    containers: Vec<Reply<Discovery>>,
    /// Of the JS runs that ended on a machine, by their part.
    lanes: Vec<(usize, Reply<Option<Listed>>)>,
}
impl Proving {
    pub(in crate::assembly) fn is_for(&self, f: &Flight) -> bool {
        self.ended.contains(&f.sequence)
    }
}
impl WorktreeEngine {
    pub fn abandon_confirmation(&mut self) {
        if self.probe.as_ref().is_some_and(|p| p.caller.is_some()) {
            self.expire_probe(None);
        }
    }

    // Expiring a request does not undo a completed refusal for this inventory.
    fn expire_probe(&mut self, reply: Option<Comparison>) {
        let Some(probe) = self.probe.as_ref() else {
            return;
        };
        let same = probe.token == self.token;
        let reply = reply.or_else(|| probe.result.try_recv().ok());
        self.end_probe();
        if same && reply.is_some_and(|r| self.producer_changed(r)) {
            self.withdraw_producers();
        }
    }

    fn producer_changed(&mut self, reply: Comparison) -> bool {
        match reply {
            Comparison::Current | Comparison::Expired => false,
            Comparison::Changed => true,
            Comparison::Error(e) => {
                self.last_loss = Some(format!("producer comparison: {e}"));
                true
            }
        }
    }

    pub(in crate::assembly) fn stop_probe(&mut self) {
        self.end_probe();
        self.stop_proving();
    }
    fn end_probe(&mut self) {
        if let Some(mut probe) = self.probe.take() {
            probe.worker.stop();
            self.retiring.push(probe.worker);
        }
    }
    // A caller polls with its original absolute deadline. A quiet comparison
    // uses the registration budget. Never reuse an earlier call's reply, nor one
    // that was asked before the last write.
    pub(in crate::assembly) fn producers_current(
        &mut self,
        caller: Option<Instant>,
    ) -> io::Result<Option<bool>> {
        if self.inventory.admissions.is_empty() {
            return Ok(Some(true));
        }
        if let Some(probe) = &self.probe
            && (probe.caller != caller || probe.token != self.token)
        {
            let open = probe.token == self.token && Instant::now() < probe.deadline;
            if open && caller.is_none() {
                return Ok(None); // after the hook that asks now
            }
            // A saved result or another caller says nothing of the producers.
            // Over a slow connection one often comes before the answer: ask
            // again, for what is published now (032-1032).
            self.expire_probe(None);
            if self.withdraw_next {
                return Ok(Some(false));
            }
        }
        if self.probe.is_none() {
            self.probe = Some(self.ask_producers(caller, self.inventory.admissions.clone())?);
        }
        let probe = self.probe.as_ref().unwrap();
        let result = probe.result.try_recv();
        let expired = Instant::now() >= probe.deadline;
        if caller.is_some() && (expired || matches!(result, Ok(Comparison::Expired))) {
            self.expire_probe(result.ok());
            return Err(io::ErrorKind::TimedOut.into());
        }
        let current = match result {
            Err(TryRecvError::Empty) if !expired => return Ok(None),
            Ok(Comparison::Expired) | Err(_) => false,
            Ok(reply) => !self.producer_changed(reply) && !expired,
        };
        self.end_probe();
        Ok(Some(current))
    }

    /// Whether the producers are as the listing found them, for the run
    /// `sequence` that has ended. It has a probe of its own, so it takes none
    /// from a hook that asks meanwhile. Anything but a plain yes is a no.
    pub(in crate::assembly) fn producers_stand(
        &mut self,
        sequence: u64,
    ) -> io::Result<Option<bool>> {
        let own = |p: &Proving| p.withdrawals == self.withdrawals && p.ended.contains(&sequence);
        if !self.proving.as_ref().is_some_and(own) {
            self.stop_proving();
            self.proving = Some(self.ask_for_the_ended()?);
        }
        let asked = self.proving.as_mut().unwrap();
        if let Some(probe) = &asked.probe {
            let reply = probe.result.try_recv();
            if matches!(reply, Err(TryRecvError::Empty)) && Instant::now() < probe.deadline {
                return Ok(None);
            }
            let mut probe = asked.probe.take().unwrap();
            probe.worker.stop();
            self.retiring.push(probe.worker);
            if !matches!(reply, Ok(Comparison::Current)) {
                self.stop_proving();
                return Ok(Some(false));
            }
        }
        while let Some((part, reply)) = asked.lanes.last() {
            let Some(reply) = reply.try_take() else {
                return Ok(None);
            };
            let listed = self.cache.get(part).zip(reply.ok().flatten());
            let same = listed.is_some_and(|(kept, (files, projects))| {
                kept.lists(&files) && kept.matches_routed(&projects) && kept.placed(&projects)
            });
            asked.lanes.pop();
            if !same {
                self.stop_proving();
                return Ok(Some(false));
            }
        }
        while let Some(reply) = asked.containers.last() {
            let Some(reply) = reply.try_take() else {
                return Ok(None);
            };
            asked.containers.pop();
            let same = reply.is_ok_and(|now| {
                self.remarks.extend(now.remark);
                let project = &now.environment.runner.project;
                let published = self.inventory.admissions.get(project);
                (now.admission.zip(published)).is_some_and(|(now, a)| a.is_of(&now))
            });
            if !same {
                self.stop_proving();
                return Ok(Some(false));
            }
        }
        Ok(Some(true))
    }
    fn ask_for_the_ended(&mut self) -> io::Result<Proving> {
        let parts: BTreeSet<_> = (self.flights.iter().filter(|f| !f.active()))
            .map(|f| f.part)
            .collect();
        // Another runner's machine says nothing of these runs (032-1032).
        let ours = |project: &String, a: &Admission| match a {
            Admission::Container(..) => false,
            Admission::PeerPython(_) => (parts.iter())
                .any(|&n| self.config.hosts[n].required_project() == Some(project.as_str())),
            Admission::Python { .. } => true,
        };
        let mut proofs = self.inventory.admissions.clone();
        proofs.retain(|project, a| ours(project, a));
        let probe = (!proofs.is_empty())
            .then(|| self.ask_producers(None, proofs))
            .transpose()?;
        let mut lanes = vec![];
        for n in parts {
            if let Host::Routed(r) = &self.hosts[n]
                && r.native.is_none()
            {
                let reply = r.list_again(self.reg.call_timeout);
                lanes.push((n, reply.map_err(io::Error::other)?));
            }
        }
        let mut containers = vec![];
        for host in &self.hosts {
            if let Host::Container(worker) = host {
                let asked = Asked {
                    changes: Some(self.withdrawals),
                    edits: vec![],
                };
                let reply = worker.discover(self.reg.call_timeout, asked);
                containers.push(reply.map_err(io::Error::other)?);
            }
        }
        let ended = self.flights.iter().filter(|f| !f.active());
        Ok(Proving {
            ended: ended.map(|f| f.sequence).collect(),
            withdrawals: self.withdrawals,
            probe,
            containers,
            lanes,
        })
    }
    pub(in crate::assembly) fn stop_proving(&mut self) {
        if let Some(mut probe) = self.proving.take().and_then(|p| p.probe) {
            probe.worker.stop();
            self.retiring.push(probe.worker);
        }
    }

    fn ask_producers(
        &mut self,
        caller: Option<Instant>,
        saved: HashMap<String, Arc<Admission>>,
    ) -> io::Result<Probe> {
        let limit = Instant::now() + self.reg.call_timeout;
        let deadline = caller.map_or(limit, |end| end.min(limit));
        let quiet = self.state == State::Quiet;
        let watch = self.remote().filter(|_| caller.is_none()).cloned();
        let (tx, result) = mpsc::channel();
        let ring = self.reg.ring.clone();
        let owner = self.kit.as_mut().and_then(|kit| kit.confirmation.take());
        let sender = owner.clone();
        let worker = Worker::start(move |_, stop| {
            let current = saved
                .values()
                .filter_map(|proof| {
                    // The watch can defer a sleeping peer, not a local
                    // producer. An explicit comparison never skips either.
                    let retry = match (&watch, proof.as_ref()) {
                        (Some(machine), Admission::PeerPython(_)) => Some(machine.listing_retry()?),
                        _ => None,
                    };
                    Some(proof.current(&stop, deadline, quiet, retry.as_ref()))
                })
                .find(|reply| !matches!(reply, Comparison::Current))
                .unwrap_or(Comparison::Current);
            if let Some(hook) = &sender {
                hook(Confirmation::BeforeSend);
            }
            let sent = tx.send(current).is_ok();
            ring();
            if sent && let Some(hook) = sender {
                hook(Confirmation::Sent);
            }
            Ok(())
        })?;
        if let Some(hook) = owner {
            hook(Confirmation::BeforeReceive);
        }
        Ok(Probe {
            worker,
            result,
            deadline,
            caller,
            token: self.token,
        })
    }
}
