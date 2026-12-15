//! Node 24 supplies parent ids. Node 22 reports parents after their children.
use super::*;

fn parents(events: &[&Value]) -> Vec<Option<usize>> {
    let mut parents = vec![None; events.len()];
    let ids = events.iter().all(|e| {
        ["testId", "parentId"]
            .iter()
            .all(|k| e["data"][*k].as_i64().is_some())
    });
    let mut by_id = HashMap::new();
    let mut pending = HashMap::<i64, Vec<usize>>::new();
    for (i, e) in events.iter().enumerate() {
        let d = &e["data"];
        if ids {
            by_id.insert(d["testId"].as_i64(), i);
        } else {
            let nesting = d["nesting"].as_i64().unwrap_or_default();
            for child in pending.remove(&(nesting + 1)).unwrap_or_default() {
                parents[child] = Some(i);
            }
            pending.entry(nesting).or_default().push(i);
        }
    }
    if ids {
        for (i, e) in events.iter().enumerate() {
            parents[i] = by_id
                .get(&e["data"]["parentId"].as_i64())
                .copied()
                .filter(|p| *p != i);
        }
    }
    parents
}
fn is_wrapper(cwd: &Path, absolute: &Path, d: &Value) -> bool {
    d["nesting"] == 0
        && d.get("entryFile").is_none()
        && d["name"]
            .as_str()
            .is_some_and(|s| normalize(&cwd.join(s)) == absolute)
}
pub(super) fn file(cwd: &Path, absolute: &Path, path: &str, events: &[Value]) -> Option<Value> {
    let wrapper = &events
        .iter()
        .find(|e| e["type"] == "test:complete" && is_wrapper(cwd, absolute, &e["data"]))?["data"];
    let tests = events
        .iter()
        .filter(|e| {
            let d = &e["data"];
            (e["type"] == "test:pass" || e["type"] == "test:fail")
                && !(d["name"] == wrapper["name"] && is_wrapper(cwd, absolute, d))
        })
        .collect::<Vec<_>>();
    let parents = parents(&tests);
    let mut checks = vec![];
    let mut used = HashSet::new();
    let mut failed = wrapper["details"]["passed"].as_bool() == Some(false);
    let mut skipped = true;
    for (i, e) in tests.iter().enumerate() {
        let d = &e["data"];
        let details = &d["details"];
        if details["type"] == "suite" {
            continue;
        }
        let mut chain = Vec::new();
        let mut at = Some(i);
        while let Some(p) = at {
            if chain.len() >= tests.len() {
                return None;
            }
            chain.push(tests[p]["data"]["name"].as_js_str());
            at = parents[p];
        }
        let mut full = JsString::new();
        for (index, part) in chain.into_iter().rev().enumerate() {
            if index != 0 {
                full.push_str(" > ");
            }
            if let Some(part) = part {
                full.push_js(part);
            }
        }
        let name = unique(&mut used, &full, &d["line"]);
        let outcome = if d.get("skip").is_some() || d.get("todo").is_some() {
            "skip"
        } else if e["type"] == "test:pass" || details["error"]["failureType"] == "subtestsFailed" {
            "pass"
        } else {
            "fail"
        };
        failed |= outcome == "fail";
        skipped &= outcome == "skip";
        let location = if d["line"].is_null() {
            Value::Null
        } else {
            object! {"line"=>d["line"].clone(),"column"=>d["column"].as_i64().unwrap_or(1)}
        };
        checks.push(object!{"fullName"=>name,"outcome"=>outcome,"durationMs"=>details.get("duration_ms").cloned().unwrap_or(Value::Int(0)),"location"=>location});
    }
    let outcome = if failed {
        "fail"
    } else if skipped && !checks.is_empty() {
        "skip"
    } else {
        "pass"
    };
    Some(
        object! {"project"=>"","path"=>path,"outcome"=>outcome,"durationMs"=>wrapper["details"]["duration_ms"].clone(),"checks"=>checks},
    )
}
