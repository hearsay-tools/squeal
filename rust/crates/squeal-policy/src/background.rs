//! 032-1123: a bad option must not turn a manual group into an edit group
//! or remove part of a result key. Keep the ordinary loader for CI and setup.
use crate::{ConfigFile, LoadedPolicy, POLICY_FILE, checks::repair, settle, user};
use squeal_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Safety {
    cold: Option<String>,
    groups: Option<String>,
    repaired: bool,
    selectors: std::collections::BTreeSet<String>,
}

fn line(text: &str, at: usize) -> usize {
    1 + text.as_bytes()[..at]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

impl LoadedPolicy {
    pub(crate) fn background(file: &ConfigFile, bytes: &[u8]) -> Self {
        let mut loaded = Self::load(file, true);
        if loaded.problems.is_empty() {
            return loaded;
        }
        let text = String::from_utf8_lossy(bytes);
        if let ConfigFile::Object(raw) = file
            && let Some(entries) = raw.get("checks")
        {
            let n = loaded
                .policy
                .get("checks")
                .unwrap()
                .as_array()
                .unwrap()
                .len();
            if entries.as_array().is_none_or(|a| a.len() != n) {
                match entries.as_array().and_then(|a| loaded.repair(a)) {
                    None => loaded.previous.push("checks"),
                    Some(held) => {
                        loaded.safety.repaired = true;
                        if let Some((i, field, _)) = held.first() {
                            let at = user::setting(&text, "checks", Some((*i, field)));
                            let names = held
                                .iter()
                                .map(|(_, _, name)| name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ");
                            let action = if loaded.safety.selectors.is_empty() {
                                "held for manual runs"
                            } else {
                                "keeps its last settings if available; otherwise files outside explicit groups are held for manual runs"
                            };
                            loaded.safety.groups = Some(format!(
                                "{POLICY_FILE}:{}: {names} {action}; correct checks[{i}].{field}",
                                line(&text, at)
                            ));
                        }
                    }
                }
            }
        }
        if loaded.unparsed {
            let at = match squeal_json::parse(&text) {
                Err(error) => error.offset,
                Ok(_) => text.len() - text.trim_start().len(),
            };
            loaded.safety.cold = Some(format!("line {}: correct the JSON object", line(&text, at)));
        } else if let Some(key) = loaded.previous.first() {
            let at = user::setting(&text, key, None);
            loaded.safety.cold = Some(format!(
                "line {}: correct {} before testing",
                line(&text, at),
                loaded.previous.join(", ")
            ));
        }
        loaded
    }

    fn repair(&mut self, entries: &[Value]) -> Option<Vec<repair::Held>> {
        let (groups, held) = repair::groups(entries)?;
        let mut candidate = self.policy.clone();
        candidate.insert("checks", groups.clone());
        settle::checks(&mut candidate, &mut vec![], false);
        let kept = candidate.get("checks")?.as_array()?;
        if kept.len() != entries.len() {
            // Retry without the rejected groups' invalid dependencies. Do not
            // erase other groups' ordering, or let a missing project through.
            let groups: Vec<Value> = groups
                .into_iter()
                .map(|g| {
                    if kept.iter().any(|k| k["name"] == g["name"]) {
                        return g;
                    }
                    Value::Object(
                        g.as_object()
                            .unwrap()
                            .iter()
                            .filter(|(k, _)| **k != "after")
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect(),
                    )
                })
                .collect();
            candidate.insert("checks", groups);
            settle::checks(&mut candidate, &mut vec![], false);
            if candidate.get("checks")?.as_array()?.len() != entries.len() {
                return None;
            }
        }
        // First match wins. A cold fallback follows every explicit group.
        for (_, field, name) in &held {
            if *field == "tests" {
                self.safety.selectors.insert(name.clone());
            }
        }
        if !self.safety.selectors.is_empty() {
            let mut list = candidate.get("checks")?.as_array()?.clone();
            let missing = &self.safety.selectors;
            list.sort_by_key(|g| missing.contains(g["name"].as_str().unwrap_or("")));
            candidate.insert("checks", list);
        }
        self.policy = candidate;
        Some(held)
    }

    /// Only the first policy has no prior settings to use instead.
    pub fn cold_reason(&self) -> Option<&str> {
        self.safety.cold.as_deref()
    }
    /// A check group whose trigger or selection is uncertain, not a global hold.
    pub fn held_groups(&self) -> Option<&str> {
        self.safety.groups.as_deref()
    }
    /// What a disk-only read can say without guessing whether an engine exists.
    pub fn fallback(&self) -> Option<String> {
        let mut lines = vec![];
        if let Some(why) = self.cold_reason() {
            let keys = if self.unparsed {
                "the last settings".to_owned()
            } else {
                format!("the last settings for {}", self.previous.join(", "))
            };
            lines.push(format!(
                "{why}; background testing keeps {keys} or waits if none"
            ));
        }
        if let Some(why) = self.held_groups() {
            lines.push(why.to_owned());
        } else if self.safety.repaired {
            lines.push("background testing keeps the valid group settings".to_owned());
        }
        (!lines.is_empty()).then(|| lines.join("; "))
    }

    /// A worktree without a current policy cannot safely begin testing.
    pub fn needs_previous(&self) -> bool {
        self.unparsed || !self.previous.is_empty()
    }

    /// Use the policy of this engine, never another worktree or daemon's.
    pub fn retain_previous(&mut self, last: &Self) {
        if self.unparsed || self.previous.contains(&"checks") {
            // Do not announce a group recovery until its policy actually changes.
            self.safety.groups.clone_from(&last.safety.groups);
            self.safety.selectors.clone_from(&last.safety.selectors);
        } else if !self.safety.selectors.is_empty() {
            let checks = self.policy.get("checks").unwrap().as_array().unwrap();
            let mut groups = checks.clone();
            let prior = last.policy.get("checks").unwrap().as_array().unwrap();
            for (index, group) in prior.iter().enumerate() {
                let name = group["name"].as_str().unwrap_or("");
                if last.safety.selectors.contains(name) || !self.safety.selectors.contains(name) {
                    continue;
                }
                if checks.iter().any(|g| {
                    g["name"] == name
                        && g["runner"] == group["runner"]
                        && g.get("project") == group.get("project")
                }) {
                    self.safety.selectors.remove(name);
                    groups.retain(|g| g["name"] != name);
                    groups.insert(index.min(groups.len()), group.clone());
                }
            }
            self.policy.insert("checks", groups);
        }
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
