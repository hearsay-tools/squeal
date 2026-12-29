//! Notes about the configuration the engine actually uses, not another disk read.
use super::*;
use crate::journal::queue::Request;
use squeal_policy::LoadedPolicy;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Notes {
    current: Option<Arc<LoadedPolicy>>,
    prepared: HashSet<String>,
}

impl Notes {
    pub fn tick(&mut self, owner: &Owner, engine: &WorktreeEngine) -> io::Result<()> {
        let loaded = engine.status_view().policy();
        if self
            .current
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, &loaded))
        {
            return Ok(());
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
}
