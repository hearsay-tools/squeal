//! 032-556: status says that background tests wait for CPU, and why the
//! shared pool cannot be used. One `pool-wait:<id>` row as stable writes it
//! (011-309), one `quiet:<id>` row for the waits for quiet (032-1414) and one
//! note. Writes never hold the engine up, and an error only delays them: they
//! say nothing that a result depends on.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Job, Priority},
};
use rusqlite::Transaction;
use squeal_engine::assembly::WatchLimit;
use squeal_json::{Object, Value, object, to_string};
use squeal_scheduler::{
    Allocation,
    capacity::{Decision, host::Gate},
};
use std::collections::BTreeMap;

/// Shorter waits are the usual turn-taking and cost no write.
const SHOWN_MS: u64 = 1_000;
/// A row that goes on is written this often. Status drops one of 30 s.
const REFRESH_MS: u64 = 10_000;
/// A lane without a refusal this long waits no more.
const FRESH_MS: u64 = 30_000;
const TOPIC: &str = "capacity:pool";

struct Lane {
    began: u64,
    last: u64,
    since: i64,
    gate: Gate,
}

/// A lane, whether its catch-up waits (or else what an edit cut), and until when.
type QuietEnd = (String, bool, u64);

pub(super) struct Desk {
    slots: host_slots::Slots,
    lanes: BTreeMap<String, Lane>,
    trouble: Option<Arc<str>>,
    /// What the system refuses to watch, and what the store shows (032-916).
    limit: (Option<WatchLimit>, Option<Option<WatchLimit>>),
    /// The lanes that the store shows, and when it was written.
    row: (Vec<String>, u64),
    /// The waits for quiet, and those that the store shows, if that is known.
    /// It is written when one begins, moves or is cut short, not when it ends:
    /// status drops a time that has passed.
    quiet: (Vec<QuietEnd>, Option<Vec<QuietEnd>>),
    /// The trouble that it shows, and when the last one was written.
    note: (Option<Arc<str>>, Option<u64>),
    /// Status ignores a row older than the daemon: a clock set back must
    /// not make it one.
    started: i64,
    job: Option<Request<()>>,
}

impl Desk {
    /// What the worktree's last owner left is checked at once.
    pub fn new(owner: &Owner, e: &WorktreeEngine, at: i64) -> Self {
        let mut desk = Self::empty(at);
        // `squeal start` reads the notes as soon as this worktree answers.
        if let Some(limit) = e.watch_limit()
            && let Some(job) = say(
                &owner.id,
                watch_limit::TOPIC,
                Some(watch_limit::text(limit)),
            )
        {
            wait(job, owner);
            desk.limit = (Some(limit), Some(Some(limit)));
        }
        desk
    }

    fn empty(at: i64) -> Self {
        Self {
            slots: Default::default(),
            lanes: BTreeMap::new(),
            trouble: None,
            limit: (None, None),
            row: (vec![String::new()], 0),
            quiet: (vec![], None),
            note: (Some("".into()), None),
            started: at,
            job: None,
        }
    }

    /// What one step's admission said. `planned`: the engine asked for all
    /// that may run now.
    pub fn observe(
        &mut self,
        decision: Decision,
        planned: bool,
        e: &WorktreeEngine,
        clock: (u64, i64),
    ) {
        let name = |lane, group| {
            let (group, runner) = e.lane_of(lane, group)?;
            Some(squeal_states::group_lane(&group, runner))
        };
        let asked = (decision.waits.iter())
            .filter_map(|w| Some((name(w.ask.lane, w.ask.pool.group)?, w.gate)))
            .collect();
        let running = (e.charged_tiers())
            .filter_map(|t| {
                let local = matches!(t.allocation, Allocation::Local(_));
                Some((name(t.lane, t.pool.group)?, local))
            })
            .collect::<Vec<_>>();
        self.turn(asked, &running, planned && !decision.started, clock);
        self.slots.observe(e);
        self.trouble = decision.trouble;
        self.limit.0 = e.watch_limit();
        let ends = e.quiet_ends(clock.0);
        let ends = ends.filter_map(|(lane, caught, end)| Some((name(lane, None)?, caught, end)));
        self.quiet(ends.collect(), clock.0);
    }

    fn quiet(&mut self, ends: Vec<QuietEnd>, now: u64) {
        if let Some(shown) = &mut self.quiet.1 {
            shown.retain(|(.., end)| *end > now);
        }
        self.quiet.0 = ends;
    }

    /// `asked`: the denied asks. `running`: each open tier's lane, and whether
    /// it has slots here. `all`: every lane that may run now was asked for.
    fn turn(
        &mut self,
        asked: Vec<(String, Option<Gate>)>,
        running: &[(String, bool)],
        all: bool,
        (now, at): (u64, i64),
    ) {
        // An ask without an answer holds back the ones behind it.
        let all = all && asked.iter().all(|(_, gate)| gate.is_some());
        for (name, gate) in &asked {
            if let Some(gate) = *gate {
                let lane = self.lanes.entry(name.clone()).or_insert(Lane {
                    began: now,
                    last: now,
                    since: at,
                    gate,
                });
                (lane.last, lane.gate) = (now, gate);
            }
        }
        self.lanes.retain(|name, lane| {
            let granted = running.iter().any(|(n, local)| n == name && *local);
            // A lane whose own tier runs is not asked for: it waits still.
            let wanted =
                asked.iter().any(|(n, _)| n == name) || running.iter().any(|(n, _)| n == name);
            !granted && (wanted || !all) && now.saturating_sub(lane.last) < FRESH_MS
        });
    }

    /// Nothing waits, and the store says so.
    pub fn still(&self) -> bool {
        self.job.is_none()
            && self.slots.still()
            && self.lanes.is_empty()
            && self.row.0.is_empty()
            && self.quiet.1.as_ref() == Some(&self.quiet.0)
            && self.trouble == self.note.0
            && self.limit.1 == Some(self.limit.0)
    }

    /// At most one write is under way.
    pub fn tick(&mut self, owner: &Owner, now: u64, at: i64) {
        let writer = &owner.pool.writer;
        if let Some(job) = self.job.take() {
            match job.poll(writer) {
                Ok(Step::Pending(job)) => return self.job = Some(job),
                Ok(Step::Committed(())) => (),
                Err(e) => {
                    self.slots.retry();
                    self.quiet.1 = None;
                    eprintln!("capacity status: {e}");
                }
            }
        }
        if let Some(job) = self.due(&owner.id, now, at) {
            self.job = Some(Request::new(job.settlement()));
        }
    }

    fn due(&mut self, id: &str, now: u64, at: i64) -> Option<Job<()>> {
        if let Some(job) = self.slots.due(id) {
            return Some(job);
        }
        if self.quiet.1.as_ref() != Some(&self.quiet.0) {
            self.quiet.1 = Some(self.quiet.0.clone());
            let row = quiet_row(&self.quiet.0, now, at.max(self.started));
            let key = format!("quiet:{id}");
            return Some(write(id, move |tx| notes::set(tx, &key, &row)));
        }
        let shown = |l: &Lane| now.saturating_sub(l.began) >= SHOWN_MS;
        let names: Vec<String> = (self.lanes.iter().filter(|(_, l)| shown(l)))
            .map(|(name, _)| name.clone())
            .collect();
        let old = |since: u64| now.saturating_sub(since) >= REFRESH_MS;
        if names != self.row.0 || (!names.is_empty() && old(self.row.1)) {
            let lanes = names.iter().map(|n| (&**n, &self.lanes[n]));
            let row = row(lanes, at.max(self.started));
            self.row = (names, now);
            return Some(put(id, row));
        }
        if self.limit.1 != Some(self.limit.0) {
            self.limit.1 = Some(self.limit.0);
            return say(id, watch_limit::TOPIC, self.limit.0.map(watch_limit::text));
        }
        // A pool that fails now and then must not write at each turn: the
        // note goes at once and comes back after the pause.
        let quiet = self.trouble.is_none() || self.note.1.is_none_or(old);
        if self.trouble == self.note.0 || !quiet {
            return None;
        }
        self.note.0 = self.trouble.clone();
        if self.trouble.is_some() {
            self.note.1 = Some(now);
        }
        let text = self.trouble.as_ref().map(|why| {
            format!(
                "Squeal cannot share test slots with your other repositories: {why}. \
                 Until it can, background tests keep to this repository's own limit."
            )
        });
        say(id, TOPIC, text)
    }

    /// The owner ends, and its lanes with it.
    pub fn stop(mut self, owner: &Owner) {
        if self.job.is_some() || !self.row.0.is_empty() {
            wait(put(&owner.id, String::new()), owner);
        }
        if let Some(job) = self.slots.stop(&owner.id) {
            wait(job, owner);
        }
        if let Some(Some(_)) = self.limit.1
            && let Some(job) = say(&owner.id, watch_limit::TOPIC, None)
        {
            wait(job, owner);
        }
    }
}

fn wait(job: Job<()>, owner: &Owner) {
    if let Err(e) = Request::new(job.settlement()).wait(&owner.pool.writer) {
        eprintln!("capacity status: {e}");
    }
}

/// `{at, lanes}`, or nothing to drop the row.
fn row<'a>(lanes: impl Iterator<Item = (&'a str, &'a Lane)>, at: i64) -> String {
    let mut all = Object::new();
    for (name, Lane { since, gate, .. }) in lanes {
        let wait = object! {
            "busyCores"=>gate.busy_cores.map_or(Value::Null, Value::Real),
            "cpus"=>gate.cpus as i64,"hostSlots"=>gate.host_slots as i64,
            "grants"=>gate.grants as i64,"since"=>*since,
        };
        all.insert(name, wait);
    }
    if all.is_empty() {
        return String::new();
    }
    to_string(&object! {"at"=>at,"lanes"=>all})
}

/// `{at, lanes, catchUp}` as stable writes it (`publishQuiet`), or nothing.
fn quiet_row(ends: &[QuietEnd], now: u64, at: i64) -> String {
    if ends.is_empty() {
        return String::new();
    }
    let of = |catch_up: bool| {
        let mut lanes = Object::new();
        for (lane, _, end) in ends.iter().filter(|(_, c, _)| *c == catch_up) {
            lanes.insert(lane.as_str(), at + end.saturating_sub(now) as i64);
        }
        lanes
    };
    to_string(&object! {"at"=>at,"lanes"=>of(false),"catchUp"=>of(true)})
}

fn put(id: &str, row: String) -> Job<()> {
    let key = format!("pool-wait:{id}");
    write(id, move |tx| notes::set(tx, &key, &row))
}

fn say(id: &str, topic: &'static str, text: Option<String>) -> Option<Job<()>> {
    let Some(text) = text else {
        let own = id.to_owned();
        return Some(write(id, move |tx| notes::clear(tx, &own, topic)));
    };
    let job = notes::add(id, &text, Some(topic), None, None);
    job.inspect_err(|e| eprintln!("capacity status: {e}")).ok()
}

pub(super) fn write(
    id: &str,
    f: impl Fn(&Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
) -> Job<()> {
    Job::new(id.to_owned(), Priority::Ledger, f)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GATE: Option<Gate> = Some(Gate {
        busy_cores: None,
        cpus: 4,
        host_slots: 2,
        grants: 2,
    });
    fn lane(name: &str) -> String {
        name.to_owned()
    }
    fn waiting(desk: &Desk) -> Vec<&str> {
        desk.lanes.keys().map(String::as_str).collect()
    }

    #[test]
    fn each_lane_waits_until_its_own_grant() {
        let mut desk = Desk::empty(0);
        let both = || vec![(lane("jest"), GATE), (lane("vitest"), GATE)];
        desk.turn(both(), &[], true, (0, 0));
        assert_eq!(waiting(&desk), ["jest", "vitest"]);
        // Vitest starts here. This turn did not come to Jest.
        let vitest = [(lane("vitest"), true)];
        desk.turn(vec![], &vitest, false, (1, 1));
        assert_eq!(waiting(&desk), ["jest"]);
        // An edit or a remote slot of Jest is no grant for its background.
        let jest = [(lane("vitest"), true), (lane("jest"), false)];
        desk.turn(vec![], &jest, true, (2, 2));
        assert_eq!(waiting(&desk), ["jest"]);
        assert_eq!(desk.lanes["jest"].since, 0);
        // Nothing of Jest runs and nothing asks for it: it waits no more.
        desk.turn(vec![], &vitest, true, (3, 3));
        assert!(waiting(&desk).is_empty());
    }

    #[test]
    fn an_unanswered_ask_ends_no_wait_behind_it() {
        let mut desk = Desk::empty(0);
        desk.turn(vec![(lane("slow:jest"), GATE)], &[], true, (0, 0));
        desk.turn(vec![(lane("jest"), None)], &[], true, (1, 1));
        assert_eq!(waiting(&desk), ["slow:jest"]);
        desk.turn(vec![], &[], false, (FRESH_MS, 0));
        assert!(waiting(&desk).is_empty(), "too old");
    }

    /// 032-1414: written when a wait begins, moves or is cut short, and not
    /// when it ends by itself.
    #[test]
    fn a_wait_for_quiet_is_stored_once_and_its_end_costs_no_write() {
        let mut desk = Desk::empty(0);
        desk.slots.due("w");
        desk.limit.1 = Some(None);
        desk.row.0.clear();
        desk.note.0 = None;
        // A daemon that was killed can have left one.
        assert!(!desk.still() && desk.due("w", 0, 0).is_some() && desk.still());
        let until = |end| vec![(lane("vitest"), true, end)];
        let mut writes = |ends, now: u64| {
            desk.quiet(ends, now);
            let job = desk.due("w", now, now as i64).is_some();
            assert!(desk.still());
            job
        };
        assert!(writes(until(120_000), 0));
        assert!(!writes(until(120_000), 1_000));
        // Another edit, then the end.
        assert!(writes(until(125_000), 5_000));
        assert!(!writes(vec![], 125_000));
        // `run --all` ends the next one early.
        assert!(writes(until(300_000), 180_000));
        assert!(writes(vec![], 181_000));
        assert_eq!(quiet_row(&[], 0, 7), "");
        let row = quiet_row(
            &[(lane("jest"), false, 30), (lane("vitest"), true, 90)],
            10,
            7,
        );
        assert_eq!(
            row,
            r#"{"at":7,"lanes":{"jest":27},"catchUp":{"vitest":87}}"#
        );
    }
}
