//! A listed test selects itself. Only a source needs the engine's readers.
use super::*;
use squeal_policy::InputMatcher;
use squeal_store::{ReadOptions, StoreKind, read_with};
use std::collections::{HashMap, HashSet};

/// Between two questions about one source.
const AGAIN: Duration = Duration::from_millis(20);

impl Store {
    /// A snapshot spends one shared 750 ms budget. Skip an engine turn for
    /// each listed test, probing the key index by project instead of scanning
    /// the listing. Without a hint ask as usual. If a test disappears before
    /// `select` reads the real listing, it becomes an unanswered source there.
    fn listed_hint(&self) -> HashSet<&str> {
        let once = ReadOptions {
            retry: Duration::ZERO,
            busy_timeout: Duration::ZERO,
        };
        read_with(&self.paths.store, StoreKind::Main, once, |db| {
            let mut query = db
                .connection()
                .prepare(
                    "SELECT 1 FROM worktree_environment_hashes e
                     CROSS JOIN test_file_keys k USING (worktree_id, project)
                     WHERE e.worktree_id=? AND k.path=? LIMIT 1",
                )
                .map_err(|e| db.error(e))?;
            let mut listed = HashSet::new();
            for (path, dir) in &self.names {
                if !dir && query.exists((&self.id, path)).map_err(|e| db.error(e))? {
                    listed.insert(path.as_str());
                }
            }
            Ok(listed)
        })
        .unwrap_or_default()
    }

    // Pin each live source query to the same revision. The checkpoint's tests
    // are paths, not project/path pairs, so prefer the exact stored pairs.
    pub fn live_readers(
        &self,
        live: &Live,
        obs: &Value,
        end: Instant,
        snapshot: bool,
    ) -> HashMap<String, Value> {
        let mut readers = HashMap::new();
        // Before the inventory is ready a checkpoint can return an empty
        // list and a zero total without having selected any readers.
        if !yes(&obs["ready"])
            || yes(&obs["quiet"])
            || yes(&obs["conflict"])
            || self.names.iter().all(|(_, dir)| *dir)
            || Instant::now() >= end
        {
            return readers;
        }
        let listed = if snapshot {
            self.listed_hint()
        } else {
            HashSet::new()
        };
        for (p, dir) in &self.names {
            if *dir
                || listed.contains(p.as_str())
                || readers.contains_key(p)
                || Instant::now() >= end
            {
                continue;
            }
            let q = Checkpoint {
                files: [p.clone()].into(),
                selection: true,
                ..Default::default()
            };
            loop {
                let answer = live.checkpoint(q.clone(), end).unwrap_or(Value::Null);
                if answer["revision"] == obs["revision"]
                    && let Some(tests) = answer["tests"].as_array()
                    && answer["total"].as_i64() == Some(tests.len() as i64)
                {
                    readers.insert(p.clone(), answer);
                    break;
                }
                // A listing that began since `obs` is over soon, and this look
                // is the only one (032-1264).
                if !snapshot
                    || answer["revision"] != obs["revision"]
                    || Instant::now() + AGAIN >= end
                {
                    break;
                }
                std::thread::sleep(AGAIN);
            }
        }
        readers
    }
}

/// A sibling can own the shared closure, and an import walk need not
/// include declared inputs. Match only the missing source, not the tree.
/// Each rule's negations apply only inside that rule. A list applies to all.
pub(super) fn declared(inputs: &Value, path: &str) -> impl Fn(&str) -> bool {
    let includes = |globs: &Value| {
        InputMatcher::new(list(globs).iter().filter_map(Value::as_js_str))
            .is_ok_and(|m| m.matches(path))
    };
    let all = inputs.as_object().is_none() && includes(inputs);
    let tests = inputs.as_object().and_then(|map| {
        let mut names = map
            .iter()
            .filter_map(|(test, globs)| includes(globs).then_some(test))
            .peekable();
        names.peek()?;
        InputMatcher::new(names).ok()
    });
    move |test| all || tests.as_ref().is_some_and(|m| m.matches(test))
}
