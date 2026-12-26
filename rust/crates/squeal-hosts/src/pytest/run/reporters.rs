//! xdist's controller loads the plugin before launching the workers. Each
//! process appends its own ordered stream, including its start and session.
use squeal_json::{JsString, Value};
use std::collections::{BTreeMap, BTreeSet};

// A legacy event without a pid cannot establish a second reporter. But a
// missing start must not hide a second process identified by its phases.
pub(super) fn multiple(events: &[Value]) -> bool {
    let mut started = false;
    let mut first = None;
    for event in events {
        match event["type"].as_str() {
            Some("start") if started => return true,
            Some("start") => started = true,
            Some("phase" | "session" | "collect") => {}
            _ => continue,
        }
        if let Some(pid) = event["pid"].as_i64()
            && *first.get_or_insert(pid) != pid
        {
            return true;
        }
    }
    false
}

/// The ordered reports must be identical, including duration and diagnostic.
/// Compare before joining so neither process can fill a hole in the other.
fn same_report(a: &Value, b: &Value) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return false;
    };
    a.iter()
        .filter(|(k, _)| *k != "pid")
        .eq(b.iter().filter(|(k, _)| *k != "pid"))
}

fn agree(a: &[&Value], b: &[&Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_report(a, b))
}

/// Keep one copy only when every item has two complete, agreeing sources.
/// A restarted worker, a second worker on the same item, or a torn log
/// cannot be identified as a single whole run.
pub(super) fn controller_reports<'a>(
    events: &'a [Value],
    items: &[Value],
    phases: &mut BTreeMap<&JsString, Vec<&Value>>,
) -> Option<Vec<&'a Value>> {
    let mut controller = None;
    let mut collectors = BTreeMap::new();
    let mut starts = BTreeSet::new();
    let mut active = BTreeSet::new();
    for event in events {
        match event["type"].as_str() {
            Some("start") => {
                let pid = event["pid"].as_i64()?;
                if *controller.get_or_insert(pid) != pid {
                    collectors.insert(pid, Vec::new());
                }
                active.insert(pid);
                if !starts.insert(pid) {
                    return None;
                }
            }
            Some("collect") if event["outcome"] == "failed" => {
                let pid = event["pid"].as_i64()?;
                if !active.contains(&pid) {
                    return None;
                }
                collectors.get_mut(&pid)?.push(event);
            }
            Some("phase") if !active.contains(&event["pid"].as_i64()?) => return None,
            Some("session") if !active.remove(&event["pid"].as_i64()?) => return None,
            Some("collected") if event["items"].as_array().map(Vec::as_slice) != Some(items) => {
                return None;
            }
            _ => {}
        }
    }
    let controller = controller?;
    if !active.is_empty() || items.len() != phases.len() {
        return None;
    }
    // Every worker collects the whole suite, unlike phases, which come
    // from one worker and the controller. An absent copy is a disagreement.
    let mut workers = collectors.into_values();
    let failures = workers.next()?;
    if !workers.all(|other| agree(&failures, &other)) {
        return None;
    }
    let mut seen = BTreeSet::new();
    for item in items {
        let id = item["nodeid"].as_js_str()?;
        if !seen.insert(id) {
            return None;
        }
    }
    for id in seen {
        let reports = phases.get_mut(id)?;
        let (main, worker): (Vec<_>, Vec<_>) = reports
            .iter()
            .copied()
            .partition(|p| p["pid"] == controller);
        let pid = worker.first()?["pid"].as_i64()?;
        if worker.iter().any(|e| e["pid"] != pid) || !agree(&main, &worker) {
            return None;
        }
        *reports = main;
    }
    Some(failures)
}
