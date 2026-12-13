use super::*;
use crate::{consumers::Change, scratch::Scratch, writer::snapshot};
use squeal_presence::DaemonView;
use squeal_text::daemon::Daemon;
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
        fresh: Option<&Fresh<'_>>,
        existing: Option<&Existing>,
        command: &J,
        showing: bool,
    ) -> Result<(header::Warning, Option<Patch>)> {
        let status = self.status(tx, pin, fresh)?;
        let unavailable = self
            .live
            .edit_down
            .as_ref()
            .map(|d| {
                let json = DaemonView::Down(d.clone()).to_json();
                match Daemon::decode(&json, "edit").map_err(invalid)? {
                    Daemon::Down(d) => Ok(d),
                    _ => Err(Error::InvalidQuery),
                }
            })
            .transpose()?;
        let mut told: Vec<J> = slot(tx, pin, Slot::Uncovered)?
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_js_str().cloned())
            .collect();
        let prior = told.len();
        let mut paths = &[][..];
        let mut closures = Vec::new();
        if let (None, Some(f), Some(e)) = (&unavailable, fresh, existing)
            && status.header.listed
            && !status.header.pending
            && f.refined
            && self.live.scanned
        {
            if &e.pin != pin
                || e.revision != status.revision
                || paths::changed(tx, pin)? != e.changed
            {
                return Err(Error::InvalidQuery);
            }
            paths = &e.paths;
            for file in f.files {
                // Every listed file covers itself. A missing key is not a trusted closure.
                closures.push(file.key.and(file.closure));
                told.push(J::from(&file.file.path));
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
