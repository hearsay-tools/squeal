//! Text is rendered from the same D7 report as --json. Round only for display.
use super::{Io, Value, list, number, strings, text};

fn reason(s: &str) -> &str {
    match s {
        "not-counted" => "not counted: it is inside code that does not parse",
        "no-loader" => "no test Squeal runs loads its file",
        "not-finished" => "a test file that loads it did not finish in the budget",
        "no-record" => "no coverage record of its file's bytes now",
        "not-joined" => "its coverage could not be matched to it",
        "test-failed" => "a selected test failed",
        "skipped" => "a test file that loads it skipped a test",
        "left-out" => "a test file that loads it is in a check group this run left out",
        "not-prepared" => {
            "a test file that loads it did not run: its node:test entry's prepare did not pass, or the base does not declare it"
        }
        "in-container" => {
            "a test file that loads it runs in a container target, which the gate does not run"
        }
        "too-large" => "over complexity.maxFileBytes, not counted",
        "parse-error" => "does not parse, so a changed function can be hidden in it",
        "unsupported" => "not a regular file, not counted",
        "base-commit" => "its base commit is not the merge base",
        "body-hash" => "the changed function of that name has another body hash",
        "no-function" => "no changed function has that path and name",
        _ => s,
    }
}
pub(super) fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn header(v: &Value) -> String {
    let base = &v["base"];
    let n = list(&v["functions"]).len();
    let what = if n == 0 {
        "No function changed".into()
    } else {
        plural(n, "changed function")
    };
    let mut states = Vec::new();
    for k in ["violation", "incomplete", "skipped", "accepted", "pass"] {
        if let Some(n) = v["counts"][k].as_i64().filter(|&n| n > 0) {
            states.push(if k == "violation" {
                plural(n as usize, k)
            } else {
                format!("{n} {k}")
            })
        }
    }
    let uncounted = list(&v["uncounted"]).len();
    if uncounted > 0 {
        states.push(format!("{} not counted", plural(uncounted, "path")))
    }
    let unused = list(&v["exceptions"]["unused"]).len();
    if unused > 0 {
        states.push(format!("{} unused", plural(unused, "exception")))
    }
    let tally = if states.is_empty() {
        String::new()
    } else {
        format!(": {}", states.join(", "))
    };
    let scope = &v["scope"];
    let mut verdict = text(&v["verdict"]).to_owned();
    let groups = list(&scope["leftOut"]);
    if list(&scope["groups"]).is_empty() || scope["noTestFilesInScope"].as_bool() == Some(true) {
        verdict.push_str(" (0 test groups in scope");
        if !groups.is_empty() {
            verdict.push_str(&format!(
                "; groups left out: {}",
                groups
                    .iter()
                    .map(|g| format!("{} ({})", text(&g["name"]), text(&g["at"])))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
        verdict.push_str("; add --group <name>, use --narrow, or set gate.groups)");
    }
    let mut out = format!(
        "Code gate: {verdict}. {what} against {} (merge base {}){tally}.",
        text(&base["ref"]),
        &text(&base["commit"])[..8]
    );
    for g in groups {
        let n = number(&g["selected"]) as usize;
        if n > 0 {
            let (load, them) = if n == 1 {
                ("loads", "it")
            } else {
                ("load", "them")
            };
            out.push_str(&format!(
                " {} ({}) did not run: {} {load} changed code; add {} to run {them}.",
                text(&g["name"]),
                text(&g["at"]),
                plural(n, "test file"),
                text(&g["add"])
            ))
        }
    }
    if let Some(n) = scope["narrowed"].as_i64() {
        out.push_str(&format!(
            " --narrow left out {} in scope; drop --narrow to run them.",
            plural(n as usize, "other selected test file")
        ))
    }
    for f in list(&scope["leftOutFailures"]) {
        out.push_str(&format!(" A left-out test file fails in the stores at this head, not run here: {} (--group {} runs it).",text(&f["path"]),text(&f["group"])))
    }
    let omitted = list(&v["omitted"]).len();
    if omitted > 0 {
        out.push_str(&format!(
            " {omitted} left out as moved or unchanged; --json lists them."
        ))
    }
    out
}
fn score(n: f64, limit: f64) -> String {
    if n.fract() != 0. {
        for digits in 1..=3 {
            let shown = format!("{n:.digits$}");
            if shown
                .parse::<f64>()
                .is_ok_and(|v| (v > limit) == (n > limit))
            {
                return shown;
            }
        }
    }
    n.to_string()
}
fn function(f: &Value, policy: &Value) -> String {
    let mut measures = format!("CC {}", number(&f["complexity"]));
    let limit = number(&policy["complexityThreshold"]);
    if number(&f["complexity"]) > limit {
        measures.push_str(&format!(" over {limit}"))
    }
    if !f["crap"].is_null() {
        let limit = number(&policy["crapThreshold"]);
        let n = number(&f["crap"]);
        measures.push_str(&format!(
            ", coverage {}%, CRAP {}",
            (100. * number(&f["coverage"]["share"])).round(),
            score(n, limit)
        ));
        if n > limit {
            measures.push_str(&format!(" over {limit}"))
        }
    }
    let mut state = text(&f["state"]).to_owned();
    if let Some(gap) = f["gap"].as_str() {
        state.push_str(&format!(": {}", reason(gap)))
    }
    if state == "skipped" {
        state.push_str(": its file is in coverage.exclude")
    }
    for u in list(&f["exceptions"]) {
        let e = &u["entry"];
        let what = format!("{} {} exception", text(&e["kind"]), text(&e["measure"]));
        if f["state"] == "accepted" && u["outcome"] == "covers" {
            state.push_str(&format!(": {what}, {}", text(&e["issue"])))
        }
        if f["state"] == "violation"
            && !matches!(text(&u["outcome"]), "covers" | "not-needed" | "incomplete")
        {
            state.push_str(&format!(
                "; {what} does not cover it: {}",
                text(&u["outcome"])
            ))
        }
    }
    format!(
        "  {}:{}  {}  {measures}: {state}",
        text(&f["path"]),
        number(&f["line"]),
        text(&f["qualifiedName"])
    )
}
pub fn format(v: &Value, args: &[String], io: &Io<'_>) -> String {
    let mut lines = vec![header(v)];
    for f in list(&v["functions"])
        .iter()
        .filter(|f| f["state"] != "pass")
    {
        lines.push(function(f, &v["base"]["policy"]))
    }
    for u in list(&v["uncounted"]) {
        lines.push(format!(
            "  {}: {}",
            text(&u["path"]),
            reason(text(&u["reason"]))
        ))
    }
    for u in list(&v["exceptions"]["unused"]) {
        let e = &u["entry"];
        lines.push(format!(
            "  {} {} exception for {} {}: unused: {}",
            text(&e["kind"]),
            text(&e["measure"]),
            text(&e["path"]),
            text(&e["qualifiedName"]),
            reason(text(&u["why"]))
        ))
    }
    for r in list(&v["runs"]) {
        for f in list(&r["failed"]) {
            lines.push(format!(
                "  {}: failed: {}",
                text(&f["path"]),
                strings(&f["tests"]).join("; ")
            ))
        }
        for path in strings(&r["notFinished"]) {
            lines.push(format!(
                "  {path}: did not finish in the {} s budget",
                number(&v["budget"]["seconds"])
            ))
        }
        for p in list(&r["prepare"])
            .iter()
            .filter(|p| p["outcome"] != "passed")
        {
            lines.push(format!(
                "  node:test entry {:?}: prepare {}: {} did not run",
                text(&p["project"]),
                text(&p["outcome"]),
                plural(list(&p["notRun"]).len(), "test file")
            ))
        }
        for c in list(&r["inContainer"]) {
            lines.push(format!(
                "  node:test entry {:?}: runs in container target {:?}: {} did not run",
                text(&c["project"]),
                text(&c["target"]),
                plural(list(&c["notRun"]).len(), "test file")
            ))
        }
        if let Some(reruns) = r["storedRerun"].as_object() {
            for (file, status) in reruns.iter() {
                lines.push(format!(
                    "  {file}: stored failure ran once more: {}",
                    text(&status["outcome"])
                ))
            }
        }
    }
    let cli = squeal_status::harness::status_command(
        io.env,
        &std::env::current_exe().unwrap_or_default(),
    );
    let args = args
        .iter()
        .map(|s| squeal_text::words::shell_word(&s.into()).to_string())
        .collect::<Vec<_>>()
        .join(" ");
    lines.push(format!("JSON report: {cli} code {args} --json"));
    lines.join("\n")
}

pub(super) fn closure_line(gap: &Value) {
    let files = list(&gap["files"]);
    let selected = files
        .iter()
        .filter(|f| f["selected"].as_bool() == Some(true))
        .map(|f| text(&f["path"]))
        .collect::<Vec<_>>();
    let n = selected.len();
    let verb = if n == 1 { "is" } else { "are" };
    let mut names = String::new();
    if n > 0 {
        names = format!(": {}", selected[..n.min(3)].join(", "));
    }
    if n > 3 {
        names.push_str(&format!(" and {} more", n - 3));
    }
    let mut line = format!(
        "squeal code: node-test project {}: {n} of {} with an incomplete static closure {verb} in this check{names}.",
        squeal_json::to_string(&gap["project"]),
        plural(files.len(), "test file")
    );
    let others = files.len() - n;
    if others != 0 {
        let (who, how) = if others == 1 {
            ("one does".into(), "it loads")
        } else {
            (format!("{others} do"), "they load")
        };
        line.push_str(&format!(" The gate selects test files by their static imports, so the other {who} not run for a changed path {how} only through a computed import() or require()."));
    }
    let what = if files.len() == 1 {
        "it".into()
    } else {
        format!("all {}", files.len())
    };
    eprintln!("{line} The --json report lists {what} in incompleteClosures.");
}
