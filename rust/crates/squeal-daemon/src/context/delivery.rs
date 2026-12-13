use super::*;
use crate::consumers::Change;
use header::{Changes, Display, News};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Tool,
    Prompt,
    Stop,
    Idle,
    Peek,
}
impl Event {
    fn live(self) -> bool {
        matches!(self, Self::Tool | Self::Prompt | Self::Stop)
    }
}
/// Already admitted by the test and side-surface owners. Files are test entry paths.
#[derive(Default)]
pub struct Report<'a> {
    pub transitions: bool,
    pub failed: bool,
    pub side: bool,
    pub files: &'a [repos::TestFileRef],
}
pub struct Delivery {
    pub status: Status,
    pub changes: Changes,
    pub speaks: bool,
    pub contact: bool,
    pub held: Vec<Patch>,
    pub silent: Vec<Patch>,
    pub notice: Option<J>,
    pub lookup_only: bool,
    counts: bool,
    slow: bool,
    groups: Vec<J>,
    commit: bool,
    own: Option<header::Own>,
    saw: Option<usize>,
    late: Option<header::LateKind>,
    caught: bool,
}
impl Delivery {
    pub fn news(&self) -> News<'_> {
        News {
            counts_owed: self.counts,
            slow_changed: self.slow,
            groups_changed: &self.groups,
            commit_changed: self.commit,
            own: self.own,
            saw_edit: self.saw,
            late: self.late,
            caught_up: self.caught,
        }
    }
}
impl External {
    pub fn delivery(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        fresh: Option<&Fresh<'_>>,
        display: &Display<'_>,
        event: Event,
        report: Report<'_>,
    ) -> Result<Delivery> {
        let status = self.status(tx, pin, fresh)?;
        self.plan(tx, pin, fresh, display, (event, report), (status, None))
    }

    /// Only after 143 verified every stored match in this Main snapshot. Use
    /// the dual projection for the original lanes, never a live proof or seed.
    pub(crate) fn recorded_stop_delivery(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        display: &Display<'_>,
        report: Report<'_>,
    ) -> Result<Delivery> {
        let since = slot(tx, pin, Slot::Revision)?.as_i64();
        let mut status = self.project(tx, pin.key(), since, Basis::Registration)?;
        status
            .header
            .with_told_start(&slot(tx, pin, Slot::Liveness)?, self.at);
        let capture = status.capture.take().ok_or(Error::InvalidQuery)?;
        let recorded = header::RecordedHeader::decode(&capture.header).map_err(invalid)?;
        self.plan(
            tx,
            pin,
            None,
            display,
            (Event::Stop, report),
            (status, Some(recorded)),
        )
    }

    fn plan(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        fresh: Option<&Fresh<'_>>,
        display: &Display<'_>,
        (event, report): (Event, Report<'_>),
        (status, recorded): (Status, Option<header::RecordedHeader>),
    ) -> Result<Delivery> {
        let h = &status.header;
        let stop = event == Event::Stop;
        let changes = if event.live() {
            let live = slot(tx, pin, Slot::Liveness)?;
            let mut raw = status.raw.as_object().ok_or(Error::InvalidQuery)?.clone();
            raw.insert("daemon", self.live.news.to_json());
            let mut news =
                header::Header::decode(&Value::Object(raw), fresh.is_some()).map_err(invalid)?;
            news.with_told_start(&live, self.at);
            let phases = &status.raw["testFilesByPhase"];
            news.changes(
                display,
                header::Boundary {
                    stop,
                    transitions: report.transitions,
                    rest: self.live.rest,
                    prior_live: &live,
                    prior_holds: &slot(tx, pin, Slot::Holds)?,
                    hold_ids: &status.hold_ids,
                    queued: phases["queued"].as_i64().unwrap_or_default() as usize,
                    running: phases["running"].as_i64().unwrap_or_default() as usize,
                },
            )
            .map_err(invalid)?
        } else {
            Changes::default()
        };
        let mut held = Vec::new();
        if let Some(v) = &changes.liveness {
            held.push(pin.patch(tx, Change::Liveness(v.clone()))?)
        }
        if let Some(v) = &changes.holds {
            held.push(pin.patch(tx, Change::Holds(v.as_array().cloned().unwrap_or_default()))?)
        }
        let mut silent = Vec::new();
        let mut commit = false;
        if event.live()
            && let Some(id) = &status.commit
            && slot(tx, pin, Slot::Commit)?.as_js_str() != Some(id)
        {
            held.push(pin.patch(tx, Change::Commit(id.clone()))?);
            commit = true;
        }
        // The header intentionally omits the line without group texts. Still mark
        // that report told, without manufacturing a spoken change or a revision.
        if event.live() && status.commit.is_none() {
            let s = &Snapshot::borrowed(tx, StoreKind::Main);
            if let Some(line) = states::commit_line(s, &self.id).map_err(store)?
                && let Some(id) = commit_id(s, &self.id, &line)?
                && slot(tx, pin, Slot::Commit)?.as_js_str() != Some(&id)
            {
                silent.push(pin.patch(tx, Change::Commit(id))?);
            }
        }
        let counts = h.listed && slot(tx, pin, Slot::CountsOwed)?.as_bool() == Some(true);
        let mut notes = edits::Read {
            tx,
            pin,
            ext: self,
            status: &status,
            event,
            shown: !stop && !counts && h.listed,
            report: &report,
            command: display.command,
        }
        .notes(fresh)?;
        let speaks = report.transitions
            || report.failed
            || report.side
            || !held.is_empty()
            || notes.late.line.is_some()
            || (event.live() && !stop && notes.saw.is_some());
        let mut slow = false;
        let mut groups = vec![];
        if speaks {
            held.append(&mut silent);
            held.push(pin.patch(tx, Change::Revision(status.revision))?);
            if counts {
                held.push(pin.read(tx, Slot::CountsOwed)?.clear())
            }
            // Recorded Stop discloses every lane in its own tail. Do not
            // announce a changed tier from the demoted context header.
            let slow_mark = match &recorded {
                Some(r) => r.slow_mark(),
                None => {
                    let mark = h.slow_mark();
                    slow = mark.is_some()
                        && slot(tx, pin, Slot::SlowTier)?.as_str() != mark.as_deref();
                    groups = changed(h, &slot(tx, pin, Slot::Groups)?);
                    mark
                }
            };
            if slow || stop {
                held.push(match slow_mark {
                    Some(v) => pin.patch(tx, Change::SlowTier(v.into()))?,
                    None => pin.read(tx, Slot::SlowTier)?.clear(),
                });
            }
            if !groups.is_empty() || stop {
                let mark = recorded.map_or_else(|| h.group_mark(), |r| r.group_mark());
                held.push(match mark {
                    Some(v) => pin.patch(tx, Change::Groups(v.into()))?,
                    None => pin.read(tx, Slot::Groups)?.clear(),
                });
            }
            held.append(&mut notes.patches);
        } else if event == Event::Tool && notes.late.mark.is_some() {
            silent.append(&mut notes.patches)
        }
        Ok(Delivery {
            status,
            changes,
            speaks,
            contact: event != Event::Idle,
            held,
            silent,
            lookup_only: self.policy.baseline_on_start() == "lookup-only",
            counts,
            slow,
            groups,
            commit,
            notice: notes.late.line,
            own: notes.own,
            saw: notes.saw,
            late: notes.late.late,
            caught: notes.late.caught_up,
        })
    }
}

fn changed(h: &header::Header, prior: &Value) -> Vec<J> {
    let prior = prior
        .as_str()
        .and_then(|s| parse(s).ok())
        .unwrap_or(Value::Null);
    let mut names = vec![];
    for g in h.tiers.group_tiers.iter().flatten() {
        let kind = header::group_kind(&g.lane, g.requested);
        if !prior
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|r| r[0].as_js_str() == Some(&g.name))
            .is_some_and(|r| r[1] == kind)
        {
            names.push(g.name.clone())
        }
    }
    names
}
