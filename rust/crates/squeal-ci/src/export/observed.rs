//! Runtime observations grow the runner closure, never replace it.
use super::*;
use crate::git_names::*;
use squeal_keys::js::sorted_unique;
use squeal_policy::InputMatcher;
use squeal_wire::runner::Environment;
use std::collections::HashSet;
fn artifact(path: &str) -> bool {
    let target = path.trim_end_matches('/');
    target.ends_with(".pyc")
        || target.ends_with(".pyo")
        || target.split('/').any(|s| {
            s.starts_with(".venv")
                || matches!(
                    s,
                    "__pycache__"
                        | ".pytest_cache"
                        | ".ruff_cache"
                        | ".mypy_cache"
                        | ".tox"
                        | ".nox"
                        | ".hypothesis"
                        | "__pypackages__"
                )
        })
}
fn target(root: &Path, path: &str) -> Option<String> {
    let (dir, name) = path.rsplit_once('/')?;
    if bundle::absolute(path) || name.is_empty() {
        return None;
    }
    let real = root.join(dir).canonicalize().ok()?;
    let target = real.strip_prefix(root).ok()?.join(name);
    let s = target.to_str()?;
    (s != path && !s.split('/').any(|s| matches!(s, ".git" | "node_modules"))).then(|| s.to_owned())
}
fn scratch(root: &Path, paths: &[String], written: &[String]) -> Result<HashSet<String>, String> {
    if written.is_empty() {
        return Ok(HashSet::new());
    }
    let mut input = vec![];
    for s in paths {
        let p = s.trim_end_matches('/');
        if !bundle::absolute(p)
            && p.match_indices('/')
                .any(|(i, _)| written.iter().any(|d| d == &p[..i]))
        {
            input.extend_from_slice(p.as_bytes());
            input.push(0);
        }
    }
    if input.is_empty() {
        return Ok(HashSet::new());
    }
    let result = select::transport::call(
        root,
        &["check-ignore", "-z", "--stdin"],
        60,
        false,
        Some(&input),
        &[],
    )?;
    if result.error.as_deref() == Some("git exited 1") {
        return Ok(HashSet::new());
    }
    Ok(byte_names(&result.success()?)
        .into_iter()
        .filter_map(text_name)
        .map(String::from)
        .collect())
}
pub(super) fn declared(root: &Path, inputs: &Value, path: &str) -> Result<Vec<String>, String> {
    let mut rules = vec![];
    if let Some(o) = inputs.as_object() {
        for (k, v) in o.iter() {
            if InputMatcher::new([k])
                .map_err(|e| e.to_string())?
                .matches(path)
            {
                rules.push(v);
            }
        }
    } else if !items(inputs).is_empty() {
        rules.push(inputs);
    }
    if rules.is_empty() {
        return Ok(vec![]);
    }
    let matchers = rules
        .iter()
        .map(|v| InputMatcher::new(items(v).iter().filter_map(Value::as_js_str)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let raw = git_bytes(
        root,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )?;
    Ok(byte_names(&raw)
        .into_iter()
        .filter_map(text_name)
        .filter(|p| matchers.iter().any(|m| m.matches(p)))
        .map(String::from)
        .collect())
}
// 032-1185: a module's glob is part of the static closure, even without
// runtime observations. Include nested listings for recursive globs, just
// as the engine does when it expands a walk's ModuleGlobs.
pub(super) fn glob_listings(
    root: &Path,
    closure: &squeal_wire::runner::Closure,
    paths: &mut Vec<String>,
) -> Result<(), String> {
    let Some(globs) = &closure.globs else {
        return Ok(());
    };
    let mut recursive = vec![];
    for module in globs.iter().filter(|g| closure.names(&g.path)) {
        paths.extend(module.directories.iter().map(|dir| listing(dir)));
        recursive.extend_from_slice(&module.recursive);
    }
    expand(root, paths, &recursive)
}

fn listing(dir: &str) -> String {
    if dir.is_empty() {
        "./".into()
    } else {
        format!("{dir}/")
    }
}

fn expand(root: &Path, paths: &mut Vec<String>, recursive: &[String]) -> Result<(), String> {
    let below = listings_below_here(root, recursive)?;
    for dir in recursive {
        paths.extend(below(dir));
    }
    Ok(())
}

pub(super) fn grow(
    root: &Path,
    f: &Value,
    env: &Environment,
    paths: &mut Vec<String>,
) -> Result<Value, String> {
    let reads = &f["observed"];
    let mut add = strings(&reads["paths"]);
    add.extend(
        tracked_rewrites(root, &[strings(&reads["rewritten"])])?
            .into_iter()
            .flatten(),
    );
    add.extend(
        strings(&reads["directories"])
            .iter()
            .map(|dir| listing(dir)),
    );
    expand(root, &mut add, &strings(&reads["recursive"]))?;
    let loaded = strings(&f["loaded"])
        .into_iter()
        .filter(|s| !env.runner.files.contains(s))
        .collect::<Vec<_>>();
    add.extend(loaded.iter().cloned());
    let targets = add
        .iter()
        .filter(|s| !paths.contains(s))
        .filter_map(|s| target(root, s))
        .collect::<Vec<_>>();
    add.extend(targets);
    let ignored = scratch(root, &add, &strings(&reads["written"]))?;
    let fresh = sorted_unique(add.into_iter().filter(|s| {
        !paths.contains(s)
            && !artifact(s)
            && !ignored.contains(s.trim_end_matches('/'))
            && !s.starts_with("node_modules/")
            && !s.contains("/node_modules/")
    }));
    paths.extend(fresh.iter().cloned());
    let mut observed = Object::new();
    if !fresh.is_empty() {
        observed.insert("observed", fresh);
    }
    for (field, name) in [("direct", "observedDirect"), ("modules", "observedModules")] {
        let mut list = strings(&reads[field]);
        if field == "modules" {
            list.extend(loaded.iter().cloned());
        }
        let held = sorted_unique(list.into_iter().filter(|s| paths.contains(s)));
        if !held.is_empty() {
            observed.insert(name, held);
        }
    }
    Ok(observed.into())
}
