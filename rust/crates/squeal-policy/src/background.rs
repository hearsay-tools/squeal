//! 032-1123: a bad option must not turn a manual group into an edit group
//! or remove part of a result key. Keep the ordinary loader for CI and setup.
use crate::{ConfigFile, LoadedPolicy, checks, settle};

impl LoadedPolicy {
    pub(crate) fn background(file: &ConfigFile) -> Self {
        let mut loaded = Self::of(file);
        let ConfigFile::Object(raw) = file else {
            return loaded;
        };
        let Some(checks) = raw.get("checks") else {
            return loaded;
        };
        let Some(entries) = checks.as_array() else {
            loaded.previous.push("checks");
            return loaded;
        };
        let settled = loaded.policy.get("checks").unwrap().as_array().unwrap();
        if entries.len() == settled.len() {
            return loaded;
        }
        // Retry with only validated fields. Check inter-group constraints again.
        // If ownership is still ambiguous we cannot fall back to edit.
        for without_after in [false, true] {
            let repaired = checks::repair(entries, without_after);
            loaded.policy.insert("checks", repaired);
            settle::checks(&mut loaded.policy, &mut Vec::new());
            if loaded
                .policy
                .get("checks")
                .unwrap()
                .as_array()
                .unwrap()
                .len()
                == entries.len()
            {
                loaded.problems.push("the background keeps valid check settings; an invalid trigger or file selection is held for manual runs".into());
                return loaded;
            }
        }
        loaded.previous.push("checks");
        loaded
    }

    /// A worktree without a current policy cannot safely begin testing.
    pub fn needs_previous(&self) -> bool {
        self.unparsed || !self.previous.is_empty()
    }

    /// Use the policy of this engine, never another worktree or daemon's.
    pub fn retain_previous(&mut self, last: &Self) {
        if self.unparsed {
            self.policy.clone_from(&last.policy);
        } else {
            for key in &self.previous {
                self.policy
                    .insert(*key, last.policy.get(key).unwrap().clone());
            }
        }
    }

    /// For the note that accompanies an accepted reload.
    pub fn retained(&self) -> &[&'static str] {
        &self.previous
    }
}
