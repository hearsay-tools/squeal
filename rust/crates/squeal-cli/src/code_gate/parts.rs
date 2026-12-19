//! Read-only CI evidence. Files without a complete certificate fall through to stores or a run.
use super::{
    cache::environment,
    coverage, list,
    runner::{Evidence, Runner},
    strings, text,
};
use squeal_ci::{
    endpoints::{committed_inputs, here, object_format},
    parts::NamedPart,
};
use squeal_json::{Value, object, parse};
use squeal_keys::{
    environment::{KEY_FORMAT_VERSION, config_field_hash},
    js::sorted_unique,
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Closure;
use std::path::Path;
fn compatible(r: &Runner, c: &Closure, run: &Value) -> bool {
    let Some((here, _, _)) = environment(r, c, false) else {
        return false;
    };
    let d = &run["descriptor"];
    if run["updateSnapshot"] != "none"
        || [
            "keyFormat",
            "project",
            "runnerName",
            "runnerVersion",
            "adapterVersion",
            "nodeVersion",
            "platform",
            "arch",
        ]
        .iter()
        .any(|&k| d[k] != here[k])
        || d["env"]["hash"] != here["env"]["hash"]
    {
        return false;
    }
    let Some(config) = r
        .environments
        .iter()
        .find(|e| e.runner.project == c.test_file.project)
        .and_then(|e| parse(&e.runner.resolved_config).ok())
    else {
        return false;
    };
    let options = &config["snapshotOptions"];
    let snapshot = if let Some(o) = options.as_object() {
        Value::Object(
            o.iter()
                .filter(|(k, _)| *k != "updateSnapshot")
                .map(|(k, v)| (k.clone(), config_field_hash(v)))
                .collect(),
        )
    } else {
        object! {"(snapshotOptions)"=>config_field_hash(options)}
    };
    if snapshot != run["snapshotOptions"] {
        return false;
    }
    for v in [d, &here] {
        let Some(fields) = v["config"].as_object() else {
            return false;
        };
        for (k, _) in fields.iter() {
            let Some(k) = k.as_str() else { return false };
            if matches!(
                k,
                "coverage" | "watch" | "snapshotOptions" | "includeTaskLocation"
            ) || k == "browser"
                && d["browser"].as_bool() == Some(false)
                && here["browser"].as_bool() == Some(false)
            {
                continue;
            }
            if k == "allowOnly"
                && d["config"][k] == config_field_hash(&false.into()).as_str()
                && here["config"][k] == config_field_hash(&true.into()).as_str()
            {
                continue;
            }
            if d["config"][k] != here["config"][k] {
                return false;
            }
        }
    }
    true
}
pub fn part(
    r: &Runner,
    file: &TestFileRef,
    c: Option<&Closure>,
    parts: &[NamedPart],
    changed: &[String],
    refused: &mut squeal_json::Object,
) -> Option<Evidence> {
    if r.name != "vitest" || parts.is_empty() {
        return None;
    }
    let mut owners = parts
        .iter()
        .flat_map(|p| list(&p.part["testFiles"]).iter().map(move |f| (p, f)))
        .filter(|(_, f)| TestFileRef::from_json(f).as_ref() == Some(file));
    let (owner, f) = owners.next()?;
    let mut reason = object! {"part"=>&owner.file,"reason"=>"duplicate"};
    if owners.next().is_none() {
        super::set(&mut reason, "reason", "closure");
        if let Some(c) = c
            && let Some(ev) = certify(r, c, &owner.part, f, changed, &mut reason)
        {
            return Some(ev);
        }
    }
    refused.insert(&file.path, reason);
    None
}
fn certify(
    r: &Runner,
    c: &Closure,
    p: &Value,
    f: &Value,
    changed: &[String],
    reason: &mut Value,
) -> Option<Evidence> {
    super::set(reason, "reason", "unusable");
    let h = &p["header"];
    let provider = &h["coverage"];
    if r.policy["coverage"]["children"].as_bool() == Some(true)
        || h["end"] != "completed"
        || h["keyFormat"] != KEY_FORMAT_VERSION
        || provider.get("off").is_some()
        || h["observing"].as_bool() != Some(true)
        || provider["providerVersion"] != 3
        || provider["recordVersion"] != 4
        || !matches!(provider["collector"].as_str(), None | Some("squeal" | "v8"))
    {
        return None;
    }
    super::set(reason, "reason", "environment");
    let run = list(&p["projects"])
        .iter()
        .find(|v| v["descriptor"]["project"] == c.test_file.project.as_str())?;
    if !compatible(r, c, run) {
        return None;
    }
    super::set(reason, "reason", "input");
    let mut inputs = c.paths.clone();
    inputs.push(c.test_file.path.clone());
    inputs.extend(strings(&f["observed"]["paths"]));
    inputs.extend(
        strings(&f["observed"]["directories"])
            .into_iter()
            .map(|s| format!("{}/", s.trim_end_matches('/'))),
    );
    let format = object_format(&r.root).ok()?;
    let mut tree = None;
    for path in sorted_unique(inputs) {
        super::set(reason, "input", &path);
        let content = here(&r.root, &path, format).ok()?.0;
        if let Some(witness) = p["evidence"].get(&path) {
            if *witness != Value::from(content) {
                return None;
            }
            continue;
        }
        if p["format"] != "squeal-ci-part/6"
            || (p.get("stable").is_none() && p.get("unstable").is_none())
            || p["touched"]
                .as_array()?
                .iter()
                .any(|v| Path::new(&path).starts_with(text(v)))
            || strings(&p["unstable"]).contains(&path)
        {
            return None;
        }
        if tree.is_none() {
            tree = Some(committed_inputs(&r.root, h["commit"].as_str()?).ok()?)
        }
        let committed = tree.as_ref()?.get(&path)?;
        let expected = p["stable"]
            .get(&path)
            .map_or(Some(committed.as_str()), Value::as_str)?;
        if content.as_deref() != Some(expected) {
            return None;
        }
    }
    let record = coverage::part_record(p, f);
    if let Some(record) = &record {
        if let Some(path) = record.unread.iter().find(|s| changed.contains(s)) {
            super::set(reason, "reason", "unread");
            super::set(reason, "input", path);
            return None;
        }
        super::set(reason, "reason", "source");
        for s in &record.sources {
            super::set(reason, "input", &s.path);
            if here(&r.root, &s.path, format).ok()?.0.as_deref() != Some(&s.blob) {
                return None;
            }
        }
    }
    *reason = object! {"part"=>reason["part"].clone(),"reason"=>"record"};
    let mut ev = Evidence {
        record,
        from: Some("parts"),
        skipped: f["outcome"] == "skip",
        ..Evidence::default()
    };
    for check in f["checks"].as_array()? {
        ev.skipped |= check["outcome"] == "skip";
        if check["outcome"] == "fail" {
            ev.failures
                .push(object! {"test"=>check["fullName"].clone()})
        }
    }
    if ev.failures.is_empty() && f["outcome"] == "fail" {
        ev.failures.push(object! {"test"=>"(file-level error)"})
    }
    if ev.failures.is_empty()
        && (ev.record.is_none() || f["outcome"] != "pass" && f["outcome"] != "skip")
    {
        return None;
    }
    ev.end = if ev.failures.is_empty() {
        "pass"
    } else {
        "fail"
    };
    Some(ev)
}
