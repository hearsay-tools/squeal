//! 032-1160: preserve stable's remote boundary for ignored guest build
//! modules that only the later Vite computed-import walk could see. This
//! is not a proof of their contents. Remember the omission with the run.
use super::*;
use crate::tree_wire::inside_root;
use std::{collections::HashSet, io};

fn named(row: &Value, field: &str, path: &Value) -> bool {
    list(&row[field]).contains(path)
}

/// Absence of the marker (including an older host) never qualifies. A
/// separate reader or a statically expected input vetoes the exception.
fn only(reply: &Value, sent: &Object, path: &Value) -> bool {
    let Some(name) = path.as_str() else {
        return false;
    };
    if !inside_root(name)
        || name.split('/').any(|p| p == "node_modules")
        || sent.get(name).is_some()
        || reply["proof"].get(name).and_then(Value::as_str).is_none()
        || ["environmentObserved", "loaded"]
            .iter()
            .any(|&k| list(&reply[k]).iter().any(|r| named(r, "paths", path)))
    {
        return false;
    }
    let mut found = false;
    for row in list(&reply["observed"]) {
        if ["direct", "rewritten", "absent"]
            .iter()
            .any(|k| named(row, k, path))
        {
            return false;
        }
        if named(row, "paths", path) {
            if !named(row, "modules", path) || !named(row, "computedOnly", path) {
                return false;
            }
            found = true;
        }
    }
    found
}

impl Lane {
    pub(super) fn omit_computed(&self, reply: &mut Value, sent: &Object) {
        if self.o.runner != "vitest" || reply.get("refused").is_some() {
            return;
        }
        let mut input = vec![];
        for path in list(&reply["unsynced"]) {
            if !only(reply, sent, path) {
                continue;
            }
            let name = path.as_str().unwrap();
            // No host file, even one ignored by Git. An unreadable file,
            // directory, or link is not evidence of absence.
            if self
                .o
                .env
                .root()
                .join(name)
                .symlink_metadata()
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                input.extend_from_slice(b"./");
                input.extend_from_slice(name.as_bytes());
                input.push(0);
            }
        }
        if input.is_empty() {
            return;
        }
        let env = &self.o.env;
        let vars = env.vars().clone().into_iter().collect::<Vec<_>>();
        let tree = squeal_wire::tree::Tree {
            root: env.root(),
            temp_dir: env.temp(),
            git: env.git(),
            env: &vars,
            timeout: Duration::from_secs(10),
        };
        let raw = match tree.ignored_reads(&input) {
            Ok(raw) => raw,
            Err(e) => {
                (self.o.log)(&format!("remote proof: cannot verify ignored imports: {e}"));
                return;
            }
        };
        let ignored = raw
            .split(|&b| b == 0)
            .filter_map(|s| s.strip_prefix(b"./"))
            .collect::<HashSet<_>>();
        if ignored.is_empty() {
            return;
        }
        let keep = |p: &Value| p.as_str().is_none_or(|s| !ignored.contains(s.as_bytes()));
        let mut rows = list(&reply["observed"]).to_vec();
        for row in &mut rows {
            if list(&row["paths"]).iter().all(keep) {
                continue;
            }
            for k in ["paths", "modules", "computedOnly"] {
                let kept = list(&row[k])
                    .iter()
                    .filter(|p| keep(p))
                    .cloned()
                    .collect::<Vec<_>>();
                set(row, k, kept);
            }
            set(row, "ignoredComputed", true);
        }
        set(reply, "observed", rows);
    }
}
