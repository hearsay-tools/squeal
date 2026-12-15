//! A raw Vitest run is a body only at end-of-run. A process-wide crash
//! preserves project descriptors but vouches for no files.
use super::*;

pub(super) fn runs(
    root: &Path,
    dir: &Path,
    policy: &Value,
    notes: &mut Vec<String>,
) -> Result<Vec<Value>, String> {
    let observing = policy["observe"]["runtimeInputs"].as_bool().unwrap_or(true)
        && crate::parts::dist().join("observe/recorder.cjs").is_file();
    let reads = if observing {
        observe::read_all(&dir.join("observe"))
    } else {
        HashMap::new()
    };
    let raw = dir.join("raw");
    let mut bodies = vec![];
    for name in names(&raw)? {
        let Some(pid) = name.strip_suffix(".json") else {
            continue;
        };
        let run = read(&raw.join(&name)).and_then(|s| {
            parse(&s).map_err(|e| {
                let why = squeal_policy::json_parse_error(&s.encode_utf16().collect::<Vec<_>>())
                    .map_or_else(|| e.to_string(), |s| s.to_string());
                format!("SyntaxError: {why}")
            })
        });
        let run = match run {
            Ok(v) => v,
            Err(e) => {
                notes.push(format!(
                    "Vitest process {pid}: its run file is not JSON ({e}); no part"
                ));
                continue;
            }
        };
        match run["state"].as_str() {
            Some("failed") => notes.push(format!(
                "Vitest process {pid}: could not record ({}); no part",
                text(&run["reason"])
            )),
            Some("ended") => bodies.push(body(root, &run, policy, observing, &reads)?),
            _ => notes.push(format!(
                "Vitest process {pid} ended without the end of a run; no part"
            )),
        }
    }
    Ok(bodies)
}
fn body(
    root: &Path,
    run: &Value,
    policy: &Value,
    observing: bool,
    reads: &HashMap<String, observe::Reads>,
) -> Result<Value, String> {
    let end = if items(&run["unhandled"]).iter().any(Value::is_null) {
        "crashed"
    } else if run["reason"] == "interrupted" {
        "interrupted"
    } else {
        "completed"
    };
    let shard = if run["shard"].is_null() {
        object! {"index"=>1,"count"=>1}
    } else {
        run["shard"].clone()
    };
    let mut header = object! {"runner"=>"vitest","runnerVersion"=>run["vitest"].clone(),"shard"=>shard,"end"=>end,"observing"=>observing};
    let mut table = coverage::Table::default();
    if let Some(raw) = run.get("coverage") {
        set(&mut header, "coverage", coverage::header(root, raw));
    }
    let projects = items(&run["projects"])
        .iter()
        .map(|p| project::project(root, run, p, observing, policy))
        .collect::<Result<Vec<_>, _>>()?;
    let mut files = vec![];
    if end == "completed" {
        let named = strings(&run["unhandled"])
            .map(|p| relative(root, p).unwrap_or_else(|| p.to_owned()))
            .collect::<HashSet<_>>();
        for module in items(&run["modules"]) {
            let Some(path) = relative(root, text(&module["moduleId"])) else {
                continue;
            };
            let Some(state) = outcome(&module["state"]) else {
                continue;
            };
            let mut file = file(module, &path, state, named.contains(&path));
            if !header["coverage"]["provider"].is_null() {
                table.file(&mut file, &module["coverage"]);
            }
            if observing {
                let loaded =
                    sorted_unique(strings(&module["loaded"]).filter_map(|s| project_path(root, s)));
                if loaded.contains(&path) {
                    set(&mut file, "loaded", loaded);
                }
                if let Some(v) = reads
                    .get(root.join(&path).to_string_lossy().as_ref())
                    .and_then(|r| r.observed(root))
                {
                    set(&mut file, "observed", v);
                }
            }
            files.push(file);
        }
    }
    files.sort_by(by_ref);
    let mut body = object! {"header"=>header,"projects"=>projects,"testFiles"=>files};
    if let Some(records) = table.records() {
        set(&mut body, "coverage", records);
    }
    Ok(body)
}
fn outcome(state: &Value) -> Option<&'static str> {
    match state.as_str()? {
        "passed" => Some("pass"),
        "failed" => Some("fail"),
        "skipped" => Some("skip"),
        _ => None,
    }
}
fn file(module: &Value, path: &str, state: &str, named: bool) -> Value {
    let mut failed = named || state == "fail" || number(&module["errors"]).is_some_and(|v| v > 0.);
    let mut seen = HashSet::new();
    let mut shared = std::collections::BTreeSet::new();
    let mut used = HashSet::new();
    let mut checks = vec![];
    let mut names = HashMap::new();
    let tests = items(&module["tests"]);
    let empty = JsString::new();
    for test in tests {
        let full = test["fullName"].as_js_str().unwrap_or(&empty);
        if !seen.insert(full) {
            shared.insert(full);
        }
        names.insert(
            test["id"].as_js_str(),
            unique(&mut used, full, &test["location"]["line"]),
        );
    }
    for test in tests {
        let name = &names[&test["id"].as_js_str()];
        let Some(outcome) = outcome(&test["state"]) else {
            continue;
        };
        failed |= outcome == "fail";
        checks.push(object!{"fullName"=>name,"outcome"=>outcome,"durationMs"=>test["durationMs"].clone(),"location"=>test["location"].clone()});
    }
    let duration = [
        "environmentSetupDuration",
        "prepareDuration",
        "collectDuration",
        "setupDuration",
        "duration",
    ]
    .iter()
    .map(|k| number(&module["diagnostic"][*k]))
    .sum::<Option<f64>>();
    let mut f = object! {"project"=>module["project"].clone(),"path"=>path,"outcome"=>if failed{"fail"}else{state},"durationMs"=>duration,"checks"=>checks};
    if !shared.is_empty() {
        set(
            &mut f,
            "sharedNames",
            shared.into_iter().collect::<Vec<_>>(),
        );
    }
    f
}
