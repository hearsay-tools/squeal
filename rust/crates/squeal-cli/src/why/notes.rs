//! Optional provenance below the known state.
use super::{text::*, *};
pub(super) fn changes(lines: &mut Vec<String>, d: &Value) {
    let capped = |len: usize, total: i64, what: &str| {
        if total > len as i64 {
            format!(" (first {len} of {total} {what})")
        } else {
            String::new()
        }
    };
    if let Some(v) = d.get("changedSince") {
        let paths = array(&v["paths"]);
        let cap = capped(paths.len(), n(&v["total"]), "paths");
        let names = paths
            .iter()
            .map(|p| {
                let revs = array(&p["revisions"]);
                let count = n(&p["revisionCount"]);
                let nums = revs
                    .iter()
                    .map(|r| n(r).to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{} (revision{} {nums}{})",
                    str_of(&p["path"]),
                    if count == 1 { "" } else { "s" },
                    capped(revs.len(), count, "revisions")
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "  Changed since revision {}{cap}: {names}",
            n(&v["revision"])
        ))
    }
    if let Some(paths) = d["changesInClosure"].as_array() {
        if paths.is_empty() {
            lines.push(
                "  None of the files changed here since this session started are in its imports"
                    .into(),
            )
        } else {
            let mut list = paths
                .iter()
                .take(3)
                .map(str_of)
                .collect::<Vec<_>>()
                .join(", ");
            if paths.len() > 3 {
                list.push_str(&format!(" and {} more", paths.len() - 3))
            }
            lines.push(format!(
                "  Its imports include files changed here since this session started: {list}"
            ))
        }
    }
}
pub(super) fn notes(lines: &mut Vec<String>, d: &Value) {
    let its_log = |v: &Value| {
        format!(
            "    Its log: {}",
            v["logDir"].as_str().unwrap_or("run record pruned")
        )
    };
    if let Some(r) = d.get("replacedAtKey") {
        lines.push(format!("  Result at key {}: replaced by run {} in {} at {}; the result and errors stored there are that run's, not those behind this state",short(&r["key"]),str_of(&r["runId"]),where_run(d,r),timestamp(&r["recordedAt"])));
        lines.push(its_log(r))
    }
    if let Some(h) = d.get("heldFailure") {
        let p = &h["provenance"];
        lines.push(format!(
            "  Inherited FAIL from {} at {}, being confirmed",
            where_run(d, p),
            commit(&p["commit"])
        ))
    }
    if let Some(f) = d.get("flaky") {
        let fresh = if f["noEarlierPass"].as_bool() == Some(true) {
            "; no pass at these inputs is on record before the FAIL, so the flakiness may be new with the changed files it reads"
        } else {
            ""
        };
        lines.push(format!(
            "  Flaky: {} -> {} under the same tracked inputs{fresh} (key {}, {})",
            str_of(&f["from"]).to_uppercase(),
            str_of(&f["to"]).to_uppercase(),
            short(&f["key"]),
            timestamp(&f["at"])
        ));
        if let Some(msg) = f["failure"].as_str()
            && !array(&d["replacedFailures"])
                .iter()
                .any(|r| r["failure"]["key"] == f["key"])
        {
            lines.push(format!("    the FAIL it replaced: {msg}"))
        }
        lines.push("    A file a test reads that Squeal does not track can differ between the two runs; `inputs` in squeal.config.json declares such a file.".into())
    }
    if let Some(r) = d.get("rerunFirstFailure")
        && r["failure"] != d["knownState"]["summary"]
        && r["failure"] != d["flaky"]["failure"]
    {
        lines.push(format!(
            "  First error, before its re-run (run {}, key {}): {}",
            str_of(&r["runId"]),
            short(&r["key"]),
            str_of(&r["failure"])
        ));
        lines.push(its_log(r))
    }
}
