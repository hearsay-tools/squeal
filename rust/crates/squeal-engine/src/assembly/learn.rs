//! Validate local ownership before merging observations into the next selection.
use super::*;
use crate::listing::Scratch;

/// The row as evidence of inputs: without the paths that are the run's own.
fn without(row: &Value, scratch: &Scratch) -> Value {
    let own = TestFileRef::from_json(&row["testFile"]).and_then(|f| scratch.files.get(&f));
    let (Some(own), Some(fields)) = (own, row.as_object()) else {
        return row.clone();
    };
    let kept = |v: &&Value| v.as_str().is_none_or(|p| !own.contains_key(p));
    let fields = fields.iter().map(|(name, v)| {
        let v = match v.as_array() {
            Some(paths) => Value::from(paths.iter().filter(kept).cloned().collect::<Vec<_>>()),
            None => v.clone(),
        };
        (name, v)
    });
    Value::Object(fields.collect())
}

impl WorktreeEngine {
    /// Capture additions to `observed.<project>` even when no run report is pending.
    pub fn inventory_expansions(&self) -> io::Result<Vec<(TestFileRef, Vec<String>)>> {
        if self.publishing.is_none() {
            return Err(io::Error::other("no pending inventory"));
        }
        self.keying.listing_delta(&self.ledger)
    }

    /// Merge a committed observation snapshot between writes, including during a run.
    /// Retry WouldBlock after ack. Returns true when growth fences admission and
    /// requests a full pass. Other projects are retained for future selections.
    pub fn merge_shared(
        &mut self,
        observed: Option<&Value>,
        globs: &[GlobListings],
    ) -> io::Result<bool> {
        if self.pending().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "pending engine write",
            ));
        }
        // The published index owns the selection, even while a replacement
        // config is loading. Its successor reads the full union before publish.
        let published = self.inventory.index.as_ref();
        let cold = match self.state {
            State::Discover | State::Fence | State::Key if published.is_none() => {
                self.scan.projects(&self.config)
            }
            _ => None,
        };
        let selected = |name: &str| match published {
            Some(index) => index.projects.contains_key(name),
            None => cold.as_ref().is_none_or(|projects| projects.contains(name)),
        };
        let invalidate = self
            .keying
            .merge_shared(&mut self.ledger, selected, observed, globs)?;
        if invalidate {
            self.note_withdrawal()?;
            self.reconcile();
        }
        Ok(invalidate)
    }

    pub(super) fn learn(&mut self) -> io::Result<()> {
        let Some(f) = self.flight.as_mut().filter(|f| !f.active()) else {
            return Ok(());
        };
        let Some(v) = &f.report else { return Ok(()) };
        if f.learned.is_some()
            || v.get("observed").is_none() && v.get("environmentObserved").is_none()
        {
            return Ok(());
        }
        let route = match &f.remote {
            Some(remote) => v["remote"] == remote.as_str(),
            None => v.get("remote").is_none(),
        };
        if !f.routed
            && (!route
                || [
                    "fileRemotes",
                    "executedCore",
                    "fileCores",
                    "remoteRuntimeUnmade",
                ]
                .iter()
                .any(|field| v.get(field).is_some()))
        {
            return Ok(());
        }
        // Not learned as an input, and no question to the key if it is gone when
        // the run is judged. A git or disk error proves nothing, so every path
        // stays an input and refuses the run.
        let scratch = match (&f.launch, v["observed"].as_array()) {
            (Some(launch), Some(rows)) => self
                .listing
                .scratch(&self.ledger, launch, rows)
                .unwrap_or_default(),
            _ => Scratch::default(),
        };
        if let Some(launch) = self.sibling.as_mut().and_then(|f| f.launch.as_mut()) {
            launch.share(&scratch);
        }
        let mut evidence = squeal_json::Object::new();
        for field in ["observed", "environmentObserved"] {
            if let Some(rows) = v.get(field) {
                let selected = &f.files;
                let mut kept = vec![];
                for row in rows
                    .as_array()
                    .ok_or_else(|| io::Error::other("bad runtime observations"))?
                {
                    let valid = if field == "observed" {
                        TestFileRef::from_json(&row["testFile"])
                            .is_some_and(|file| selected.contains(&file))
                    } else {
                        selected
                            .iter()
                            .any(|file| Some(file.project.as_str()) == row["project"].as_str())
                    };
                    if !valid {
                        return Err(io::Error::other("runtime observation outside selection"));
                    }
                    kept.push(without(row, &scratch));
                }
                evidence.insert(field, kept);
            }
        }
        let learned = Value::Object(evidence);
        // Merge with the same monotone sets as a peer update. Unlike loading
        // a seed, a repeated observation must not expire the published index.
        let startup = self.keying.startup_inputs();
        let grew = self
            .keying
            .merge_shared(&mut self.ledger, |_| true, Some(&learned), &[])?;
        if self.keying.startup_inputs() != startup {
            self.stands = None; // an input of every file, not only of this run's
        }
        f.learned = Some(learned);
        self.outcomes.own_scratch(f.sequence, scratch);
        if grew && self.state == State::Ready {
            self.regrow();
        }
        Ok(())
    }
}
