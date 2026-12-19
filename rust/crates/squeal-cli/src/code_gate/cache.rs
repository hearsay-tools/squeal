//! Certify each candidate against the actual host, dependencies and files. A read miss runs
//! the file. No database snapshot crosses a host request, git or installation probe.
use super::{
    coverage,
    inventory::matcher,
    list, names,
    runner::{Evidence, Runner},
    strings,
};
use squeal_ci::endpoints::{here, object_format};
use squeal_engine::install::DiskInstall;
use squeal_json::{Value, object, parse};
use squeal_keys::{
    check_key::{TestFile, check_key},
    environment::{CoreEnvironment, KEY_FORMAT_VERSION, environment_record},
    js::sorted_unique,
    packages::installed_dependencies,
};
use squeal_policy::InputMatcher;
use squeal_states::{model::Outcome, results::results_by_key};
use squeal_store::{
    StoreKind,
    layout::{StorePaths, resolve_common_dir},
    read,
    repos::TestFileRef,
};
use squeal_wire::runner::Closure;
use std::{collections::HashMap, env, path::Path};

pub fn declared(inputs: &Value, file: &str) -> Vec<InputMatcher> {
    if let Some(o) = inputs.as_object() {
        o.iter()
            .filter(|(k, _)| InputMatcher::new([*k]).is_ok_and(|m| m.matches(file)))
            .filter_map(|(_, v)| matcher(v).ok())
            .collect()
    } else if list(inputs).is_empty() {
        vec![]
    } else {
        matcher(inputs).into_iter().collect()
    }
}
pub(super) fn paths(root: &Path) -> Option<StorePaths> {
    Some(StorePaths::of(&resolve_common_dir(root).ok()??))
}
pub fn observed(root: &Path, file: &TestFileRef) -> Option<Vec<String>> {
    let path = paths(root)?.store;
    if !path.exists() {
        return Some(vec![]);
    }
    let value = read(&path, StoreKind::Main, |s| {
        s.meta(&format!("observed.{}", file.project))
    })
    .ok()?;
    match value {
        None => Some(vec![]),
        Some(s) => Some(strings(&parse(&s).ok()?[&*file.path])),
    }
}
pub(super) fn environment(
    r: &Runner,
    c: &Closure,
    for_key: bool,
) -> Option<(Value, String, String)> {
    let root = &r.root;
    let format = object_format(root).ok()?;
    let id = &r.host.started().host;
    let project = r
        .environments
        .iter()
        .find(|e| e.runner.project == c.test_file.project)?;
    let (installed_dependencies, deps) = if for_key {
        let disk = DiskInstall::new(root).ok()?;
        let mut keys = installed_dependencies(&disk, project.root.as_deref().unwrap_or(""))
            .ok()?
            .dependency_keys(project.packages.as_ref());
        let deps = keys.of(c.packages.as_ref());
        let installed = keys.environment.clone();
        drop(keys);
        disk.finish().ok()?;
        (installed, deps)
    } else {
        ("none".into(), String::new())
    };
    let env = strings(&r.policy["env"]["allowlist"])
        .into_iter()
        .filter_map(|k| env::var(&k).ok().map(|v| (k, v)))
        .collect();
    let core = CoreEnvironment {
        node_version: id.node_version.to_string(),
        platform: id.platform.to_string(),
        arch: id.arch.to_string(),
        installed_dependencies,
        env,
    };
    let ci = env::var("CI").is_ok_and(|s| !s.is_empty() && s != "false");
    let e = environment_record(
        &core,
        &project.runner,
        |p| here(root, p, format).ok().map(|h| h.0),
        ci,
        KEY_FORMAT_VERSION,
    )
    .ok()?;

    Some((e.descriptor.to_json(), e.hash, deps))
}
fn key(r: &Runner, source: &Path, c: &Closure) -> Option<String> {
    let file = &c.test_file;
    if !list(&r.policy["runtimeFiles"]).is_empty()
        || c.globs.as_ref().is_some_and(|g| !g.is_empty())
    {
        return None;
    }
    let (_, hash, deps) = environment(r, c, true)?;
    let mut inputs = c.paths.clone();
    inputs.push(file.path.clone());
    inputs.extend(observed(source, file)?);
    let rules = declared(&r.policy["inputs"], &file.path);
    if !rules.is_empty() {
        inputs.extend(
            names(
                &r.root,
                &[
                    "ls-files",
                    "--cached",
                    "--others",
                    "--exclude-standard",
                    "-z",
                ],
            )
            .ok()?
            .into_iter()
            .filter(|p| rules.iter().any(|m| m.matches(p))),
        )
    }
    inputs.retain(|p| !p.split('/').any(|s| s == "node_modules"));
    let inputs = sorted_unique(inputs);
    let format = object_format(&r.root).ok()?;
    let mut hashes = HashMap::new();
    for p in &inputs {
        hashes.insert(p.as_str(), here(&r.root, p, format).ok()?.0);
    }
    Some(check_key(
        &hash,
        TestFile {
            project: &file.project,
            path: &file.path,
        },
        &inputs,
        |p| hashes[p].clone(),
        &deps,
    ))
}
pub fn stored(r: &Runner, source: &Path, c: &Closure, collect: bool) -> Option<Evidence> {
    let store = paths(source)?;
    if r.container || !store.store.is_file() || collect && !super::runner::coverage_on(&r.policy) {
        return None;
    }
    let key = key(r, source, c)?;
    let file = &c.test_file;
    let results = read(&store.store, StoreKind::Main, |s| results_by_key(s, &key)).ok()?;
    let mut ev = Evidence {
        from: Some("store"),
        ..Evidence::default()
    };
    let mut completed = false;
    for row in results
        .into_iter()
        .filter(|v| v.check.project == file.project && v.check.test_path == file.path)
    {
        completed |= row.check.full_name.is_none();
        ev.skipped |= row.outcome == Outcome::Skip;
        if row.outcome == Outcome::Fail {
            if !collect
                && row
                    .errors
                    .iter()
                    .any(|e| e.get("stage").is_none() && e.get("phase").is_none())
            {
                return None;
            }
            ev.failures.push(object!{"test"=>row.check.full_name.as_deref().unwrap_or("(file-level error)"),"errors"=>row.errors});
        }
    }
    if !completed {
        return None;
    }
    ev.end = if ev.failures.is_empty() {
        "pass"
    } else {
        "fail"
    };
    if collect {
        ev.record = read(&store.code, StoreKind::Code, |s| coverage::stored(s, &key)).ok()?;
        if ev.record.is_none() && ev.end == "pass" {
            return None;
        }
    }
    Some(ev)
}
