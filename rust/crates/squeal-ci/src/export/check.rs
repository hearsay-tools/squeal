use super::*;
use squeal_json::quote;
use squeal_keys::{
    environment::{KEY_FORMAT_VERSION, config_field_hash},
    js::sorted_unique,
};
use std::collections::{BTreeMap, HashMap};

fn label(p: &NamedPart) -> String {
    let s = &p.part["header"]["shard"];
    format!(
        "{} (shard {}/{})",
        p.file,
        to_string(&s["index"]),
        to_string(&s["count"])
    )
}
fn names(parts: &[&NamedPart]) -> String {
    parts
        .iter()
        .map(|p| p.file.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
pub(super) fn sequence(parts: &[&NamedPart]) -> Result<(), String> {
    let mut counts = vec![];
    let mut held = BTreeMap::<i64, Vec<&NamedPart>>::new();
    for &p in parts {
        let shard = &p.part["header"]["shard"];
        counts.push(shard["count"].as_i64().ok_or("invalid shard count")?);
        held.entry(shard["index"].as_i64().ok_or("invalid shard index")?)
            .or_default()
            .push(p);
    }
    counts.sort();
    counts.dedup();
    let [n] = counts.as_slice() else {
        return Err(format!(
            "the parts come from runs of {} shards",
            counts
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    for (i, p) in &held {
        if *i < 1 || i > n {
            return Err(format!("{} names shard {i}/{n}", names(p)));
        }
        if p.len() > 1
            && p.iter()
                .any(|x| x.part["header"]["shard"]["labelled"].as_bool() != Some(true))
        {
            return Err(format!(
                "shard {i}/{n} has {} parts: {}; export takes one per shard",
                p.len(),
                names(p)
            ));
        }
    }
    if *n > 1_000_000 {
        return Err("invalid shard count".into());
    }
    let missing = (1..=*n)
        .filter(|i| !held.contains_key(i))
        .map(|i| format!("{i}/{n}"))
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "no part of shard {}: export the parts of every shard, after all of them passed",
            missing.join(", ")
        ));
    }
    Ok(())
}
fn shards(parts: &[&NamedPart], selected: bool) -> Result<(), String> {
    let filtered: Vec<_> = parts
        .iter()
        .copied()
        .filter(|p| {
            p.part["header"]["shard"]["kept"]
                .as_i64()
                .unwrap_or_default()
                > 0
        })
        .collect();
    if !selected && !filtered.is_empty() {
        return Err(format!(
            "{} left out kept test files (ci record --select): export them with --select <manifest>",
            names(&filtered)
        ));
    }
    let mut sets = BTreeMap::new();
    for &p in parts {
        let projects = sorted_unique(
            items(&p.part["projects"])
                .iter()
                .filter_map(|r| r["descriptor"]["project"].as_str()),
        );
        sets.entry(projects).or_insert_with(Vec::new).push(p);
    }
    if sets.len() == 1 {
        return sequence(parts);
    }
    let mut owner = HashMap::new();
    let label = |list: &[String]| {
        format!(
            "projects {}",
            list.iter().map(|n| quote(n)).collect::<Vec<_>>().join(", ")
        )
    };
    for (list, set) in &sets {
        if list.is_empty() {
            return Err(format!(
                "{} ran no project, beside parts of other project sets: export one run's parts, or parts of runs over disjoint projects",
                names(set)
            ));
        }
        for name in list {
            if let Some((old, files)) = owner.insert(name, (list.as_slice(), set.as_slice())) {
                return Err(format!(
                    "project {} is in two project sets: {} ran {}, {} ran {}; parts of several runs must run disjoint projects",
                    quote(name),
                    names(files),
                    label(old),
                    names(set),
                    label(list)
                ));
            }
        }
    }
    for (list, set) in sets {
        sequence(&set).map_err(|e| format!("{}: {e}", label(&list)))?;
    }
    Ok(())
}
pub fn parts_refusal(
    parts: &[&NamedPart],
    head: Option<&str>,
    selected: bool,
) -> Result<(), String> {
    if parts.is_empty() {
        return Err("no part to export".into());
    }
    let mut commits = vec![];
    for p in parts {
        let file = &p.file;
        let h = &p.part["header"];
        if h["keyFormat"] != KEY_FORMAT_VERSION {
            return Err(format!(
                "{file} was made with key format {}; this Squeal keys with {KEY_FORMAT_VERSION}",
                to_string(&h["keyFormat"])
            ));
        }
        if h["end"] != "completed" {
            return Err(format!(
                "{file} is of a run that did not complete ({})",
                text(&h["end"])
            ));
        }
        for run in items(&p.part["projects"]) {
            if run["updateSnapshot"] != "none" {
                return Err(format!(
                    "{file} ran project {} with snapshot update \"{}\"; only a run that writes no snapshot (\"none\", as in CI) gives evidence",
                    to_string(&run["descriptor"]["project"]),
                    text(&run["updateSnapshot"])
                ));
            }
        }
        commits.push(
            h["commit"]
                .as_str()
                .ok_or_else(|| format!("{file} names no commit"))?,
        );
    }
    let commits = sorted_unique(commits);
    if commits.len() > 1 {
        return Err(format!(
            "the parts come from different commits: {}",
            commits.join(", ")
        ));
    }
    if let Some(commit) = commits.first()
        && head != Some(commit)
    {
        return Err(format!(
            "the parts are of commit {commit}, and this checkout is at {}: run the export in a checkout of the parts' commit",
            head.unwrap_or("no commit")
        ));
    }
    shards(parts, selected)?;
    let mut files = HashMap::new();
    let mut runs = HashMap::new();
    for &p in parts {
        for f in items(&p.part["testFiles"]) {
            if let Some(old) = files.insert(id(f), p) {
                return Err(format!(
                    "test file {} is in two parts: {} and {}",
                    name_of(f),
                    label(old),
                    label(p)
                ));
            }
        }
        for r in items(&p.part["projects"]) {
            let name = text(&r["descriptor"]["project"]);
            let (file, first) = runs.entry(name).or_insert((&p.file, r));
            if let Some(why) = difference(first, r) {
                return Err(format!(
                    "{file} and {} ran project {} in different environments: {why} (the export as the first, here as the second)",
                    p.file,
                    quote(name)
                ));
            }
        }
    }
    Ok(())
}
fn fields(run: &Value) -> BTreeMap<String, &Value> {
    entries(&run["descriptor"]["config"])
        .filter(|(k, _)| {
            !matches!(
                *k,
                "coverage" | "watch" | "snapshotOptions" | "includeTaskLocation"
            )
        })
        .map(|(k, v)| (k.into(), v))
        .chain(entries(&run["snapshotOptions"]).map(|(k, v)| (format!("snapshotOptions.{k}"), v)))
        .collect()
}
pub(super) fn difference(a: &Value, b: &Value) -> Option<String> {
    let mut why = vec![];
    let (x, y) = (&a["descriptor"], &b["descriptor"]);
    for (k, name) in [
        ("keyFormat", "key format"),
        ("runnerName", "runner"),
        ("runnerVersion", "runner version"),
        ("adapterVersion", "adapter version"),
        ("nodeVersion", "Node"),
        ("platform", "platform"),
        ("arch", "arch"),
    ] {
        if x[k] != y[k] {
            let show = |v: &Value| v.as_str().map_or_else(|| to_string(v), String::from);
            why.push(format!(
                "{name} {} in the export, {} here",
                show(&x[k]),
                show(&y[k])
            ));
        }
    }
    if x["env"]["hash"] != y["env"]["hash"] {
        let left = strings(&x["env"]["names"]);
        let right = strings(&y["env"]["names"]);
        let apart = sorted_unique(
            left.iter()
                .chain(&right)
                .filter(|n| left.contains(n) != right.contains(n)),
        );
        let detail = if apart.is_empty() {
            format!("values: {}", right.join(", "))
        } else {
            format!("names: {}", apart.join(", "))
        };
        why.push(format!("allow-listed variables differ ({detail})"));
    }
    let left = fields(a);
    let right = fields(b);
    let names = sorted_unique(left.keys().chain(right.keys()).filter(|k| {
        if *k == "browser"
            && x["browser"].as_bool() == Some(false)
            && y["browser"].as_bool() == Some(false)
        {
            return false;
        }
        if *k == "allowOnly"
            && x["config"]["allowOnly"] == config_field_hash(&false.into()).as_str()
            && y["config"]["allowOnly"] == config_field_hash(&true.into()).as_str()
        {
            return false;
        }
        left.get(*k) != right.get(*k)
    }));
    if !names.is_empty() {
        let ci = if why.is_empty()
            && x["ci"].as_bool() == Some(true)
            && y["ci"].as_bool() == Some(false)
        {
            " (the export ran with CI set)"
        } else {
            ""
        };
        let mut list = names[..names.len().min(5)].join(", ");
        if names.len() > 5 {
            list.push_str(&format!(" and {} more", names.len() - 5));
        }
        why.push(format!("config fields {list} differ{ci}"));
    }
    (!why.is_empty()).then(|| why.join("; "))
}
