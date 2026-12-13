//! Validate local ownership before merging observations into the next selection.
use super::*;

impl WorktreeEngine {
    /// Merge a committed observation snapshot between writes, including during a run.
    /// Retry WouldBlock after ack. Growth fences admission and requests a full pass;
    /// replay of a subset leaves even an in-progress discovery untouched.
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
        let grew = self
            .keying
            .merge_shared(&mut self.ledger, observed, globs)?;
        if grew {
            self.reconcile();
        }
        Ok(grew)
    }

    pub(super) fn learn(&mut self) -> io::Result<()> {
        let Some(f) = &mut self.flight else {
            return Ok(());
        };
        let Some(v) = &f.report else { return Ok(()) };
        if f.learned.is_some()
            || v.get("observed").is_none() && v.get("environmentObserved").is_none()
        {
            return Ok(());
        }
        if [
            "remote",
            "fileRemotes",
            "executedCore",
            "fileCores",
            "remoteRuntimeUnmade",
        ]
        .iter()
        .any(|field| v.get(field).is_some())
        {
            return Ok(());
        }
        let mut evidence = squeal_json::Object::new();
        for field in ["observed", "environmentObserved"] {
            if let Some(rows) = v.get(field) {
                let selected = f
                    .tier
                    .files
                    .iter()
                    .map(|&id| self.inventory.file(&self.ledger, id))
                    .collect::<HashSet<_>>();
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
                }
                evidence.insert(field, rows.clone());
            }
        }
        let learned = Value::Object(evidence);
        self.keying.learn(&mut self.ledger, &learned)?;
        f.learned = Some(learned);
        Ok(())
    }
}
