//! Notes about the configuration the engine actually uses, not another disk read.
mod inputs;
use super::*;
use crate::journal::queue::Request;
use squeal_policy::LoadedPolicy;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Notes {
    current: Option<Arc<LoadedPolicy>>,
    prepared: HashSet<String>,
    inputs: inputs::Notes,
}

impl Notes {
    pub fn tick(&mut self, owner: &Owner, engine: &WorktreeEngine) -> io::Result<()> {
        self.inputs.tick(owner, engine)?;
        let loaded = engine.status_view().policy();
        if self
            .current
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, &loaded))
        {
            return Ok(());
        }
        if self.current.as_deref() != Some(&*loaded) {
            self.policy(owner, &loaded)?;
        }
        // node-test-runners.ts: once per project name for this daemon.
        let projects = loaded.policy.get("nodeTest").unwrap().as_array().unwrap();
        for project in projects.iter().filter(|p| p.get("prepare").is_some()) {
            let name = squeal_json::to_string(&project["name"]);
            if self.prepared.insert(name.clone()) {
                let text = format!(
                    "node-test project {name} has a prepare command, so Squeal does not run its tests in the background; squeal code --base runs the prepare, then them"
                );
                let note = notes::add(&owner.id, &text, None, None, None)?;
                Request::new(note).wait(&owner.pool.writer)?;
            }
        }
        self.current = Some(loaded);
        Ok(())
    }

    fn policy(&self, owner: &Owner, loaded: &LoadedPolicy) -> io::Result<()> {
        use crate::writer;
        use squeal_policy::POLICY_FILE;
        use squeal_store::StoreKind;
        let problems = loaded
            .problems
            .iter()
            .map(|p| p.to_string_lossy())
            .collect::<Vec<_>>();
        let mut line = POLICY_FILE.to_owned();
        let start = self.current.is_none();
        if !start {
            line.push_str(" changed; policy reloaded");
        } else if problems.is_empty() {
            return Ok(());
        }
        if !problems.is_empty() {
            line.push_str(": ");
            line.push_str(&problems.join("; "));
            if loaded.unparsed {
                line.push_str("; the last settings still apply");
            } else if loaded.needs_previous() {
                line.push_str("; kept the last settings for ");
                line.push_str(&loaded.retained().join(", "));
            } else if let Some(why) = loaded.fallback() {
                line.push_str("; ");
                line.push_str(&why);
            } else {
                line.push_str("; the defaults apply in their place");
            }
        }
        if start {
            let raw = writer::snapshot(&owner.pool.scratch, StoreKind::Main, |tx| {
                notes::read(tx, &notes::key(&owner.id))
            })?;
            let rows = notes::list(raw);
            let last = rows
                .iter()
                .rev()
                .filter_map(|row| row["text"].as_str())
                .find(|text| text.starts_with(POLICY_FILE) && !inputs::hint(text));
            if last == Some(line.as_str()) {
                return Ok(());
            }
        }
        let note = notes::add(&owner.id, &line, None, None, None)?;
        Request::new(note).wait(&owner.pool.writer)
    }
}
