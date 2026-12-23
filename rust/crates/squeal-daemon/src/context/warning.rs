use super::*;
use crate::{consumers::Change, scratch::Scratch, writer::snapshot};
use squeal_text::daemon;
use std::{io, path::Path, time::Instant};

#[derive(PartialEq)]
pub struct Existing {
    pin: Pin,
    revision: i64,
    changed: paths::Changed,
    paths: Vec<J>,
}

impl External {
    /// Capture the input set in SQL. Release the snapshot before touching files.
    pub fn existing(&self, scratch: &Scratch, pin: &Pin, end: Instant) -> io::Result<Existing> {
        external::deadline(end)?;
        let root = Path::new(&self.root);
        scratch.validate_root(root)?;
        let (revision, changed) = snapshot(scratch, StoreKind::Main, |tx| {
            if pin.key().identity().worktree_id != self.id || !pin.current(tx)? {
                return Err(Error::InvalidQuery);
            }
            let s = &Snapshot::borrowed(tx, StoreKind::Main);
            let latest = repos::latest_revision(s, &self.id).map_err(store)?;
            Ok((latest.map_or(0, |r| r.number), paths::changed(tx, pin)?))
        })?;
        if changed.seen.len() > 2048 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut paths = Vec::new();
        for p in &changed.seen {
            external::deadline(end)?;
            if p.contains('\0') || p.split('/').any(|part| matches!(part, "" | "." | "..")) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            match root.join(p).canonicalize() {
                Ok(path) if path.starts_with(root) => paths.push(J::from(p)),
                Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        external::deadline(end)?;
        Ok(Existing {
            pin: pin.clone(),
            revision,
            changed,
            paths,
        })
    }

    /// Only call for an edit. `showing` means a header actually accompanies this line.
    pub fn warning(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        status: &Status,
        edit: Option<(&Existing, &[Option<Vec<J>>])>,
        command: &J,
        showing: bool,
    ) -> Result<(header::Warning, Option<Patch>)> {
        // An engine that has not reported yet looks down, but it runs (032-545).
        let missing = self.live.edit_down.as_ref().filter(|_| !self.unanswered);
        let unavailable = missing.map(down).transpose()?;
        let mut told: Vec<J> = slot(tx, pin, Slot::Uncovered)?
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_js_str().cloned())
            .collect();
        let prior = told.len();
        let mut paths = &[][..];
        let mut closures = Vec::new();
        if let (None, Some((e, paths_by_file))) = (&unavailable, edit)
            && status.header.listed
            && !status.header.pending
            && self.live.scanned
        {
            if paths_by_file.len() != status.keys.len()
                || &e.pin != pin
                || e.revision != status.revision
                || paths::changed(tx, pin)? != e.changed
            {
                return Err(Error::InvalidQuery);
            }
            paths = &e.paths;
            for (file, closure) in status.keys.iter().zip(paths_by_file) {
                // Every listed file covers itself. A missing key is not a trusted closure.
                closures.push(file.key.as_ref().and(closure.as_deref()));
                told.push(J::from(&file.test_file.path));
            }
        }
        let coverage = header::Coverage {
            enabled: self
                .loaded
                .policy
                .get("delivery")
                .is_some_and(|p| p["uncoveredEdits"].as_bool() == Some(true)),
            fresh_complete_listing: !closures.is_empty(),
            changed_existing: paths,
            already_told: &told,
            closures: &closures,
        };
        let warning = header::warning(
            true,
            unavailable.as_ref(),
            showing && status.header.restarts(),
            command,
            &coverage,
        )
        .map_err(invalid)?;
        let patch = if warning.append_uncovered.is_empty() {
            None
        } else {
            told.truncate(prior);
            told.extend_from_slice(&warning.append_uncovered);
            Some(pin.patch(tx, Change::Uncovered(told))?)
        };
        Ok((warning, patch))
    }
}

// The paid edit can observe a different down daemon from the header.
fn down(d: &squeal_presence::Down) -> Result<daemon::Down> {
    let mut runs = Vec::new();
    for r in d.died.iter().flatten() {
        let test_files = r
            .test_files
            .as_array()
            .ok_or(Error::InvalidQuery)?
            .iter()
            .map(|v| squeal_text::views::TestFileRef::decode(v, "edit").map_err(invalid))
            .collect::<Result<_>>()?;
        runs.push(daemon::InFlightRun {
            id: r.id.as_str().into(),
            revision: r.revision as f64,
            test_files,
        });
    }
    Ok(daemon::Down {
        since: d.since.map(|n| n as f64),
        stopping: d.stopping.as_ref().map(|s| daemon::Stopping {
            from: s.from.clone(),
            since: s.since,
            to: s.to.as_ref().map(|(to, _)| to.clone()),
            overdue: s.overdue,
        }),
        starting_since: d.starting.map(|s| s.since),
        start_mark: d.starting.map(|s| match s.mark {
            squeal_presence::StartMark::Start => daemon::StartMark::Start,
            squeal_presence::StartMark::Spawn => daemon::StartMark::Spawn,
        }),
        start_slow: d.start_slow,
        start_stopped: d.start_stopped,
        resting: false,
        stopped: d.stopped,
        until_start: d.stopped && d.until_start,
        died: d.died.as_ref().map(|_| daemon::Death { runs }),
        heartbeat_late: d.heartbeat_late,
    })
}
