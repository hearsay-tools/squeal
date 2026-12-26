//! 032-1010: a caller inside a test has what that test's run added to its
//! environment. Those values name folders that go away with that run, while the
//! daemon started here lives on: each later host would load a recorder that has
//! nowhere to write, and exits.
use super::*;
use squeal_ci::record::own_node_options;

/// What a run of Squeal sets, and `node --test`.
const ADDED: &[&str] = &[
    "NODE_TEST_CONTEXT",
    "SQUEAL_OBSERVE",
    "SQUEAL_RUN_GROUP",
    "SQUEAL_NODE_TEST_GRAPH",
    "SQUEAL_NODE_TEST_STARTED",
    "SQUEAL_NODE_TEST_COVERAGE",
    "SQUEAL_NODE_TEST_CHILDREN",
    "SQUEAL_JEST_EVENTS",
    "SQUEAL_JEST_RUNTIME",
    "SQUEAL_JEST_COVERAGE_DIR",
    "SQUEAL_PYTEST_ROOT",
    "SQUEAL_PYTEST_EVENTS",
    "SQUEAL_PYTEST_FILE",
    "SQUEAL_PYTEST_CHECKS",
    "SQUEAL_SLOT",
    "SQUEAL_WORKTREE_SLOT",
];

/// What the runners themselves say to a test. `NODE_ENV` and `TEST` stay: they
/// can be the user's.
const RUNNERS: &[&str] = &[
    "VITEST",
    "VITEST_MODE",
    "VITEST_POOL_ID",
    "VITEST_WORKER_ID",
    "JEST_WORKER_ID",
    "PYTEST_CURRENT_TEST",
    "PYTEST_VERSION",
];

/// Leaves what the user set, also in a variable that the run added to.
pub(super) fn leave(vars: &mut BTreeMap<OsString, OsString>) {
    coverage(vars);
    if vars.contains_key(OsStr::new("SQUEAL_PYTEST_ROOT")) {
        python(vars);
    }
    let mut inside = vars.contains_key(OsStr::new(squeal_wire::leftovers::VARIABLE));
    for key in ADDED {
        inside |= vars.remove(OsStr::new(key)).is_some();
    }
    // Outside a run of Squeal they are the caller's.
    if inside {
        for key in RUNNERS {
            vars.remove(OsStr::new(key));
        }
    }
    let node = OsStr::new("NODE_OPTIONS");
    if let Some(options) = vars.get(node).and_then(|v| v.to_str()) {
        match own_node_options(options) {
            Some(own) => vars.insert(node.into(), own.into()),
            None => vars.remove(node),
        };
    }
}

/// The recorder leaves the folder for the processes that a test starts, without
/// the variable that says whose it is (`recorder.cjs`).
fn coverage(vars: &mut BTreeMap<OsString, OsString>) {
    let key = OsStr::new("NODE_V8_COVERAGE");
    let Some(dir) = vars.get(key) else { return };
    let mut parts = Path::new(dir).iter().rev().map(|s| s.to_string_lossy());
    let children = parts.next().is_some_and(|s| s == "children")
        && parts.next().is_some_and(|s| s.starts_with("cov-"))
        && parts
            .next()
            .is_some_and(|s| s.starts_with("squeal-coverage-"));
    if children || vars.get(OsStr::new("SQUEAL_NODE_TEST_COVERAGE")) == Some(dir) {
        vars.remove(key);
    }
}

/// The run's plugin goes behind the user's `PYTHONPATH`, and its bytecode into a
/// folder of the run.
fn python(vars: &mut BTreeMap<OsString, OsString>) {
    vars.remove(OsStr::new("PYTHONPYCACHEPREFIX"));
    let key = OsStr::new("PYTHONPATH");
    let Some(path) = vars.remove(key) else { return };
    let own = env::split_paths(&path).filter(|dir| !dir.join("squeal_pytest.py").is_file());
    if let Ok(own) = env::join_paths(own)
        && !own.is_empty()
    {
        vars.insert(key.into(), own);
    }
}

#[cfg(test)]
mod tests;
