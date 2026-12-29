//! 032-1135: keep each glob's contribution with the cached decision for a
//! git name. No second matcher pass, and losing a name loses its hits too.
use super::*;
use squeal_policy::{POLICY_FILE, facts::project_dirs};

pub(super) enum Hit {
    Rule(usize),
    Glob(usize, usize),
}

pub(super) fn hits(rules: &[Rule], name: &str) -> Box<[Hit]> {
    let units: Vec<_> = name.encode_utf16().collect();
    let mut hits = vec![];
    for (i, rule) in rules.iter().enumerate() {
        if rule.inputs.trace(&units, |g| hits.push(Hit::Glob(i, g))) {
            hits.push(Hit::Rule(i));
        }
    }
    hits.into()
}

fn under(key: &str, dir: &str) -> bool {
    key.strip_prefix(dir)
        .is_some_and(|tail| tail.starts_with('/'))
}

impl Policy<'_> {
    pub(in crate::keying) fn unmatched(&self, read: &Observation<'_>) -> Vec<String> {
        if self.rules.is_empty() {
            return vec![];
        }
        let inputs = read.policy.get("inputs").unwrap();
        let mut keys = BTreeSet::new();
        let mut dead = BTreeSet::new();
        let mut check = |i: usize, list: &Value| {
            // An unreadable or oversized ignored tree is not evidence of absence.
            if self.short[i].is_none() {
                for (glob, seen) in list
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(&self.rules[i].glob_seen)
                {
                    if !seen {
                        dead.insert(glob.as_js_str().unwrap().clone());
                    }
                }
            }
        };
        if let Some(map) = inputs.as_object() {
            let missing: Vec<_> = project_dirs(read.policy)
                .filter(|dir| !read.closures.iter().any(|c| under(&c.test_file.path, dir)))
                .collect();
            for (i, (name, list)) in map.iter().enumerate() {
                let key = name.to_string_lossy();
                if missing.iter().any(|dir| key == *dir || under(&key, dir)) {
                    continue;
                }
                if !read.closures.is_empty() && !self.rules[i].test_seen {
                    keys.insert(name);
                }
                check(i, list);
            }
        } else {
            check(0, inputs);
        }
        let keys = keys.into_iter().map(|key| format!(
            "{POLICY_FILE}: inputs key \"{key}\" matches no test file; keys and input globs match worktree-relative paths from the start, so write \"**/{key}\" for a file in any directory"
        ));
        let globs = dead.into_iter().map(|glob| {
            let why = if glob.units().next() == Some(b'!' as u16) {
                "removes no file the globs before it select"
            } else {
                "matches no file"
            };
            format!("{POLICY_FILE}: inputs glob \"{glob}\" {why}")
        });
        keys.chain(globs).collect()
    }
}
