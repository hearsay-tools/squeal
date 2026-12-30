//! Poll discovery without waiting on a call behind a run.
mod arrivals;
mod cache;
mod packed;
mod proof;
mod window;
pub(super) use arrivals::{Age, Arrivals};
pub(super) use cache::{Cache, Part, bytes_alone, edited, incremental, reach, same_environment};

use super::shared_walks::{Stored, Unconfirmed, Walks};
use super::*;
use crate::keying::{Identity, Producer};
use host::worker::Asked;
use squeal_wire::{
    ClientError,
    runner::{Affected, Closure, Environment, InvalidatedPath, Invalidation, Pending},
};
use std::collections::VecDeque;

pub(super) enum Poll {
    NotPlanned(ClientError),
    Done,
    Progressed,
    Waiting,
}

#[derive(Default)]
pub(super) struct Scan {
    /// Only a timed rediscovery owns this. Replacing or interrupting the
    /// scan drops the permit, even if a listing is still in flight.
    pub retry: Option<std::sync::Arc<squeal_remote::machine_share::ListingRetry>>,
    part: usize,
    call: Call,
    /// Questions to lanes that are not at their turn yet (032-1032).
    ahead: HashMap<usize, remote::Discovery>,
    proof: Option<host::Reply<host::Discovery>>,
    /// What a worker said about itself (`Discovery::remark`).
    pub remarks: Vec<String>,
    /// The engine's own count, for a worker that can answer again.
    pub withdrawals: u64,
    files: VecDeque<TestFileRef>,
    window: window::Window,
    pub cache: Cache,
    /// How many edits had come when it began (`Arrivals`).
    at: u64,
    /// Ask for the files again, also beside kept walks.
    relist: bool,
    pub pick: Option<first::Pick>,
    /// This is a first part: `pick` left tests out.
    pub left_out: bool,
    /// The published first part, if that is what this scan goes beyond.
    pub first: Option<std::sync::Arc<first::Lanes>>,
    /// What earlier scans kept of the parts that it was applied to.
    pub aside: Cache,
    /// `files` is this scan's answer, not a kept list.
    listed: bool,
    /// The tests of new lists that an edit added, each with its part.
    pub new_tests: Vec<(usize, TestFileRef)>,
    pub affected: HashMap<usize, Affected>,
    /// The same for the edits since the start, beside what changed before it.
    pub fresh: HashMap<usize, Affected>,
    pub cuts: HashMap<usize, edit::Cut>,
    /// Each with its part, and whether it is about `fresh`.
    pub bare: Vec<(usize, bool, edit::Bare)>,
    /// Questions about the edits that a new list left open. Asked once.
    pub late: Option<Vec<(usize, bool, edit::Bare)>>,
    pub parts: HashMap<String, u32>,
    pub environments: Vec<Environment>,
    pub admissions: HashMap<String, std::sync::Arc<host::Admission>>,
    pub producers: Vec<(String, Producer)>,
    pub closures: Vec<Closure>,
    pub incomplete: HashMap<TestFileRef, host::Gap>,
    moved: bool,
    /// A native runner was asked again after the keys were made from this.
    pub asked_again: bool,
}
#[derive(Default)]
enum Call {
    #[default]
    Begin,
    Native(host::Reply<host::Discovery>),
    Routed(remote::Discovery),
    /// With the numbers of the edits that it tells of.
    Invalidate(Pending<Invalidation>, HashMap<String, u64>),
    Recheck(Pending<Invalidation>),
    Affected(Pending<Affected>),
    List(Pending<Vec<TestFileRef>>),
    Environment(Pending<Vec<Environment>>),
    /// The walks that other worktrees made.
    Stored(Stored),
    Closures,
}
impl Scan {
    /// A valid scan must include exactly the returned environments plus the
    /// required project of each remaining host. One open-ended host (e.g.
    /// Vitest) makes absence unprovable until its environment arrives.
    pub fn projects<'a>(&'a self, config: &'a Config) -> Option<HashSet<&'a str>> {
        let pending =
            self.part + usize::from(matches!(self.call, Call::Stored(_) | Call::Closures));
        let mut projects: HashSet<_> = config.hosts[pending..]
            .iter()
            .map(Spec::required_project)
            .collect::<Option<_>>()?;
        projects.extend(self.parts.keys().map(String::as_str));
        (!projects.is_empty()).then_some(projects)
    }

    /// Drop what a failed part reported. Its slot is skipped from here on.
    pub fn forget(&mut self, part: usize) {
        let own = |project: &String| self.parts.get(project).is_some_and(|&p| p as usize == part);
        self.environments.retain(|e| !own(&e.runner.project));
        self.producers.retain(|(name, _)| !own(name));
        self.admissions.retain(|name, _| !own(name));
        self.closures.retain(|c| !own(&c.test_file.project));
        self.incomplete.retain(|f, _| !own(&f.project));
        self.parts.retain(|_, p| *p as usize != part);
        self.affected.remove(&part);
        self.fresh.remove(&part);
        self.cuts.remove(&part);
        self.bare.retain(|q| q.0 != part);
        self.late.iter_mut().for_each(|l| l.retain(|q| q.0 != part));
        self.cache.remove(&part);
        self.aside.remove(&part);
        self.ahead.remove(&part);
        if self.part == part {
            self.call = Call::Begin;
            self.listed = false;
            self.files.clear();
            self.window = window::Window::default();
        }
    }
    pub fn skip_unplanned(&mut self) {
        self.forget(self.part);
        self.part += 1;
    }
    pub fn part(&self) -> usize {
        self.part
    }
    /// A lane named other files or another environment than the publication
    /// holds, or there is nothing to compare its answer with. Known before
    /// the walks that follow it.
    pub fn moved(&self) -> bool {
        self.moved
            || matches!(&self.call, Call::Routed(d) if d.moved())
            || self.ahead.values().any(remote::Discovery::moved)
    }

    fn ask_lane(
        &mut self,
        part: usize,
        h: &host::Routed,
        changes: &[InvalidatedPath],
        remote: &remote::Remote,
        budget: Duration,
    ) -> Result<remote::Discovery, ClientError> {
        h.retry.set(self.retry.as_ref());
        let known = self.cache.remove(&part);
        let pick = self.pick.clone().filter(|_| h.native.is_none());
        let first = self.first.clone().map(|lanes| (part, lanes));
        remote::Discovery::submit(h, changes, (known, self.at), pick, first, remote, budget)
    }

    /// Each lane has a connection of its own, and over a slow one its answers
    /// take several round trips. One that is connected is asked beside the
    /// others. A first part leaves lanes out, and a retry has a permit for one.
    fn ask_ahead(
        &mut self,
        hosts: &[Host],
        changes: &[InvalidatedPath],
        remote: &remote::Remote,
        budget: Duration,
    ) {
        if self.pick.is_some() || self.retry.is_some() {
            return;
        }
        for (part, host) in hosts.iter().enumerate().skip(self.part + 1) {
            if let Host::Routed(h) = host
                && h.is_connected()
                && !self.ahead.contains_key(&part)
                // Its turn says why this lane has none.
                && let Ok(call) = self.ask_lane(part, h, changes, remote, budget)
            {
                self.ahead.insert(part, call);
            }
        }
    }

    /// Kept walks of a long listing are not for a first part.
    /// One that was taken over goes: the first part can walk its file itself,
    /// and then nothing would tell that the older walk is not confirmed.
    fn put_aside(&mut self, unconfirmed: &Unconfirmed) {
        let mut kept = self.cache.remove(&self.part);
        kept.iter_mut().for_each(|k| k.forget_taken(unconfirmed));
        self.aside.extend(kept.map(|kept| (self.part, kept)));
        self.left_out = true;
    }

    /// The runner knows every edit.
    fn told(
        &mut self,
        host: &mut Session,
        changes: &[InvalidatedPath],
        budget: Duration,
    ) -> Result<Call, ClientError> {
        let Some(cache) = self.cache.get_mut(&self.part) else {
            return Ok(Call::List(host.test_files(budget)?));
        };
        let known = cache.reached(changes);
        self.affected.extend(known.map(|reply| (self.part, reply)));
        Ok(Call::Environment(host.environment(budget)?))
    }

    /// A complete list, environment and every closure, including unchanged files.
    pub fn poll(
        &mut self,
        hosts: &mut [Host],
        (changes, arrivals): (&[InvalidatedPath], &Arrivals),
        mut edit: Option<&mut kit::KitEdit>,
        config: &Config,
        (remote, walks): (&mut remote::Remote, &mut Walks),
        budget: Duration,
    ) -> Result<Poll, ClientError> {
        let mut progress = Poll::Waiting;
        loop {
            let Some(host) = hosts.get_mut(self.part) else {
                return Ok(Poll::Done);
            };
            macro_rules! take {
                ($p:expr) => {
                    match $p.try_take() {
                        Some(result) => result?,
                        None => return Ok(progress),
                    }
                };
            }
            if matches!(host, Host::Failed) {
                self.part += 1;
                return Ok(Poll::Progressed);
            }
            if matches!(self.call, Call::Begin)
                && let Some(pick) = &self.pick
            {
                // A native runner cannot list some of its tests.
                if self.left_out
                    && !matches!(host, Host::Js(_))
                    && !matches!(host, Host::Routed(r) if r.native.is_none())
                {
                    self.part += 1;
                    return Ok(Poll::Progressed);
                }
                let kept = self.cache.get(&self.part);
                if kept.is_some_and(|kept| pick.leaves_out(kept.size())) {
                    self.put_aside(&walks.unconfirmed);
                }
            }
            if let Host::Routed(h) = host {
                match &self.call {
                    Call::Begin => {
                        remote.listing = None;
                        let asked = match self.ahead.remove(&self.part) {
                            Some(asked) => Ok(asked),
                            None => self.ask_lane(self.part, h, changes, remote, budget),
                        };
                        let failed = |e: &ClientError| Some((e.to_string(), None));
                        let asked = asked.inspect_err(|e| remote.listing = failed(e))?;
                        self.call = Call::Routed(asked);
                        self.ask_ahead(hosts, changes, remote, budget);
                    }
                    Call::Routed(reply) => {
                        let result = match reply.try_take() {
                            None => return Ok(progress),
                            Some(Ok(result)) => {
                                self.moved |= reply.moved();
                                result
                            }
                            Some(Err((error, reason))) => {
                                let outage =
                                    reason.as_ref().is_some_and(|r| r["kind"] == "not-planned");
                                remote.listing = Some((error.to_string(), reason));
                                return if outage {
                                    Ok(Poll::NotPlanned(error))
                                } else {
                                    Err(error)
                                };
                            }
                        };
                        result
                            .accept(self, config, self.part)
                            .inspect_err(|e| remote.listing = Some((e.to_string(), None)))?;
                        self.part += 1;
                        self.call = Call::Begin;
                    }
                    _ => unreachable!(),
                }
                return Ok(Poll::Progressed);
            }
            let Host::Js(host) = host else {
                match &mut self.call {
                    Call::Begin => {
                        let (Host::Pytest(worker)
                        | Host::Process(worker)
                        | Host::Container(worker)) = host
                        else {
                            unreachable!()
                        };
                        let asked = Asked {
                            changes: Some(self.withdrawals),
                            edits: changes.to_vec(),
                        };
                        self.call = Call::Native(worker.discover(budget, asked)?);
                    }
                    Call::Native(call) => {
                        let reply = take!(call);
                        let name = &reply.environment.runner.project;
                        if Some(name.as_str()) != config.hosts[self.part].required_project()
                            || self.parts.contains_key(name)
                        {
                            return Err(ClientError::Invalid(format!(
                                "wrong or duplicate project {name}"
                            )));
                        }
                        self.parts.insert(name.clone(), slot(self.part)?);
                        if let Some(admission) = reply.admission {
                            self.admissions.insert(name.clone(), admission);
                        } else if !matches!(config.hosts[self.part], Spec::Process(_)) {
                            return Err(ClientError::Invalid("missing producer admission".into()));
                        }
                        self.producers.push((name.clone(), reply.producer));
                        self.environments.push(reply.environment);
                        self.incomplete.extend(reply.incomplete);
                        self.remarks.extend(reply.remark);
                        self.closures.extend(reply.closures);
                        self.part += 1;
                        self.call = Call::Begin;
                    }
                    _ => unreachable!(),
                }
                return Ok(Poll::Progressed);
            };
            self.call = match &mut self.call {
                Call::Native(_) | Call::Routed(_) => unreachable!(),
                Call::Begin if !changes.is_empty() => {
                    // The kit reads the answer to its edit.
                    let unheard = match &edit {
                        Some(_) => changes.to_vec(),
                        None => arrivals.unheard(changes, &host.heard),
                    };
                    if unheard.is_empty() {
                        self.told(host, changes, budget)?
                    } else {
                        let numbers = arrivals.numbers(&unheard);
                        Call::Invalidate(host.invalidate(&unheard, budget)?, numbers)
                    }
                }
                Call::Begin if edit.as_ref().is_some_and(|e| e.external()) => {
                    match host.recheck(budget)? {
                        Some(p) => Call::Recheck(p),
                        None => Call::List(host.test_files(budget)?),
                    }
                }
                // Only new runtime inputs. The environment decides whether the
                // published list and walks still hold.
                Call::Begin if !self.relist && self.cache.contains_key(&self.part) => {
                    Call::Environment(host.environment(budget)?)
                }
                Call::Begin => Call::List(host.test_files(budget)?),
                Call::Invalidate(p, numbers) => {
                    let reply = take!(p);
                    if reply.relist == Some(true) || !reply.recreated_projects.is_empty() {
                        self.cache.remove(&self.part);
                        // Kept walks elsewhere have to go too, when it says so again.
                        host.heard.clear();
                    } else {
                        host.heard.extend(std::mem::take(numbers));
                    }
                    if let Some(edit) = edit.as_deref_mut().filter(|e| !e.external()) {
                        edit.invalidated.entry(self.part).or_insert(reply);
                        Call::Affected(host.affected(std::slice::from_ref(&edit.path), budget)?)
                    } else {
                        self.told(host, changes, budget)?
                    }
                }
                // Only the kit asks before the walks.
                Call::Affected(p) => {
                    let reply = take!(p);
                    if let Some(cache) = self.cache.get_mut(&self.part) {
                        cache.invalidate(changes, &reply);
                    }
                    if let Some(edit) = edit.as_deref_mut() {
                        edit.impact.entry(self.part).or_insert_with(|| Affected {
                            direct: reply.direct.clone(),
                            transitive: reply.transitive.clone(),
                        });
                    }
                    self.affected.insert(self.part, reply);
                    if self.cache.contains_key(&self.part) {
                        Call::Environment(host.environment(budget)?)
                    } else {
                        Call::List(host.test_files(budget)?)
                    }
                }
                Call::Recheck(p) => {
                    let reply = take!(p);
                    edit.as_deref_mut()
                        .unwrap()
                        .invalidated
                        .entry(self.part)
                        .or_insert(reply);
                    Call::List(host.test_files(budget)?)
                }
                Call::List(p) => {
                    let mut files = take!(p);
                    let new = early::added(&files, changes).into_iter();
                    self.new_tests.extend(new.map(|f| (self.part, f)));
                    if let Some(lanes) = &self.first {
                        lanes.listed(self.part, &files);
                    }
                    if let Some(pick) = self.pick.as_ref().filter(|p| p.leaves_out(files.len())) {
                        files = pick.of(&files);
                        self.put_aside(&walks.unconfirmed);
                    }
                    self.files = files.into();
                    self.listed = true;
                    Call::Environment(host.environment(budget)?)
                }
                Call::Environment(p) => {
                    let part = slot(self.part)?;
                    let envs = take!(p);
                    let Spec::Js(kind, _) = &config.hosts[self.part] else {
                        unreachable!()
                    };
                    let expected = config.hosts[self.part].required_project();
                    if envs.is_empty()
                        || envs.iter().any(|e| {
                            e.runner.runner_name != kind.as_str()
                                || expected.is_some_and(|p| e.runner.project != p)
                        })
                    {
                        return Err(ClientError::Invalid(format!(
                            "missing or inconsistent {kind:?} environment"
                        )));
                    }
                    let producer = Producer {
                        identity: Identity::host(host.started())?,
                        env: config.effective.clone(),
                    };
                    if let Some(lanes) = &self.first {
                        let now = envs.iter().map(|e| (e, &producer.identity));
                        lanes.named(self.part, now);
                    }
                    if let Some(cache) = self.cache.get_mut(&self.part) {
                        if !cache.matches(&envs) {
                            self.cache.remove(&self.part);
                            self.call = Call::List(host.test_files(budget)?);
                            return Ok(Poll::Progressed);
                        }
                        self.moved |= cache.moved;
                        let known = std::mem::take(&mut cache.files);
                        if std::mem::take(&mut self.listed) {
                            self.moved |= self.files != known;
                        } else {
                            self.files = known.into();
                        }
                    } else {
                        self.moved = true;
                    }
                    for env in envs {
                        if env.runner.runner_version == "unavailable"
                            || self.parts.contains_key(&env.runner.project)
                        {
                            return Err(ClientError::Invalid(format!(
                                "unavailable or duplicate project {}",
                                env.runner.project
                            )));
                        }
                        self.parts.insert(env.runner.project.clone(), part);
                        self.producers
                            .push((env.runner.project.clone(), producer.clone()));
                        self.environments.push(env);
                    }
                    if self
                        .files
                        .iter()
                        .any(|f| self.parts.get(&f.project) != Some(&part))
                    {
                        return Err(ClientError::Invalid(
                            "incomplete environment for inventory".into(),
                        ));
                    }
                    let own = |e: &&Environment| self.parts[&e.runner.project] == part;
                    let envs: Vec<_> = self.environments.iter().filter(own).collect();
                    // The runs of a first part are saved before anything is
                    // confirmed. With several parts a later one can make it one.
                    let first = self.left_out || self.pick.is_some() && config.hosts.len() > 1;
                    if let Some(kept) = self.cache.get_mut(&self.part).filter(|_| first) {
                        kept.forget_taken(&walks.unconfirmed);
                    }
                    let kept = self.cache.get(&self.part);
                    let left = |f: &&TestFileRef| kept.is_none_or(|kept| kept.walk(f).is_none());
                    let files: Vec<_> = self.files.iter().filter(left).cloned().collect();
                    // After an edit of a few files the runner is asked at once.
                    let many = files.len() >= window::WINDOW || files.len() == self.files.len();
                    let many = many && !first;
                    match many.then(|| walks.ask(&envs, files)).flatten() {
                        Some(stored) => Call::Stored(stored),
                        None => Call::Closures,
                    }
                }
                Call::Stored(stored) => {
                    let Some(found) = walks.answered(stored, budget) else {
                        return Ok(progress);
                    };
                    let new = || Part::read_at(self.at);
                    let kept = self.cache.entry(self.part).or_insert_with(new);
                    found.into_iter().for_each(|c| kept.keep(c));
                    Call::Closures
                }
                Call::Closures => match self.closures(host, walks, budget)? {
                    Poll::NotPlanned(error) => return Err(error),
                    Poll::Waiting => return Ok(progress),
                    Poll::Progressed => return Ok(Poll::Progressed),
                    Poll::Done => {
                        walks.listed();
                        self.cache.remove(&self.part);
                        self.listed = false;
                        self.part += 1;
                        self.call = Call::Begin;
                        return Ok(Poll::Progressed);
                    }
                },
            };
            progress = Poll::Progressed;
        }
    }
}

impl WorktreeEngine {
    /// Number of ordered closures retained by this scan, including reused walks. Diagnostic
    /// only: resets on discard or release, not evidence of a complete inventory.
    pub fn discovered_closures(&self) -> usize {
        self.scan.closures.len()
    }

    /// How often this engine keyed its whole inventory. Diagnostic only.
    pub fn key_steps(&self) -> u64 {
        self.keying.steps
    }
}
