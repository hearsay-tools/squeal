use super::*;
use crate::consumers::Change;
use header::{Changes, Display, News};
use runners::Runners;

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
    /// Only the files of the message are proven. Nothing that counts others or
    /// speaks for all is said, and what is owed of that stays owed (032-584).
    pub alone: bool,
    pub files: &'a [repos::TestFileRef],
}
pub struct Delivery {
    pub changes: Changes,
    pub speaks: bool,
    pub contact: bool,
    pub held: Vec<Patch>,
    pub silent: Vec<Patch>,
    pub notice: Option<J>,
    pub lookup_only: bool,
    /// It names a runner that cannot list.
    pub(crate) runner: bool,
    counts: bool,
    slow: bool,
    groups: Vec<J>,
    commit: bool,
    /// Tests that edits reach and that no listing has named since. The engine
    /// knows them without another look, also in an answer for its files alone.
    pub(crate) open: usize,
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
            open: self.open,
            own: self.own,
            saw_edit: self.saw,
            late: self.late,
            caught_up: self.caught,
        }
    }
}
impl Delivery {
    /// Says something of files that have no news: how many are current, queued,
    /// late or done, or what a commit or a group has.
    pub(crate) fn tells_others(&self) -> bool {
        self.counts
            || self.slow
            || self.commit
            || self.caught
            || !self.groups.is_empty()
            || !self.changes.hold_lines.is_empty()
            || self.notice.is_some()
            || self.own.is_some()
            || self.saw.is_some()
            || self.late.is_some()
    }
}
impl External {
    pub fn delivery(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        status: &Status,
        fresh: Option<&Evidence>,
        display: &Display<'_>,
        (event, report): (Event, Report<'_>),
    ) -> Result<Delivery> {
        #[cfg(test)]
        DELIVERY_PROJECTIONS.set(DELIVERY_PROJECTIONS.get() + 1);
        let recorded = status
            .capture
            .as_ref()
            .map(|capture| header::RecordedHeader::decode(&capture.header).map_err(invalid))
            .transpose()?;
        let h = &status.header;
        let stop = event == Event::Stop;
        let peek = event == Event::Peek;
        let told = if peek {
            Value::Null
        } else {
            slot(tx, pin, Slot::Holds)?
        };
        // Settings that do not load have a hold, which names the reason.
        let failed = if peek || h.settings_held() {
            &Value::Null
        } else {
            &status.raw["failedRunners"]
        };
        let runners = Runners::read(failed, &told);
        let mut changes = if event.live() {
            let live = slot(tx, pin, Slot::Liveness)?;
            let mut raw = status.raw.as_object().ok_or(Error::InvalidQuery)?.clone();
            raw.insert("daemon", self.live.news.to_json());
            let mut news =
                header::Header::decode(&Value::Object(raw), fresh.is_some()).map_err(invalid)?;
            news.with_told_start(
                &live,
                self.at,
                match &self.live.news {
                    squeal_presence::DaemonView::Down(d) => d.serving,
                    _ => None,
                },
            );
            let phases = &status.raw["testFilesByPhase"];
            news.changes(
                display,
                header::Boundary {
                    stop,
                    transitions: report.transitions,
                    rest: self.live.rest,
                    prior_live: &live,
                    prior_holds: &runners.holds,
                    hold_ids: &status.hold_ids,
                    alone: report.alone,
                    queued: phases["queued"].as_i64().unwrap_or_default() as usize,
                    running: phases["running"].as_i64().unwrap_or_default() as usize,
                },
            )
            .map_err(invalid)?
        } else {
            Changes::default()
        };
        let runner = runners.untold();
        let marks = runners.join(&mut changes, display.command);
        let mut held = Vec::new();
        if let Some(v) = &changes.liveness {
            held.push(pin.patch(tx, Change::Liveness(v.clone()))?)
        }
        if let Some(v) = &changes.holds {
            held.push(pin.patch(tx, Change::Holds(v.as_array().cloned().unwrap_or_default()))?)
        }
        let mut silent = Vec::new();
        if let Some(marks) = marks {
            silent.push(pin.patch(tx, Change::Holds(marks))?)
        }
        let mut commit = false;
        if event.live()
            && !report.alone
            && let Some(id) = &status.commit
            && slot(tx, pin, Slot::Commit)?.as_js_str() != Some(id)
        {
            held.push(pin.patch(tx, Change::Commit(id.clone()))?);
            commit = true;
        }
        // The header intentionally omits the line without group texts. Still mark
        // that report told, without manufacturing a spoken change or a revision.
        if event.live() && !report.alone && status.commit.is_none() {
            let s = &Snapshot::borrowed(tx, StoreKind::Main);
            if let Some(line) = states::commit_line(s, &self.id).map_err(store)?
                && let Some(id) = commit_id(s, &self.id, &line)?
                && slot(tx, pin, Slot::Commit)?.as_js_str() != Some(&id)
            {
                silent.push(pin.patch(tx, Change::Commit(id))?);
            }
        }
        let owed = h.listed && slot(tx, pin, Slot::CountsOwed)?.as_bool() == Some(true);
        let counts = owed && !report.alone;
        let mut notes = edits::Read {
            tx,
            pin,
            ext: self,
            status,
            event,
            shown: !stop && !owed && h.listed,
            report: &report,
            command: display.command,
        }
        .notes(fresh.filter(|_| !report.alone))?;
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
                None if report.alone => None,
                None => {
                    let mark = h.slow_mark();
                    slow = mark.is_some()
                        && slot(tx, pin, Slot::SlowTier)?.as_str() != mark.as_deref();
                    groups = changed(h, &slot(tx, pin, Slot::Groups)?);
                    mark
                }
            };
            // Read beside an engine that did not answer, they are no news.
            let marks = stop && !report.alone;
            if slow || marks {
                held.push(match slow_mark {
                    Some(v) => pin.patch(tx, Change::SlowTier(v.into()))?,
                    None => pin.read(tx, Slot::SlowTier)?.clear(),
                });
            }
            if !groups.is_empty() || marks {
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
            changes,
            speaks,
            contact: event != Event::Idle,
            runner,
            held,
            silent,
            lookup_only: self.policy.baseline_on_start() == "lookup-only",
            counts,
            slow,
            groups,
            commit,
            notice: notes.late.line,
            open: fresh.map_or(0, |e| e.reached),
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
