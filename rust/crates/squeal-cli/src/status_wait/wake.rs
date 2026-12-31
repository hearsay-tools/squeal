//! 026 D14.4: hint only. A stored closure from a different branch can
//! justify waking the remote, never selecting its tests or accepting a pass.
use super::*;
use squeal_code_pass::count::Language;
use squeal_policy::InputMatcher;
use squeal_sections::remote::{is_dormant, remote_summary};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind};
use std::collections::HashSet;

// Probe before Refresh: waiting for that call to settle can itself require
// discovery. A missing summary at startup can still appear in the first poll.
pub(super) fn remote(store: &Store, end: Instant) -> Option<Remote> {
    let line = squeal_store::read_with(&store.paths.store, StoreKind::Main, options(end), |db| {
        remote_summary(db, &store.id)
    });
    Some(Remote::of(&line.ok()??))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Remote {
    Dormant,
    /// Some machine was not reached. The daemon knows if a listing waits for it.
    Lost,
    Other,
}
impl Remote {
    fn of(line: &str) -> Self {
        if is_dormant(line) {
            Self::Dormant
        } else if line.contains("unreachable") {
            Self::Lost
        } else {
            Self::Other
        }
    }
}

fn options(end: Instant) -> ReadOptions {
    ReadOptions {
        retry: Duration::ZERO,
        busy_timeout: end
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(100)),
    }
}

pub(super) fn relevant(root: &Path, store: &Store, end: Instant) -> bool {
    let paths = store
        .names
        .iter()
        .filter(|(p, dir)| {
            !dir && !Path::new(p).is_absolute() && !p.split('/').any(|part| part == "..")
        })
        .map(|(p, _)| p.as_str())
        .collect::<HashSet<_>>();
    if paths.is_empty() {
        return false;
    }
    // A dormant local listing has not proven its closure index (026 D27).
    if paths
        .iter()
        .any(|p| Language::of(p).is_some() || config_or_install(p))
    {
        return true;
    }
    let policy = squeal_policy::load_bounded_policy(root)
        .ok()
        .map(|p| Value::Object(p.policy));
    if let Some(policy) = &policy
        && (declared(&policy["inputs"], &paths) || included(policy, &paths))
    {
        return true;
    }
    squeal_store::read_with(&store.paths.store, StoreKind::Main, options(end), |db| {
        stored(db, &store.id, &paths, end)
    })
    .unwrap_or(false)
}

fn stored(
    db: &Snapshot<'_>,
    wt: &str,
    paths: &HashSet<&str>,
    end: Instant,
) -> Result<bool, StoreError> {
    let conn = db.connection();
    let mut listed = conn
        .prepare("SELECT path FROM test_file_keys WHERE worktree_id=?")
        .map_err(|e| db.error(e))?;
    let mut rows = listed.query([wt]).map_err(|e| db.error(e))?;
    while let Some(row) = rows.next().map_err(|e| db.error(e))? {
        let name: String = row.get(0).map_err(|e| db.error(e))?;
        if paths.contains(name.as_str()) {
            return Ok(true);
        }
    }
    let mut env = conn
        .prepare(
            "SELECT e.descriptor FROM worktree_environment_hashes w
         JOIN environments e USING(hash) WHERE w.worktree_id=?",
        )
        .map_err(|e| db.error(e))?;
    let mut rows = env.query([wt]).map_err(|e| db.error(e))?;
    while let Some(row) = rows.next().map_err(|e| db.error(e))? {
        if let Some(raw) = row.get::<_, Option<String>>(0).map_err(|e| db.error(e))?
            && list(&db.json("descriptor", &raw)?["files"])
                .iter()
                .any(|v| paths.contains(s(&v[0])))
        {
            return Ok(true);
        }
    }
    let mut files = conn
        .prepare("SELECT closure_paths FROM test_files")
        .map_err(|e| db.error(e))?;
    let mut rows = files.query([]).map_err(|e| db.error(e))?;
    while let Some(row) = rows.next().map_err(|e| db.error(e))? {
        if Instant::now() >= end {
            break;
        }
        let raw: String = row.get(0).map_err(|e| db.error(e))?;
        if list(&db.json("closure_paths", &raw)?)
            .iter()
            .any(|v| paths.contains(s(v)))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn config_or_install(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap();
    matches!(
        name,
        "squeal.config.json"
            | "vitest.workspace.json"
            | "jest.config.json"
            | "pytest.ini"
            | "pyproject.toml"
            | "setup.cfg"
            | "tox.ini"
            | "conftest.py"
            | "package.json"
            | "package-lock.json"
            | "npm-shrinkwrap.json"
            | "pnpm-lock.yaml"
            | "yarn.lock"
            | "bun.lock"
            | "bun.lockb"
            | "poetry.lock"
            | "uv.lock"
            | "Pipfile.lock"
    ) || name.starts_with("tsconfig") && name.ends_with(".json")
        || name.starts_with("requirements") && name.ends_with(".txt")
        || ["vitest.", "vite.", "jest."].iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|s| s.starts_with("config.") || s.starts_with("workspace."))
        }) && Language::of(name).is_some()
        || path
            .split('/')
            .any(|p| matches!(p, "node_modules" | ".venv"))
}
fn matcher(globs: &Value) -> Option<InputMatcher> {
    InputMatcher::new(list(globs).iter().filter_map(Value::as_js_str)).ok()
}
fn declared(inputs: &Value, paths: &HashSet<&str>) -> bool {
    let matches = |v: &Value| matcher(v).is_some_and(|m| paths.iter().any(|p| m.matches(p)));
    match inputs.as_object() {
        Some(map) => map.iter().any(|(_, v)| matches(v)),
        None => matches(inputs),
    }
}
fn included(policy: &Value, paths: &HashSet<&str>) -> bool {
    ["nodeTest", "pytest"]
        .iter()
        .flat_map(|k| list(&policy[*k]))
        .any(|entry| {
            let cwd = s(&entry["cwd"])
                .trim_start_matches("./")
                .trim_end_matches('/');
            matcher(&entry["include"]).is_some_and(|m| {
                paths.iter().any(|p| {
                    if cwd.is_empty() || cwd == "." {
                        m.matches(p)
                    } else {
                        p.strip_prefix(cwd)
                            .and_then(|tail| tail.strip_prefix('/'))
                            .is_some_and(|rel| m.matches(rel))
                    }
                })
            })
        })
}
