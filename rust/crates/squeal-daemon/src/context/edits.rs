use super::timing::Measurement;
use super::*;
use crate::consumers::Change;
use header::{Edits, LateNotes, OwedFile, Own};
use states::{
    lanes::LaneReads,
    model::{Outcome, Phase},
};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Notes {
    pub own: Option<Own>,
    pub saw: Option<usize>,
    pub late: LateNotes,
    pub patches: Vec<Patch>,
    pub progress: Option<Patch>,
}

pub(super) fn created(tx: &Transaction<'_>, id: &str, rev: i64) -> Result<Option<f64>> {
    tx.query_row(
        "SELECT created_at FROM revisions WHERE worktree_id=? AND number=?",
        (id, rev),
        |r| r.get(0),
    )
    .optional()
}
fn run_all(s: &Snapshot<'_>, id: &str) -> Result<bool> {
    let p = meta(s, "checkpoint.", id)?;
    if p["kind"] != "run-all" {
        return Ok(false);
    }
    if p.get("owed").is_some() {
        return Ok(true);
    }
    Ok(
        states::reads::checkpoint_by_id(s, p["id"].as_str().ok_or(Error::InvalidQuery)?)
            .map_err(store)?
            .is_some_and(|(c, _)| c.end.is_none()),
    )
}

pub(super) struct Read<'a> {
    pub writing: Option<(i64, Option<i64>)>,
    pub tx: &'a Transaction<'a>,
    pub pin: &'a Pin,
    pub ext: &'a External,
    pub status: &'a Status,
    pub event: Event,
    pub shown: bool,
    pub report: &'a Report<'a>,
    pub command: &'a J,
}
impl Read<'_> {
    pub fn notes(&self, fresh: Option<&Evidence>) -> Result<Notes> {
        let (tx, pin, id, h) = (self.tx, self.pin, &self.ext.id, &self.status.header);
        let rev = self.status.revision;
        let mut notes = Notes::default();
        let prior = slot(tx, pin, Slot::Late)?;
        if self.report.failed && prior.as_i64().is_some() {
            notes.patches.push(pin.patch(tx, Change::EndLate(rev))?)
        }
        let Some(fresh) = fresh else { return Ok(notes) };
        let edits_slot = slot(tx, pin, Slot::Edits)?;
        let Some(since) = edits_slot["since"].as_i64().filter(|n| *n < rev) else {
            return Ok(notes);
        };
        let said = edits_slot["said"].as_bool() == Some(true);
        let s = &Snapshot::borrowed(tx, StoreKind::Main);
        // Merge this batch's possible writer with an already witnessed window.
        // Only a revision actually observed here becomes durable, on acceptance.
        let write = window(&edits_slot, self.writing, rev);
        let Some(first) = first(tx, pin, since, &write)? else {
            return Ok(notes);
        };
        let timing = Measurement::read(tx, id)?;
        let rekeys = meta(s, "rekeyed.", id)?;
        let native = rekeys["native"].as_array().is_some();
        // Never interpret absent attribution as a completed edit.
        let unread = self.status.raw["daemon"].get("late").is_some();
        if !fresh.refining && rekeys.is_null() && !unread {
            return Ok(notes);
        }
        let keys: HashMap<_, _> = self
            .status
            .keys
            .iter()
            .zip(&fresh.files)
            .map(|(k, f)| (k.id(), (k, f)))
            .collect();
        let row = repos::worktree(s, id).map_err(store)?;
        let lanes = LaneReads::new(s, id, row.as_ref());
        let mut counted = HashSet::new();
        let mut spans = false;
        let mut unknown = 0;
        let mut due = vec![];
        if !fresh.refining && !rekeys.is_null() {
            for (name, entry) in rekeys.as_object().ok_or(Error::InvalidQuery)?.iter() {
                let Some(name) = name.as_str() else { continue };
                let Some(&(k, file)) = keys.get(name).filter(|(k, _)| k.key.is_some()) else {
                    continue;
                };
                let Some(last) = entry[1]
                    .as_i64()
                    .filter(|n| *n >= first && write[1].as_i64().is_none_or(|last| *n <= last))
                else {
                    continue;
                };
                let open = entry[0].as_i64();
                if (!entry[0].is_null() && open.is_none())
                    || last > rev
                    || open.is_some_and(|n| n < 0 || n > last)
                {
                    return Err(Error::InvalidQuery);
                }
                let asked = self.status.on_request.contains(name);
                if open.is_some() && !h.no_tests_at_edit && self.ext.held(s, &lanes, k, asked)? {
                    continue;
                }
                let missing = self
                    .status
                    .states
                    .file(name)
                    .is_some_and(|st| st.all.outcome[Outcome::Unknown.index()] > 0);
                // Native publication names the move once per edit, not once
                // per result. Only this fresh, exact-key evidence resolves it.
                let resolved = native
                    && (file.current
                        || file.runs_again()
                        || (missing && file.phase == Some(squeal_scheduler::Phase::Unknown)));
                if let Some(from) = open.filter(|_| !resolved) {
                    due.push((J::from(&file.path), from.max(first), &k.test_file));
                } else if !resolved && (k.pending.is_some() || (!file.current && !missing)) {
                    // Stable can close an edit without a result this engine can prove.
                    // Leave the edit count and cursor alone, not the rest of the report.
                    return Ok(notes);
                }
                unknown += usize::from(missing);
                counted.insert(name);
                spans |= last < rev;
            }
        }
        if counted.is_empty() && !fresh.refining {
            return Ok(notes);
        }
        let mut owed = vec![];
        for (path, from, file) in &due {
            owed.push(OwedFile {
                path,
                from: *from,
                created_at: created(tx, id, *from)?,
                timing: timing.bound(tx, file)?,
                overrunning: false, // No overrun producer in the scratch engine.
            });
        }
        let edits = Edits {
            since,
            refined: !fresh.refining,
            files: counted.len(),
            unknown,
            owed: &owed,
            revision_created_at: created(tx, id, rev)?,
            timing: timing.timings(),
        };
        notes.own = edits.count(spans);
        let all = notes.own.is_some() && owed.is_empty() && self.shown;
        if !self.report.failed {
            let phase = if self.event == Event::Tool {
                header::Delivery::Tool
            } else {
                header::Delivery::Other { shown_all: all }
            };
            notes.late = h.late_notes(&prior, phase, &edits, self.ext.at as f64, self.command);
            if let Some(mark) = &notes.late.mark {
                notes.patches.push(if mark.is_null() {
                    pin.read(tx, Slot::Late)?.clear()
                } else {
                    pin.patch(tx, Change::Late(rev))?
                });
            }
        }
        // A silent boundary may observe completion without delivering or
        // consuming the late closure. It cannot certify later tools silent.
        if native && !fresh.refining && !(prior.as_i64().is_some() && owed.is_empty()) {
            let after = since.max(prior["ended"].as_i64().unwrap_or_default());
            let due: Vec<_> = owed.iter().filter(|o| o.from > after).collect();
            let bound = edits
                .timing
                .bound_ms(&due.iter().map(|o| o.timing).collect::<Vec<_>>());
            let next = due
                .iter()
                .min_by_key(|o| o.from)
                .and_then(|o| o.created_at)
                .map(|at| at + if bound == 0. { 60_000. } else { bound });
            let progress = object! {"engine"=>&fresh.registration,"revision"=>rev,
            "closed"=>fresh.edit_seq,"next"=>next};
            if (due.is_empty() || next.is_some()) && slot(tx, pin, Slot::EditProgress)? != progress
            {
                notes.progress = Some(pin.patch(tx, Change::EditProgress(progress))?);
            }
        }
        let saw = !said && self.event != Event::Peek && notes.own.is_some();
        let pending = h.pending
            || self.status.raw["counts"]["pending"].as_i64().unwrap_or(0) > 0
            || self.status.raw["testFilesWithoutChecks"]["pending"]
                .as_i64()
                .unwrap_or(0)
                > 0;
        if saw
            && (pending
                || !self
                    .report
                    .files
                    .iter()
                    .any(|f| counted.contains(f.id().as_str())))
        {
            notes.saw = Some(counted.len())
        }
        let advance =
            all && (self.report.failed || prior.as_i64().is_none() || notes.late.mark.is_some());
        if advance || saw {
            notes.patches.push(pin.patch(
                tx,
                Change::OwnEdits {
                    since: if advance { rev } else { since },
                    said: said || saw,
                    write: (!advance).then_some(write),
                },
            )?)
        }
        // The result entries already name every completed file. Keep the
        // cursor update, but do not repeat it as an attribution sentence.
        if owed.is_empty()
            && !counted.is_empty()
            && counted
                .iter()
                .all(|id| self.report.files.iter().any(|f| f.id() == *id))
        {
            notes.own = None;
        }
        Ok(notes)
    }
}

/// Did somebody change the worktree after revision `from`, and by `until`? An
/// engine that still looks at the files for the first time records it as its
/// start. What changed while a subagent was away counts too: its last command
/// may have gone on.
pub(crate) fn changed(tx: &Transaction<'_>, pin: &Pin, from: i64, until: i64) -> Result<bool> {
    let Some(n) = earliest(tx, pin, from, false, None)? else {
        return Ok(false);
    };
    let at = created(tx, &pin.key().identity().worktree_id, n)?;
    Ok(at.is_none_or(|at| at <= until as f64))
}

/// The same bounded attribution for the quiet probe and the full projection.
/// A possible writer alone proves no change and never forces a disk read.
pub(super) fn window(edits: &Value, writing: Option<(i64, Option<i64>)>, rev: i64) -> Value {
    match writing.filter(|(before, _)| *before < rev) {
        Some((before, through)) => squeal_json::array![
            edits["write"][0]
                .as_i64()
                .map_or(before, |old| old.min(before)),
            through
                .unwrap_or(rev)
                .min(rev)
                .max(edits["write"][1].as_i64().unwrap_or(0))
        ],
        None => edits["write"].clone(),
    }
}

/// The first own edit after `since`.
pub(super) fn first(
    tx: &Transaction<'_>,
    pin: &Pin,
    since: i64,
    wrote: &Value,
) -> Result<Option<i64>> {
    let Some(before) = wrote[0].as_i64() else {
        return Ok(None);
    };
    earliest(tx, pin, since.max(before), true, wrote[1].as_i64())
}

fn earliest(
    tx: &Transaction<'_>,
    pin: &Pin,
    since: i64,
    own: bool,
    through: Option<i64>,
) -> Result<Option<i64>> {
    let c = pin.key().identity();
    let reg = repos::registration(&Snapshot::borrowed(tx, StoreKind::Main), c)
        .map_err(store)?
        .ok_or(Error::InvalidQuery)?;
    let mut first = None;
    paths::range(tx, &c.worktree_id, since, |n, start, c| {
        if c["ignored"].as_bool() != Some(true)
            && !(own && (start || paths::away(&reg, n)))
            && through.is_none_or(|last| n <= last)
        {
            first.get_or_insert(n);
        }
        Ok(())
    })?;
    Ok(first)
}

impl External {
    /// A file that waits for a request or a Stop is not owed to an edit.
    pub(super) fn held(
        &self,
        s: &Snapshot<'_>,
        lanes: &LaneReads<'_, '_>,
        key: &KeyRow,
        on_request: bool,
    ) -> Result<bool> {
        let policy = &self.policy;
        if !policy.checks() {
            return Ok(false);
        }
        let name = policy.group_of(&key.test_file);
        let Some(group) = policy
            .groups()
            .iter()
            .find(|g| g.name == name && g.index.is_some())
        else {
            return Ok(false);
        };
        if group.held_until_asked() {
            return Ok(key.pending.is_none() || on_request);
        }
        if group.at != "stop" || key.pending == Some(Phase::Running) {
            return Ok(false);
        }
        let requests = lanes.requests().map_err(store)?;
        Ok(!requests.requested.contains(name)
            && requests.narrow.get(&key.id()) != key.key.as_ref()
            && !run_all(s, &self.id)?)
    }
}
