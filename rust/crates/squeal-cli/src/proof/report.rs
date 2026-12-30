use super::{list, text};
use squeal_json::Value;
use std::path::Path;
pub fn rerun(words: &[String], flag: &str, extra: Vec<String>) -> String {
    let mut out = vec!["squeal proof".to_owned()];
    for w in words {
        if w == "--json" {
            continue;
        }
        out.push(squeal_text::words::shell_word(&w.into()).to_string());
    }
    for word in extra {
        out.push(flag.into());
        out.push(squeal_text::words::shell_word(&word.into()).to_string())
    }
    out.join(" ")
}
fn short(sha: &Value) -> &str {
    &text(sha)[..9]
}
fn number(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn seconds(v: &Value) -> String {
    format!("{:.1} s", number(v) as f64 / 1000.)
}
fn paths(v: &Value) -> String {
    crate::code_gate::strings(v).join(", ")
}
fn side(v: &Value) -> String {
    if v.is_null() {
        return "none".into();
    }
    let (tests, code) = (short(&v["tests"]), short(&v["code"]));
    let mut s = if tests == code {
        format!("the test and code at {code}")
    } else {
        format!("the test at {tests} over the code at {code}")
    };
    if !list(&v["with"]).is_empty() {
        s.push_str(&format!(
            ", with {} at {tests} as test code",
            paths(&v["with"])
        ))
    }
    s
}
fn end(v: &Value) -> String {
    let mut s = match text(&v["end"]) {
        "prepare" => "prepare failed".into(),
        "unknown" => {
            let why = text(&v["reason"]);
            if why.starts_with("not run") {
                why.into()
            } else {
                format!("unknown ({why})")
            }
        }
        how => how.to_owned(),
    };
    match text(&v["from"]) {
        "store" => s.push_str(", stored result"),
        "run" => s.push_str(&format!(
            ", run by this command, not stored ({})",
            text(&v["notStored"])
        )),
        _ => (),
    }
    let n = number(&v["runs"]);
    if n > 1 {
        s.push_str(&format!(", {n} runs"))
    }
    s
}
fn conditions(v: &Value) -> String {
    let c = &v["conditions"];
    let mut words = vec![];
    for e in list(&c["env"]) {
        words.push(format!(
            "--env {}={}",
            text(&e["name"]),
            e["value"].as_str().unwrap_or(" (unset)")
        ))
    }
    for w in list(&c["without"]) {
        words.push(format!(
            "--without {} ({})",
            text(&w["path"]),
            if w["where"] == "home" {
                "own HOME"
            } else {
                "hidden in the checkout"
            }
        ))
    }
    for k in list(&c["homeKeep"]) {
        words.push(format!("--home-keep {} (copied into own HOME)", text(k)))
    }
    let mut notes = vec![];
    if !words.is_empty() {
        notes.push(format!("Conditions on both sides: {}.", words.join(", ")))
    }
    let n = number(&v["repeat"]);
    if n > 1 {
        notes.push(format!(
            "Repeat {n}: red up to {n} runs to its first failure, green {n} runs."
        ))
    }
    notes.join(" ")
}
fn file_lines(lines: &mut Vec<String>, v: &Value, f: &Value, cwd: &Path, root: &Path) {
    let base = short(&v["base"]);
    let path = text(&f["path"]);
    let word = crate::code::path_word(cwd, root, path);
    let imports = &f["changedImports"];
    let new_test = v["case"] == "source" && imports.is_null() && f["red"]["end"] != "unknown";
    let why = f["reason"]
        .as_str()
        .map_or(String::new(), |r| format!(" ({r})"));
    let mut line = format!("{path}: {}{why}", text(&f["verdict"]));
    if new_test && f["verdict"] == "proven" {
        line.push_str(&format!(": the new test fails on the old code. This is not the file's result at {base}; that is `squeal status --at {base} {word} --run`"))
    }
    lines.push(line);
    lines.push(format!("  red: {}", end(&f["red"])));
    for failure in list(&f["red"]["failures"]) {
        lines.push(format!(
            "  {} [{}]",
            text(&failure["test"]),
            text(&failure["kind"])
        ));
        lines.extend(text(&failure["text"]).lines().map(|s| format!("    {s}")));
    }
    if new_test && f["verdict"] != "proven" {
        lines.push(format!("  red is the test at {} over the code at {base}, not the file's own result at {base}; that is `squeal status --at {base} {word} --run`.", short(&v["head"])))
    }
    let unsettled = list(&imports["unsettled"])
        .iter()
        .map(|p| {
            if list(&imports["read"]).contains(p) {
                format!("{} (the test read it)", text(p))
            } else {
                text(p).into()
            }
        })
        .collect::<Vec<_>>();
    if !unsettled.is_empty() {
        lines.push(format!(
            "  changed files neither --with nor --source names: {}",
            unsettled.join(", ")
        ))
    }
    if !list(&imports["sources"]).is_empty() {
        lines.push(format!(
            "  product code by --source, {}: {}",
            if v["case"] == "source" {
                "compared".to_owned()
            } else {
                format!("at {} on both sides", short(&v["head"]))
            },
            paths(&imports["sources"])
        ))
    }
    if f["green"].is_null() {
        let now = format!("`squeal status {word}` gives its result now.");
        lines.push(match text(&f["red"]["end"]) {
            "pass"=>format!("  green: not run. Red passed, so this proof says nothing about HEAD; {now}"),
            "unknown"=>format!("  green: not run ({})",text(&f["greenNotRun"])),
            _=>format!("  green: not run. Red failed for another reason, so this proof shows neither that the test catches the change nor its result at HEAD; {now}"),
        });
    } else {
        lines.push(format!("  green: {}", end(&f["green"])))
    }
    if let Some(why) = f["controlNotRun"].as_str() {
        lines.push(format!("  without the conditions: not run ({why})"))
    }
    if let Some(reading) = f["controlReading"].as_str() {
        let how = end(&f["control"]);
        lines.push(if reading == "not known" {
            format!("  without the conditions: {how}; not known whether red needs the conditions")
        } else {
            format!("  {reading} (without them: {how})")
        })
    }
}
pub fn format(v: &Value, cwd: &Path, root: &Path) -> String {
    let base = short(&v["base"]);
    let head = short(&v["head"]);
    let times = &v["checkoutMs"];
    let checkouts = [
        ("red", "red"),
        ("control", "red without the conditions"),
        ("green", "green"),
    ]
    .into_iter()
    .filter(|(k, _)| !times[*k].is_null())
    .map(|(k, label)| format!("{label} {}", seconds(&times[k])))
    .collect::<Vec<_>>()
    .join(", ");
    let mut lines = vec![
        format!(
            "squeal proof (case {}): base {base}, HEAD {head}",
            v["case"].as_str().unwrap_or("not decided")
        ),
        format!(
            "Red: {}. Green: {}; checkouts: {checkouts}.",
            side(&v["red"]),
            side(&v["green"])
        ),
    ];
    if !list(&v["green"]["source"]).is_empty() {
        lines.push(format!(
            "Product code by --source, compared as source: {}.",
            paths(&v["green"]["source"])
        ))
    }
    for p in list(&v["withUnused"]) {
        lines.push(format!(
            "Warning: --with {}: no named test imports it at {head}.",
            text(p)
        ))
    }
    for p in list(&v["sourceUnused"]) {
        lines.push(format!(
            "Warning: --source {}: not a changed file between {base} and HEAD; it settles nothing.",
            text(p)
        ))
    }
    let words = conditions(v);
    if !words.is_empty() {
        lines.push(words)
    }
    let dirty = list(&v["dirty"]);
    if !dirty.is_empty() {
        let mut shown = dirty
            .iter()
            .take(5)
            .map(text)
            .collect::<Vec<_>>()
            .join(", ");
        if dirty.len() > 5 {
            shown.push_str(&format!(" and {} more", dirty.len() - 5))
        }
        lines.push(format!(
            "This proves the committed HEAD {head}, not the uncommitted change to {shown}."
        ))
    }
    for file in list(&v["files"]) {
        file_lines(&mut lines, v, file, cwd, root)
    }
    let counts = super::verdict::VERDICTS
        .map(|k| format!("{} {k}", number(&v["counts"][k])))
        .join(", ");
    let n = number(&v["runs"]);
    lines.push(format!(
        "{counts}; {n} run{} ({} of the {} s budget)",
        if n == 1 { "" } else { "s" },
        seconds(&v["usedMs"]),
        number(&v["timeoutSeconds"])
    ));
    if let Some(cmd) = v["rerun"].as_str() {
        lines.push(format!(
            "{} not run (budget). A rerun that fits: {cmd}",
            number(&v["notRun"])
        ))
    }
    if let (Some(source), Some(with)) = (v["sourceRerun"].as_str(), v["withRerun"].as_str()) {
        lines.push(format!("Squeal does not tell test code from product code. If they are product code, rerun: {source}"));
        lines.push(format!("If they are test code, rerun: {with}"));
        lines.push("Or name each file with --source (product code, taken from each side's code version) or --with (test code, copied from the test version).".into());
    }
    lines.join("\n")
}

// Build the longer invocation from the original (cwd-relative) arguments.
pub fn longer(a: &super::Args) -> String {
    let mut words = a.files.clone();
    words.extend(["--base".into(), a.base.clone()]);
    if let Some(case) = &a.case {
        words.extend(["--case".into(), case.clone()]);
    }
    for (name, value) in &a.env {
        words.extend([
            "--env".into(),
            format!("{name}={}", value.as_deref().unwrap_or_default()),
        ]);
    }
    let repeat = if a.repeat > 1 {
        vec![a.repeat.to_string()]
    } else {
        vec![]
    };
    for (flag, values) in [
        ("--without", &a.without),
        ("--home-keep", &a.keep),
        ("--repeat", &repeat),
        ("--with", &a.with),
        ("--source", &a.source),
        ("--red-error", &a.red_errors),
    ] {
        for value in values {
            words.extend([flag.into(), value.clone()]);
        }
    }
    let seconds = (a.timeout.min(i32::MAX as i64) + 29) / 30 * 60;
    rerun(&words, "--timeout", vec![seconds.to_string()])
}
