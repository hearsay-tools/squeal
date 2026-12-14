use super::*;

fn stale(s: &Value, command: &str, day: fn(i64) -> String) -> String {
    let mut parts = vec![];
    for (count, thing) in [
        (n(&s["closures"]), "closure"),
        (n(&s["walks"]), "import walk"),
        (n(&s["coverage"]["testFiles"]), "coverage record"),
    ] {
        if count > 0 {
            let verb = if count == 1 { "uses" } else { "use" };
            parts.push(format!("{} {verb} the newest stored {thing}", files(count)));
        }
    }
    let missing = if s["coverage"].is_null() {
        "closure or walk"
    } else {
        "closure, walk or coverage record"
    };
    let oldest = day(n(&s["oldestAt"]));
    let newest = day(n(&s["newestAt"]));
    let span = if oldest == newest {
        format!("stored on {oldest}")
    } else {
        format!("stored from {oldest} to {newest}")
    };
    format!(
        "Stale: this worktree has no {missing} at its current inputs for some test files, so {}, {span}; {command} start or {command} warmup refreshes them.",
        parts.join(" and ")
    )
}
fn coverage_lines(r: &Value, lines: &mut Lines) {
    let count = n(&r["stale"]["coverage"]["testFiles"]);
    let older = format!(
        "{} read the newest coverage record stored at older inputs, a proxy: the code may have changed since",
        files(count)
    );
    if r["coverage"] == "off" {
        let off = if count > 0 {
            format!(
                "Coverage is off; {older}. Called, loaded only and not loaded come from those records."
            )
        } else {
            "Coverage is off, so called reads unknown: Squeal cannot tell which of these tests call the file; the route mechanisms are a proxy.".into()
        };
        lines.push(off);
        return;
    }
    let missing = items(&r["proposals"])
        .iter()
        .find(|p| p["kind"] == "records")
        .map_or(0, |p| n(&p["testFiles"]));
    let source = if count > 0 {
        format!("Coverage: {older}.")
    } else if r["coverageSource"] != "current" {
        "Coverage: on, and no test file has a record yet, so its pairs read no record.".into()
    } else if missing > 0 {
        format!(
            "Coverage: on, read from available records at current inputs ({} without a record).",
            files(missing)
        )
    } else if n(&r["suite"]["withoutSeconds"]) > 0 || r["suite"]["testFiles"] == 0 {
        "Coverage: on, read from available records at current inputs.".into()
    } else {
        "Coverage: on, read from each test file's record at its current inputs.".into()
    };
    lines.push(source);
    for runner in items(&r["unmeasured"]) {
        lines.push(format!(
            "{} gives no coverage records: its pairs read unknown.",
            text(runner)
        ));
    }
}
pub(super) fn lines(r: &Value, command: &str, day: fn(i64) -> String) -> Lines {
    let suite = &r["suite"];
    let w = &r["window"];
    let count = files(n(&suite["testFiles"]));
    let seconds = secs(number(&suite["seconds"]));
    let left = n(&suite["leftOut"]);
    let manual = if left == 0 {
        String::new()
    } else {
        format!("; {} of manual groups left out", files(left))
    };
    let mut lines = vec![format!(
        "Impact: what edits of each file re-run, of {count} and {seconds} recorded{manual}."
    )];
    if w.is_null() {
        lines.push("Edits: none recorded of files this worktree has (watch revisions in which HEAD did not move).".into());
    } else {
        let from = day(n(&w["from"]));
        let to = day(n(&w["to"]));
        let all = secs(number(&w["rerunSeconds"]));
        let edit = secs(number(&w["editMomentSeconds"]));
        lines.push(format!("Edits: {} from {from} to {to}, every worktree's watch revisions in which HEAD did not move, of files this worktree has; they re-ran {all} in all, {edit} of it at the edit.",n(&w["edits"])));
    }
    if !r["stale"].is_null() {
        lines.push(stale(&r["stale"], command, day));
    }
    let absent = n(&r["absent"]);
    if absent > 0 {
        let verb = if absent == 1 { "is" } else { "are" };
        lines.push(format!("{} with no bytes in this worktree {verb} left out of the lists: files of other worktrees or commits, or paths tests look for at run time.",plural(absent,"path")));
    }
    if !yes(&r["edges"]) {
        lines.push("Import walks are not stored yet, so no import cut applies and setup files are not listed.".into());
    }
    match n(&suite["withoutClosure"]) {
        0 => {},
        1 => lines.push("1 test file has no import closure Squeal trusts at its current inputs, so its reach is not counted; its next run stores one.".into()),
        num => lines.push(format!("{num} test files have no import closure Squeal trusts at their current inputs, so their reach is not counted; their next runs store them.")),
    }
    let gap = n(&r["notRecorded"]);
    if gap > 0 {
        lines.push(format!("{} read import, path not recorded yet: Squeal stored no complete walk of their test files' imports at the current inputs, so no import cut removes them; the daemon stores one when it reads those imports again.",plural(gap,"pair")));
    }
    coverage_lines(r, &mut lines);
    lines
}
