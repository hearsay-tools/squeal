//! Human lint details and the independent transition/current verdict of `--changed`.
use squeal_code::words::plural;
use squeal_json::Value;
use squeal_lint::{core::*, surface::*};
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn why(s: &str) -> &str {
    let s = s.split('\n').next().unwrap_or_default().trim();
    s.strip_suffix('.').unwrap_or(s)
}
fn check(f: &Value) -> LintCheckId {
    LintCheckId {
        path: text(&f["path"]).into(),
        tool: LintTool::parse(text(&f["tool"])).unwrap_or(LintTool::Eslint),
    }
}
fn stale(f: &Value) -> String {
    if f["stale"].as_bool() == Some(true) {
        format!(" ({LINT_STALE})")
    } else {
        String::new()
    }
}
fn findings(count: Option<i64>) -> String {
    match count {
        None => "findings no longer stored".into(),
        Some(0) => "no findings".into(),
        Some(n) => plural(n, "finding"),
    }
}
fn at(v: &Value) -> String {
    v.as_i64()
        .map(|n| format!(" at revision {n}"))
        .unwrap_or_default()
}
fn pending(f: &Value, rev: &Value, detail: bool) -> String {
    if f["outcome"] == "unknown" {
        return format!(
            "unknown: {}",
            why(f["reason"].as_str().unwrap_or("not linted"))
        );
    }
    if let Some(reason) = f["reason"].as_str() {
        let then = if detail && let Some(l) = f["findings"].as_array() {
            format!(" ({} then)", findings(Some(l.len() as i64)))
        } else {
            String::new()
        };
        return format!("pending: {}{}{then}", why(reason), at(rev));
    }
    let since = match rev.as_i64() {
        Some(r) => format!("changed since revision {r}, "),
        None if detail => String::new(),
        None => "changed since, ".into(),
    };
    format!("pending: {since}not linted yet")
}
fn entry(f: &Value) -> String {
    let read = |k: &str| {
        list(&f[k])
            .iter()
            .filter_map(LintFinding::from_json)
            .collect::<Vec<_>>()
    };
    let added = read("added");
    let kind = LintChangeKind::parse(text(&f["kind"])).unwrap();
    let revision = n(&f["revision"]);
    let line = lint_entry_line(&LintNewsEntry {
        check: check(f),
        findings: matches!(
            kind,
            LintChangeKind::FirstSeenFail | LintChangeKind::PassToFail
        )
        .then_some(added.len()),
        change: LintChange {
            kind,
            added,
            removed: read("removed"),
        },
        revision,
        stale: false,
    });
    let now = match f["outcome"].as_str() {
        None => "not linted".into(),
        Some("pending" | "unknown") => pending(f, &f["judgedAt"], false),
        Some(outcome) => format!(
            "{outcome}: {}, linted{}{}",
            findings(f["findings"].as_i64()),
            at(&f["judgedAt"]),
            stale(f)
        ),
    };
    format!("  {line}; at revision {revision}; now {now}")
}
pub(super) fn format(d: &Value) -> String {
    let mut lines = vec![];
    if let Some(s) = d["off"].as_str() {
        lines.push(lint_off_line(s));
    } else if let Some(s) = d["unreadable"].as_str() {
        lines.push(format!(
            "Lint: unknown: the lint store cannot be read: {}.",
            why(s)
        ));
    } else if let Some(s) = d["failed"].as_str() {
        lines.push(lint_failed_line(s));
    }
    lines.extend(list(&d["toolsOff"]).iter().map(|s| lint_off_line(text(s))));
    if let Some(entries) = d["entries"].as_array() {
        let files = plural(entries.len() as i64, "file");
        lines.push(match d["since"].as_str(){None=>"Lint: no session is registered in this worktree, so nothing changed since one started.".into(),Some("session")=>format!("Lint: {files} changed since this session started"),_=>format!("Lint: {files} changed since the oldest registered session started")});
        lines.extend(entries.iter().map(entry));
    } else {
        details(d, &mut lines);
    }
    lines.join("\n")
}
fn details(d: &Value, lines: &mut Vec<String>) {
    let files = list(&d["files"]);
    let fails = files.iter().filter(|f| f["outcome"] == "fail").count();
    let mut head = format!("Lint: {} with findings", plural(fails as i64, "file"));
    if let Some(paths) = d["paths"].as_array() {
        let names = paths.iter().map(text).collect::<Vec<_>>().join(", ");
        head.push_str(" in ");
        head.push_str(if names.is_empty() { "." } else { &names });
    }
    lines.push(head);
    if let Some(p) = d.get("linting") {
        lines.push(format!(
            "Linting, {} of {}.",
            n(&p["done"]),
            plural(n(&p["total"]), "file")
        ));
    }
    let mut others = vec![];
    for f in files {
        let subject = lint_subject(&check(f));
        if !matches!(f["outcome"].as_str(), Some("pass" | "fail")) {
            others.push(format!("  {subject}: {}", pending(f, &f["revision"], true)));
            continue;
        }
        let what = if f["outcome"] == "pass" {
            "no findings".into()
        } else {
            findings(f["findings"].as_array().map(|l| l.len() as i64))
        };
        let rev = if f["revision"].is_null() {
            String::new()
        } else {
            format!(", linted{}", at(&f["revision"]))
        };
        lines.push(format!("  {subject}: {what}{rev}{}", stale(f)));
        for item in list(&f["findings"]) {
            let rule = item["rule"]
                .as_js_str()
                .map(|s| format!("{s}  "))
                .unwrap_or_default();
            let msg = item["message"].as_js_str().unwrap().to_string_lossy();
            lines.push(format!(
                "    {}:{}  {:7}  {rule}{}",
                n(&item["line"]),
                n(&item["column"]),
                text(&item["severity"]),
                msg.split('\n').next().unwrap_or_default()
            ));
        }
    }
    if !others.is_empty() {
        lines.push("Not judged:".into());
        lines.extend(others);
    }
    for (key, head) in [
        (
            "notLinted",
            "Not linted (ESLint's config or the lint policy leaves them out):",
        ),
        (
            "waiting",
            "Not known yet (the first lint in this worktree has not finished):",
        ),
    ] {
        if !list(&d[key]).is_empty() {
            lines.push(head.into());
            lines.extend(list(&d[key]).iter().map(|p| format!("  {}", text(p))));
        }
    }
    if !d["paths"].is_null() {
        return;
    }
    let parts = ["pending", "stale", "unknown"]
        .into_iter()
        .filter(|k| n(&d[*k]) != 0)
        .map(|k| format!("{} {k}", n(&d[k])))
        .collect::<Vec<_>>();
    if !parts.is_empty() {
        lines.push(format!(
            "Not current in this worktree: {}.",
            parts.join(", ")
        ));
    }
    let unknown = list(&d["unknownFiles"]);
    if !unknown.is_empty() {
        lines.push("Unknown (lint.exclude in squeal.config.json leaves out files that should not be linted):".into());
        for f in unknown {
            lines.push(format!(
                "  {}: {}",
                lint_subject(&check(f)),
                why(f["reason"].as_str().unwrap_or("no reason recorded"))
            ));
        }
        let more = n(&d["unknown"]) - unknown.len() as i64;
        if more > 0 {
            lines.push(format!(
                "  and {more} more; `squeal lint <folder>` lists a folder's"
            ));
        }
    }
}
