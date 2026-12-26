//! Vitest's resolved configuration and project discovery. Commit no raw
//! environment values or absolute pattern operands to the part.
use super::*;
use crate::{
    parts::{saw_ci, snapshot_fields},
    select::patterns::Patterns,
    versions::{OBSERVED_VITEST, VITEST},
};
use squeal_keys::environment::{
    CoreEnvironment, KEY_FORMAT_VERSION, RunnerEnvironment, environment_record,
};

fn config(root: &Path, project: &Value) -> Value {
    let config = &project["config"];
    let keep = |v: &Value, skip: &[&str]| {
        v.as_object()
            .into_iter()
            .flat_map(Object::iter)
            .filter(|(k, _)| !k.as_str().is_some_and(|s| skip.contains(&s)))
            .map(|(k, v)| (k, v.clone()))
            .collect::<Object>()
    };
    let mut stable = keep(config, &["disableColors", "isAgent", "maxWorkers"]);
    stable.insert("sequence", keep(&config["sequence"], &["seed"]));
    stable.insert("globalSetup", project["globalSetup"].clone());
    // As the runner marks its environment (rows 032-700, 032-718 and 032-788).
    for mark in ["longerExtensions", "leadsImports", "repeatsSetup"] {
        if project[mark].as_bool() == Some(true) {
            stable.insert(mark, true);
        }
    }
    sorted(&Value::Object(stable), Some(root))
}

pub(super) fn project(
    root: &Path,
    run: &Value,
    project: &Value,
    observing: bool,
    policy: &Value,
) -> Result<Value, String> {
    let config = config(root, project);
    let node = &run["node"];
    let core = CoreEnvironment {
        node_version: text(&node["version"]).into(),
        platform: text(&node["platform"]).into(),
        arch: text(&node["arch"]).into(),
        installed_dependencies: "none".into(),
        env: sorted_unique(strings(&policy["env"]["allowlist"]))
            .into_iter()
            .filter_map(|k| Some((k.clone(), run["env"][k.as_str()].as_str()?.into())))
            .collect(),
    };
    let name = project["name"].as_js_str().cloned().unwrap_or_default();
    let runner = RunnerEnvironment {
        project: name.to_string_lossy().into_owned(),
        runner_name: "vitest".into(),
        runner_version: text(&run["vitest"]).into(),
        adapter_version: if observing { OBSERVED_VITEST } else { VITEST }.into(),
        resolved_config: to_string(&config),
        files: vec![],
    };
    let record = environment_record(&core, &runner, |_| None, saw_ci(), KEY_FORMAT_VERSION)
        .map_err(|e| e.to_string())?;
    let full = record.descriptor.to_json();
    let mut descriptor = full
        .as_object()
        .into_iter()
        .flat_map(Object::iter)
        .filter(|(k, _)| *k != "installedDependencies" && *k != "files")
        .map(|(k, v)| (k, v.clone()))
        .collect::<Object>();
    // RunnerEnvironment takes UTF-8. Parts keep the original UTF-16 name,
    // not the hash or project spelling from that intermediate record.
    descriptor.insert("project", name);
    let update = project["config"]["snapshotOptions"]["updateSnapshot"]
        .as_str()
        .unwrap_or("unknown");
    let mut out = object! {"descriptor"=>descriptor,"updateSnapshot"=>update,"snapshotOptions"=>snapshot_fields(&config)};
    if let Some(patterns) = patterns(root, &project["patterns"]) {
        set(&mut out, "testPatterns", patterns);
    }
    if let Some(discovery) = discovery(root, &run["discovery"]) {
        set(&mut out, "projectDiscovery", discovery);
    }
    Ok(out)
}
fn rooted(glob: &str) -> bool {
    glob.split(['{', ',', '(', '|', '!']).any(|s| {
        s.starts_with(['/', '\\'])
            || (s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic())
    })
}
fn cwd(root: &Path, dir: &str) -> Option<String> {
    if Path::new(dir) == root {
        Some(String::new())
    } else {
        relative(root, dir)
    }
}
fn patterns(root: &Path, raw: &Value) -> Option<Value> {
    let dir = cwd(root, raw["dir"].as_str().or_else(|| raw["root"].as_str())?)?;
    if rooted(&dir) {
        return None;
    }
    let typecheck = &raw["typecheck"];
    let enabled = typecheck["enabled"].as_bool() == Some(true);
    let mut unsupported = enabled
        && sorted_unique(strings(&raw["exclude"])) != sorted_unique(strings(&typecheck["exclude"]));
    let mut include = vec![];
    if !enabled || typecheck["only"].as_bool() != Some(true) {
        include.extend(strings(&raw["include"]));
        include.extend(strings(&raw["includeSource"]));
    }
    if enabled {
        include.extend(strings(&typecheck["include"]));
    }
    let mut exclude = Vec::new();
    for glob in strings(&raw["exclude"]) {
        let bare = glob.trim_end_matches('/');
        if bare.is_empty() {
            continue;
        }
        if bare == glob {
            exclude.push(glob.to_owned());
        }
        if !bare.ends_with("/**") {
            exclude.push(format!("{bare}/**"));
        }
    }
    let mut seen = HashSet::new();
    include.retain(|s| {
        if rooted(s) {
            unsupported = true;
            return false;
        }
        seen.insert(*s)
    });
    let mut seen = HashSet::new();
    exclude.retain(|s| {
        if rooted(s) {
            unsupported = true;
            return false;
        }
        seen.insert(s.clone())
    });
    let mut out = object! {};
    if !dir.is_empty() {
        set(&mut out, "cwd", dir);
    }
    set(&mut out, "include", include);
    set(&mut out, "exclude", exclude);
    set(&mut out, "dot", true);
    if unsupported || Patterns::new(&out).is_none() {
        set(&mut out, "unsupported", true);
    }
    Some(out)
}
fn discovery(root: &Path, raw: &Value) -> Option<Vec<String>> {
    if raw.is_null() {
        return None;
    }
    if raw["projects"].is_null() {
        return Some(vec![]);
    }
    let base = cwd(root, raw["root"].as_str()?)?;
    let mut out = vec![];
    for definition in strings(&raw["projects"]) {
        let (prefix, glob) = definition
            .strip_prefix('!')
            .map_or(("", definition), |g| ("!", g));
        let from = if glob.starts_with('/') {
            relative(root, glob)?
        } else {
            let mut pieces = vec![];
            for seg in base.split('/').chain(glob.split('/')) {
                match seg {
                    "" | "." => (),
                    ".." => {
                        pieces.pop()?;
                    }
                    s => pieces.push(s),
                }
            }
            if pieces.is_empty() {
                ".".to_owned()
            } else {
                format!(
                    "{}{}",
                    pieces.join("/"),
                    if glob.ends_with('/') { "/" } else { "" }
                )
            }
        };
        let pattern = format!("{prefix}{from}");
        if rooted(&pattern) {
            return None;
        }
        out.push(pattern);
    }
    Some(sorted_unique(out))
}
