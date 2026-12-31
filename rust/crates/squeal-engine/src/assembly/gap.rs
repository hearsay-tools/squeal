//! 003-52 (003 D7): a runner that cannot start or list costs only its own
//! files. Its slot holds `Host::Failed`, the other runners publish without
//! it, and a retry beside them brings it back. A `Gap` lasts until a listing
//! of that runner is published, so no reader can take the rest for everything.
use super::*;
use host::{Attempt, Polled, Worker};
use squeal_remote::{lane::Lane, summary::LaneState};
use squeal_wire::Method;
use std::sync::Arc;

const RETRY_MS: u64 = 1_000;
const RETRY_CAP_MS: u64 = 30_000;
const REASON_CHARS: usize = 400;

pub(super) struct Gap {
    reason: String,
    /// A remote lane answered without a listing. Its adapter is still live.
    pub(super) unplanned: bool,
    delay: u64,
    due: u64,
    asked: bool,
    /// A wait asked. If that brings nothing, it is no failure of its own.
    for_wait: bool,
    pub(super) attempt: Option<Attempt>,
    /// The session that failed, until it has ended.
    pub(super) old: Option<Worker>,
    /// The retry listed, and the next discovery scans it with the others.
    pub(super) recovering: bool,
    /// A sibling published these edits without this part. Only its eventual
    /// listing can say which tests depend on them.
    edits: HashSet<PathId>,
}

pub use squeal_store::failed_runners::FailedRunner;

/// The settings do not allow any runner to be configured, so there is no host
/// that could fail. `start` returns it too, when no engine exists yet.
#[derive(Debug)]
pub struct NoRunner(String);
impl NoRunner {
    pub(super) fn wrap(e: io::Error) -> io::Error {
        io::Error::new(e.kind(), Self(e.to_string()))
    }
    pub fn of(e: &io::Error) -> Option<FailedRunner> {
        let Self(why) = e.get_ref()?.downcast_ref()?;
        Some(FailedRunner::every(reason(why)))
    }
}
impl std::fmt::Display for NoRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for NoRunner {}

/// Which stored files belong to a runner that is failed now. Their rows stay
/// listed, without a key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Withheld {
    named: HashSet<String>,
    /// A failed runner that names its own projects owns every project that
    /// no configured or listed runner has.
    open: bool,
    others: HashSet<String>,
}
impl Withheld {
    /// Nothing is listed, also not the files of a project that is configured no more.
    pub fn all() -> Self {
        Self {
            open: true,
            ..Default::default()
        }
    }
    pub fn is_empty(&self) -> bool {
        !self.open && self.named.is_empty()
    }
    pub fn covers(&self, project: &str) -> bool {
        self.named.contains(project) || (self.open && !self.others.contains(project))
    }
}

/// One line for a person: no protocol prefix, no stack. Beside a remote the
/// call that failed is named too. A live host and the retry in a new one fail
/// at two calls for one reason (032-1276).
pub(super) fn reason(mut error: &str) -> String {
    while let Some(rest) = error.strip_prefix("runner host: ") {
        let call = rest.split_once(": ");
        error = match call.filter(|(call, _)| Method::try_from(*call).is_ok()) {
            Some((_, why)) => why,
            None => rest,
        };
    }
    let line = error.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or("no reason given")
        .chars()
        .take(REASON_CHARS)
        .collect()
}

impl Spec {
    pub(super) fn runner(&self) -> &str {
        self.at().runner.map_or("process", squeal_policy::Kind::id)
    }
}

impl WorktreeEngine {
    /// In configuration order. Not empty: no listing here is complete.
    pub fn failed_runners(&self) -> Vec<FailedRunner> {
        if let Some(why) = &self.unlisted {
            return vec![FailedRunner::every(why.clone())];
        }
        self.runners_of(|part| self.gaps.contains_key(&part))
    }
    /// What the pending inventory still lacks. Its gaps close at the ack, so
    /// a runner that it lists again is not failed here any more.
    pub fn pending_failures(&self) -> (Vec<FailedRunner>, Withheld) {
        let failed = |part| self.is_failed(part);
        (self.runners_of(failed), self.withheld_by(failed))
    }
    fn runners_of(&self, failed: impl Fn(usize) -> bool) -> Vec<FailedRunner> {
        self.gaps
            .iter()
            .filter(|&(&part, _)| failed(part))
            .filter_map(|(&part, gap)| {
                let spec = self.config.hosts.get(part)?;
                Some(FailedRunner {
                    runner: spec.runner().into(),
                    project: spec.required_project().map(str::to_owned),
                    reason: gap.reason.clone(),
                })
            })
            .collect()
    }
    pub(super) fn gap_counts(&self) -> (usize, bool) {
        let retrying = self
            .gaps
            .values()
            .any(|g| g.attempt.is_some() || g.recovering || g.due <= self.now);
        (self.gaps.len().max(self.unlisted.iter().len()), retrying)
    }
    pub(super) fn is_failed(&self, part: usize) -> bool {
        self.gaps.get(&part).is_some_and(|gap| {
            gap.unplanned && !gap.recovering
                || self
                    .hosts
                    .get(part)
                    .is_none_or(|h| matches!(h, Host::Failed))
        })
    }
    pub fn withheld(&self) -> Withheld {
        if self.none_left() {
            return Withheld::all();
        }
        self.withheld_by(|part| self.gaps.contains_key(&part))
    }
    fn withheld_by(&self, failed: impl Fn(usize) -> bool) -> Withheld {
        let mut held = Withheld::default();
        for (part, spec) in self.config.hosts.iter().enumerate() {
            match (failed(part), spec.required_project()) {
                (true, Some(name)) => _ = held.named.insert(name.into()),
                (true, None) => held.open = true,
                (false, Some(name)) => _ = held.others.insert(name.into()),
                (false, None) => (),
            }
        }
        if held.open {
            let listed = |&(_, &part): &(&String, &u32)| !failed(part as usize);
            let names = self.scan.parts.iter().filter(listed).map(|(name, _)| name);
            held.others.extend(names.cloned());
            held.others.extend(held.named.iter().cloned());
        }
        held
    }

    /// Discoveries that ended with no runner left. A caller that asked for a
    /// listing compares it with [`Self::listing_failure_due`].
    pub fn listing_failures(&self) -> u64 {
        self.listing_failures
    }
    /// The count at which a request made now has its answer: one whole
    /// discovery after it. One under way may have started before an edit.
    pub fn listing_failure_due(&self) -> u64 {
        self.listing_failures + 1 + u64::from(self.state == State::Discover)
    }
    pub(super) fn count_listing_failure(&mut self) {
        self.listing_failures += u64::from(self.none_left());
    }
    fn none_left(&self) -> bool {
        self.unlisted.is_some()
            || (!self.gaps.is_empty() && self.gaps.len() >= self.config.hosts.len())
    }
    pub(super) fn no_runner(&mut self, e: io::Error) -> io::Error {
        self.unlisted = Some(reason(&e.to_string()));
        e
    }

    /// No runner can be keyed without its packages.
    pub(super) fn note_unreadable(&mut self, e: &io::Error) {
        if let Some(why) = crate::install::unreadable(e) {
            for part in 0..self.config.hosts.len() {
                self.record_gap(part, &why);
            }
        }
    }

    /// What ended two tries in a row will likely end the next one too. No try
    /// after it lists anything, so status and a session start name it (032-1248).
    pub(super) fn note_repeated(&mut self, message: &str) {
        let named = self.unlisted.is_some() || !self.gaps.is_empty();
        if !named && self.failures > 0 && self.problem.as_deref() == Some(message) {
            for part in 0..self.config.hosts.len() {
                self.record_gap(part, message);
            }
        }
    }

    /// Try the failed runners again now, not at their next backoff.
    pub fn retry_failed(&mut self) {
        if let Some(remote) = self.remote() {
            remote.request_wake_retry();
        }
        // A request can arrive either during the backoff or in the scan
        // itself. In both cases the next lane call is ordinary activity.
        if let Some(retry) = self.scan.retry.take() {
            retry.activity();
        } else if std::mem::take(&mut self.remote.retry_discovery)
            && let Some(retry) = self.remote().and_then(|r| r.listing_retry())
        {
            retry.activity();
        }
        let now = self.now;
        for gap in self.gaps.values_mut() {
            match &gap.attempt {
                Some(Attempt::Routed(_, _, Some(retry))) => retry.activity(),
                Some(_) => (),
                None => {
                    gap.asked = true;
                    gap.due = gap.due.min(now);
                }
            }
        }
        self.retry_at = self.retry_at.min(self.retry_from);
    }
    /// Somebody waits for an answer. A lane that listed nothing because it did
    /// not reach its machine tries now too, and not only at the time of its own
    /// next try, which stays. A machine that refuses has answered, and a wait
    /// changes nothing there.
    pub fn reach_lost(&mut self) {
        let unplanned = self.gaps.iter().filter(|(_, gap)| gap.unplanned);
        let lanes = unplanned.filter_map(|(&part, _)| Some((part, self.lane(part)?)));
        let mut lost: Vec<_> = lanes.collect();
        lost.retain(|(_, lane)| lane.report().state == LaneState::Unreachable);
        if lost.is_empty() {
            return;
        }
        self.retry_failed();
        for (part, lane) in lost {
            self.gaps.get_mut(&part).unwrap().for_wait = true;
            lane.reach_for_wait();
        }
    }
    /// New code can repair a runner, so its backoff starts over too.
    pub(super) fn note_gap_edit(&mut self) {
        for gap in self.gaps.values_mut() {
            gap.delay = RETRY_MS;
        }
        self.retry_failed();
    }

    /// Discovery starts a part again unless only that runner is failed: then
    /// its retry runs beside the others, which never wait for it.
    pub(super) fn starts_failed(&self, part: usize) -> bool {
        let starts_with_machine = || {
            let place = self.config.hosts[part].at().place;
            self.remote.handle.is_some()
                && place
                    .with_machine(self.remote.python)
                    .facts()
                    .starts_with_machine
        };
        self.barred.contains(&part)
            || self.gaps.get(&part).is_some_and(|g| !g.unplanned)
                && self.gaps.len() < self.config.hosts.len()
                && !starts_with_machine()
    }

    /// Record why this part has no listing. True when the others can go on
    /// without it. A run still tied to its session needs the ordinary loss
    /// fences. Routed JS has no separate listing attempt yet.
    pub(super) fn fail_part(&mut self, part: usize, error: &str) -> bool {
        self.record_gap(part, error);
        let busy = self.flights.iter().any(|f| {
            let over = f.lost_or_not_started() || self.submitted(f);
            f.part == part && !(f.owned.is_none() && over)
        });
        if busy
            || self.config.hosts.len() < 2
            || matches!(self.hosts.get(part), Some(Host::Routed(host)) if host.native.is_none())
        {
            return false;
        }
        let stalled = self.scan.stalled(part);
        self.scan.forget(part);
        self.cache.remove(&part);
        self.first.aside().remove(&part);
        match self.hosts.get_mut(part) {
            Some(slot) => {
                let old = std::mem::replace(slot, Host::Failed);
                match self.retire_failed(old, stalled) {
                    Ok(worker) => self.gaps.get_mut(&part).unwrap().old = Some(worker),
                    Err(e) => self.last_loss = Some(format!("retirement: {e}")),
                }
            }
            None => self.hosts.push(Host::Failed),
        }
        true
    }
    /// A session ended while other sessions run tests. It takes only its own
    /// runs with it, and comes back like any failed runner. False: nothing
    /// else runs, so every host starts again.
    pub(super) fn lose_part(&mut self, part: usize, error: &str) -> bool {
        let own = |f: &Flight| f.part == part && f.owned.is_none();
        if self.config.hosts.len() < 2
            || matches!(self.hosts.get(part), Some(Host::Routed(_)))
            || !self.flights.iter().any(|f| f.active() && f.part != part)
            || self.flights.iter().any(|f| f.part == part && !own(f))
        {
            return false;
        }
        let submitted = self.outcomes.pending().map(|b| b.run.run_id.clone());
        for f in self.flights.iter_mut().filter(|f| own(f)) {
            if !f.lost_or_not_started() && submitted.as_ref() != Some(&f.run) {
                f.lost(&self.hosts, error);
            }
        }
        self.last_loss = Some(error.to_owned());
        let failed = self.fail_part(part, error);
        self.reconcile();
        failed
    }
    /// Its result is with the writer, which owns it until the ack.
    fn submitted(&self, f: &Flight) -> bool {
        self.outcomes
            .pending()
            .is_some_and(|b| b.run.run_id == f.run)
    }
    pub(super) fn record_unplanned(&mut self, part: usize, error: &str) {
        self.record_gap(part, error);
        let gap = self.gaps.get_mut(&part).unwrap();
        gap.unplanned = true;
    }
    pub(super) fn record_gap(&mut self, part: usize, error: &str) {
        let now = self.now;
        // The runner says only that it, or a package, is not there.
        let js = matches!(self.config.hosts.get(part), Some(Spec::Js(..)));
        let why = js.then(|| crate::install::dangling(self.reg.env.root()));
        let why = why.flatten();
        let gap = self
            .gaps
            .entry(part)
            .and_modify(|g| {
                if !g.for_wait {
                    g.delay = g.delay.saturating_mul(2).min(RETRY_CAP_MS);
                }
            })
            .or_insert(Gap {
                reason: String::new(),
                unplanned: false,
                delay: RETRY_MS,
                due: 0,
                asked: false,
                for_wait: false,
                attempt: None,
                old: None,
                recovering: false,
                edits: HashSet::new(),
            });
        // The request had its try. The machine knows if a wake is still owed.
        gap.asked = false;
        gap.reason = reason(why.as_deref().unwrap_or(error));
        gap.recovering = false;
        let early = self.remote.handle.as_ref().and_then(|r| r.wake_retry_in());
        // Then `poll_gaps` asks the lane, as it would have without the wait.
        let delay = match std::mem::take(&mut gap.for_wait) {
            true => RETRY_MS,
            false => gap.delay,
        };
        gap.due = now.saturating_add(early.map_or(delay, |ms| ms.min(delay)));
    }
    /// Projects whose own Node cannot be verified fail before they start. When
    /// that leaves no runner, the discovery ends here, with every one on record.
    pub(super) fn record_bad_nodes(&mut self, bad: Vec<(String, io::Error)>) -> io::Result<()> {
        self.barred.clear();
        for (name, e) in bad {
            let own = |s: &Spec| s.at().own_node() && s.required_project() == Some(&name);
            let part = self.config.hosts.iter().position(own);
            let Some(part) = part else { return Err(e) };
            self.barred.insert(part);
            let why = reason(&e.to_string());
            if self.gaps.get(&part).is_none_or(|g| g.reason != why) {
                self.record_gap(part, &why);
            }
        }
        if !self.barred.is_empty() && self.barred.len() == self.config.hosts.len() {
            return Err(self.named_failures());
        }
        Ok(())
    }

    /// Every runner failed, so the discovery fails, as it does for one.
    pub(super) fn all_failed(&self) -> Option<io::Error> {
        if self.hosts.is_empty() || !self.hosts.iter().all(|h| matches!(h, Host::Failed)) {
            return None;
        }
        Some(self.named_failures())
    }
    fn named_failures(&self) -> io::Error {
        let named: Vec<_> = self
            .failed_runners()
            .into_iter()
            .map(|f| format!("{}: {}", f.runner, f.reason))
            .collect();
        io::Error::other(named.join("; "))
    }

    /// A part whose listing this inventory publishes has no gap any more.
    /// Returns the parts that came back with the edits they missed.
    pub(super) fn close_gaps(&mut self) -> HashMap<u32, HashSet<PathId>> {
        let mut back = HashMap::new();
        for part in self.gaps.keys().copied().collect::<Vec<_>>() {
            if self.is_failed(part) {
                let edits = &mut self.gaps.get_mut(&part).unwrap().edits;
                edits.extend(self.changed.iter().filter(|p| !self.earlier.contains(p)));
            } else {
                let mut gap = self.gaps.remove(&part).unwrap();
                gap.edits.extend(&self.changed);
                back.insert(part as u32, gap.edits);
            }
        }
        back
    }
    pub(super) fn returning(&self, project: &str) -> bool {
        self.scan
            .parts
            .get(project)
            .is_some_and(|&part| self.gaps.contains_key(&(part as usize)))
    }

    /// The hosts are going away: a retry must not outlive them.
    pub(super) fn stop_attempts(&mut self) {
        for gap in self.gaps.values_mut() {
            self.retiring.extend(gap.attempt.take().map(Attempt::stop));
            self.retiring.extend(gap.old.take());
            gap.recovering = false;
            gap.due = gap.due.min(self.now);
        }
    }

    /// Drive the retries beside a published inventory, never inside a scan.
    /// True if only a timer on a live adapter asks for discovery.
    pub(super) fn poll_gaps(&mut self) -> bool {
        if self.gaps.is_empty() || !self.tries_gaps() || self.restart {
            return false;
        }
        let mut listed = false;
        let mut timed = false;
        for part in self.gaps.keys().copied().collect::<Vec<_>>() {
            // A not-planned reply left the adapter in place. Retry on that
            // lane, never through the local host attempt below.
            if matches!(self.hosts.get(part), Some(Host::Routed(_))) {
                let prospect = self.part_has_prospect(part);
                let gap = self.gaps.get_mut(&part).unwrap();
                if gap.due <= self.now {
                    if std::mem::take(&mut gap.asked) {
                        listed = true;
                    } else if gap.unplanned && !prospect {
                        gap.due = self.now.saturating_add(RETRY_MS);
                    } else {
                        timed = true;
                        // Try again later if sleep denies the scan.
                        gap.due = self.now.saturating_add(RETRY_MS);
                    }
                }
                continue;
            }
            if !matches!(self.hosts.get(part), Some(Host::Failed)) {
                continue;
            }
            let gap = self.gaps.get_mut(&part).unwrap();
            // The last session must be gone before another one starts.
            if gap.old.as_ref().is_some_and(|w| !w.finished()) {
                continue;
            }
            gap.old = None;
            let attempt = match gap.attempt.take() {
                Some(attempt) => attempt,
                None if gap.due > self.now => continue,
                None => match self
                    .config
                    .attempt(&self.reg, part, &self.remote, gap.asked)
                {
                    Ok(None) => {
                        gap.due = self.now.saturating_add(RETRY_MS);
                        continue;
                    }
                    Ok(Some(attempt)) => attempt,
                    Err(e) => {
                        self.record_gap(part, &e.to_string());
                        continue;
                    }
                },
            };
            match attempt.poll(&self.listing, &self.ledger) {
                Polled::Pending(attempt) => gap.attempt = Some(attempt),
                Polled::Listed(host) => {
                    gap.asked = false;
                    gap.recovering = true;
                    host.on_answer(&self.reg.ring);
                    self.hosts[part] = host;
                    listed = true;
                }
                Polled::Failed(why, worker) => {
                    gap.old = Some(worker);
                    self.record_gap(part, &why);
                }
            }
        }
        if listed {
            self.reconcile();
        }
        timed && !listed
    }
    /// A listing would reach the machine of this part, or try to.
    fn part_has_prospect(&self, part: usize) -> bool {
        matches!(self.hosts.get(part), Some(Host::Routed(_)))
            && self.lane(part).is_none_or(|lane| lane.has_prospect())
    }
    fn lane(&self, part: usize) -> Option<Arc<Lane>> {
        match self.hosts.get(part) {
            Some(Host::Routed(h)) => h.runner.lane(),
            _ => None,
        }
    }
    /// The same for any part that a lane did not list.
    pub(super) fn has_prospect(&self) -> bool {
        let mut unplanned = self.gaps.iter().filter(|(_, gap)| gap.unplanned);
        unplanned.any(|(&part, _)| self.part_has_prospect(part))
    }
    /// Not beside a first part: the listing after it takes them in.
    fn tries_gaps(&self) -> bool {
        self.state == State::Ready && !self.inventory.partial
    }
    pub(super) fn gap_wake(&self) -> u64 {
        if !self.tries_gaps() {
            return u64::MAX;
        }
        self.gaps
            .values()
            .map(|g| {
                if g.attempt.is_some() {
                    self.now.saturating_add(5)
                } else {
                    g.due.max(self.now)
                }
            })
            .min()
            .unwrap_or(u64::MAX)
    }
}

#[test]
fn a_reason_names_neither_the_protocol_nor_the_call() {
    for (error, why) in [
        ("runner host: BROKEN", "BROKEN"),
        ("runner host: invalidate: runner host: BROKEN", "BROKEN"),
        (
            "runner host: testFiles: runner host: BROKEN\n at x",
            "BROKEN",
        ),
        (
            "runner host: testFiles: remote box refused: a: b",
            "remote box refused: a: b",
        ),
        ("runner host: Error: no config", "Error: no config"),
        ("testFiles: of the project", "testFiles: of the project"),
    ] {
        assert_eq!(reason(error), why);
    }
}
