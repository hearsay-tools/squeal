use super::*;
fn word(side: &Value) -> String {
    let state = text(&side["state"]);
    if let Some(reason) = side["setup"].as_str() {
        return format!("not run (the batch's setup failed: {reason})");
    }
    if let Some(reason) = side["reason"].as_str().or_else(|| side["pending"].as_str()) {
        return format!("{state} ({reason})");
    }
    if side["everySkipped"].as_bool() == Some(true) {
        return "pass (every test skipped)".into();
    }
    state.into()
}
fn detail(side: &Value, label: &str, at: &str) -> Option<String> {
    let origin = &side["origin"];
    let how = match origin["kind"].as_str()? {
        "own" => "run in this worktree".into(),
        "commit" => "run in the commit's worktree".into(),
        "ci" => "from CI's export".into(),
        "import" => format!("imported from CI at {}", short(&origin["commit"])),
        _ => format!(
            "run in worktree {}",
            text(&origin["worktreeId"])
                .chars()
                .take(8)
                .collect::<String>()
        ),
    };
    let was = if side["changedSince"].as_bool() == Some(true) {
        format!("the file as it was at {at}, without its changes since then; ")
    } else {
        String::new()
    };
    let failed = if side["state"] == "fail" {
        format!("{}; ", strings(&side["failed"]).join(", "))
    } else {
        String::new()
    };
    Some(format!("{label}: {was}{failed}{how}"))
}
fn short(v: &Value) -> &str {
    v.as_str().and_then(|s| s.get(..9)).unwrap_or("none")
}
fn change(file: &Value, at: &str) -> String {
    let a = &file["at"];
    let n = &file["now"];
    let parts = [detail(a, &format!("at {at}"), at), detail(n, "now", at)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let extra = if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join("; "))
    };
    if a["notSelected"].as_bool() == Some(true) {
        let why=match text(&a["closure"]){
            "complete"=>format!(": none of its inputs differs between {at} and the working tree, so this commit cannot change its result"),
            "incomplete"=>", but the static closure is incomplete; `--all-missing` runs it".into(),
            "dirty"=>", but uncommitted changes in the working tree may reach it; `--all-missing` runs it".into(),
            _=>", and its runner does not tell whether the static closure is complete; `--all-missing` runs it".into(),
        };
        return format!(
            "no result at {at}, not selected by the change{why}; now {}{extra}",
            word(n)
        );
    }
    format!("{} -> {}{extra}", word(a), word(n))
}
fn plural(n: i64) -> &'static str {
    if n == 1 { "" } else { "s" }
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn next(v: &Value, at: &str) -> String {
    let step = |s: &Value| format!("`{}` runs ", text(&s["command"]));
    let estimate = |s: &Value| {
        s["seconds"]
            .as_i64()
            .map(|t| format!(" (estimate {t} s)"))
            .unwrap_or_default()
    };
    let run = &v["run"];
    let all = &v["allMissing"];
    let files = n(&run["files"]);
    let total = n(&all["files"]);
    let extra = if files > 0 && total > 0 {
        format!(" that the change since {at} selects")
    } else {
        String::new()
    };
    let first = if files == 0 {
        format!("The change since {at} selects no file with no result there")
    } else {
        format!(
            "{}the {files} file{} with no result there{extra}{}",
            step(run),
            plural(files),
            estimate(run)
        )
    };
    if total == 0 {
        return format!("{first}.");
    }
    let what = if total == 1 {
        "the 1 file".into()
    } else {
        format!("all {total} files")
    };
    format!("{first}; {}{what}{}.", step(all), estimate(all))
}
fn file_lines(lines: &mut Vec<String>, v: &Value, at: &str, full: bool) {
    let files = list(&v["files"]);
    let named = !v["scope"].is_null() && !full;
    let mut groups: Vec<(String, Vec<&str>)> = vec![];
    let mut fixed = vec![];
    let mut shown = 0;
    for kind in ["pass -> fail", "fail -> pass", "unchanged", "unknown"] {
        if !named && kind == "unchanged" {
            continue;
        }
        for file in files.iter().filter(|f| f["change"] == kind) {
            let path = text(&file["path"]);
            let what = change(file, at);
            if !named && file["at"]["closure"] == "complete" {
                fixed.push(path)
            } else if named && shown < 20 || !named && kind != "unknown" {
                lines.push(format!("{path}: {what}"));
                shown += 1;
            } else if let Some((_, paths)) = groups.iter_mut().find(|(t, _)| t == &what) {
                paths.push(path)
            } else {
                groups.push((what, vec![path]))
            }
        }
    }
    groups.sort_by_key(|(_, p)| std::cmp::Reverse(p.len()));
    let mut folded = false;
    let sample = |paths: &[&str]| {
        if paths.len() <= 3 {
            paths.join(", ")
        } else {
            format!("{} and {} more", paths[..3].join(", "), paths.len() - 3)
        }
    };
    for (what, paths) in groups {
        let size = paths.len() as i64;
        if full || size <= 3 && !named {
            lines.extend(paths.iter().map(|path| format!("{path}: {what}")))
        } else {
            folded = true;
            let more = if named { " more" } else { "" };
            lines.push(format!(
                "{size}{more} test file{}: {what}: {}",
                plural(size),
                sample(&paths)
            ));
        }
    }
    if !fixed.is_empty() {
        let size = fixed.len() as i64;
        let its = if size == 1 { "its" } else { "their" };
        let head = format!(
            "{size} test file{} not selected: none of {its} inputs differs between {at} and the working tree, so this commit cannot change {its} result",
            plural(size)
        );
        if full {
            lines.push(head);
            lines.extend(fixed.iter().map(|p| format!("  {p}")))
        } else {
            lines.push(format!("{head}: {}", sample(&fixed)));
            folded |= size > 3;
        }
    }
    for p in strings(&v["unmatched"]) {
        lines.push(format!("no test file's closure holds {p}, at {at} or now"))
    }
    if folded {
        lines.push("`--full` lists every file; `--json` gives each file's states.".into())
    }
    let mut fresh = files.iter().filter(|f| !f["proof"].is_null());
    for f in fresh.by_ref().take(if full { usize::MAX } else { 3 }) {
        lines.push(format!(
            "{} is new since {at}: `{}` shows whether it fails on the code at {at}.",
            text(&f["path"]),
            text(&f["proof"])
        ))
    }
    let left = fresh.count();
    if left > 0 {
        lines.push(format!("{left} more test file{} new since {at}; `squeal proof <file> --base {at}` does the same for each.",if left==1{" is"}else{"s are"}))
    }
}
pub(super) fn format(call: &Call, v: &Value, now: f64) -> String {
    let at = call.short();
    let files = list(&v["files"]);
    let dirty = if v["dirty"].as_bool() == Some(true) {
        ", dirty"
    } else {
        ""
    };
    let mut lines = vec![format!(
        "squeal status --at {at}: {} test files at {at} against the working tree (HEAD {}{dirty}); one call is the whole comparison",
        files.len(),
        short(&v["head"])
    )];
    lines.push(match text(&v["now"]["kind"]){
        "daemon"=>format!("Now is this worktree's daemon at revision {}.",n(&v["now"]["revision"])),
        "unserved"=>format!("No daemon answers in this worktree ({}): now is not known.",text(&v["now"]["why"])),
        "setting up"=>"This worktree's daemon is still setting up (it starts or loads its configuration): now is not known yet.".into(),
        _=>"No daemon runs in this worktree: now is the stored results at the working tree's keys.".into(),
    });
    if let Some(ms) = v["checkoutMs"].as_i64() {
        let check = v["inputCheckMs"]
            .as_i64()
            .map(|t| format!(" (checked against the commit in {t} ms)"))
            .unwrap_or_default();
        lines.push(format!(
            "Keys at {at} from a temporary checkout, {:.1} s{check}.",
            ms as f64 / 1000.
        ))
    }
    if let Some(e) = v["failure"].as_str() {
        lines.push(format!("The checkout gave no keys: {e}"))
    }
    if let Some(path) = v["changed"].as_str() {
        let what = if v["changedBy"] == "git" {
            format!(
                "Git's checkout rules (.gitattributes) wrote {path} otherwise than {at} holds it"
            )
        } else {
            format!("The install changed the checkout ({path} differs from {at})")
        };
        lines.push(format!(
            "{what}, so its keys and results are not {at}'s and nothing from it is stored."
        ))
    }
    file_lines(&mut lines, v, at, call.args.full);
    let c = &v["counts"];
    let fixed = n(&v["notSelected"]["files"]);
    let mut summary = format!(
        "{} pass -> fail, {} fail -> pass, {} unchanged, {} unknown",
        n(&c["pass -> fail"]),
        n(&c["fail -> pass"]),
        n(&c["unchanged"]),
        n(&c["unknown"]) - fixed
    );
    if fixed > 0 {
        summary.push_str(&format!(", {fixed} not selected"))
    }
    let scope = &v["scope"];
    if !scope.is_null() {
        let count = files.len() as i64;
        let selects = scope["selects"].as_i64();
        let change = selects
            .map(|s| format!("the change selects {s} test file{} at {at}", plural(s)))
            .unwrap_or_else(|| "the change may select more".into());
        let them = if selects == Some(1) { "it" } else { "them" };
        summary.push_str(&format!(
            ", of {count} named test file{}; {change} (`{}`, without paths, compares {them})",
            plural(count),
            text(&scope["command"])
        ))
    }
    lines.push(summary);
    if !v["run"].is_null() {
        super::progress::lines(&mut lines, &v["run"], at);
    }
    let days = ((now - call.time) / 86_400_000.).floor() as i64;
    if now - call.time > 604_800_000.
        && files
            .iter()
            .filter(|f| f["at"]["state"] == "no result")
            .count()
            * 2
            > files.len()
    {
        lines.push(format!(
            "Results are kept 7 days; {at} is {days} days old, so most of its files have no result."
        ))
    }
    if !v["next"].is_null() {
        lines.push(next(&v["next"], at))
    }
    lines.join("\n")
}
