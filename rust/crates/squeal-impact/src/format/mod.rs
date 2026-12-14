//! Text is a projection of exactly the same ordered v3 value as `--json`.
mod head;
mod lists;
mod proposals;
use crate::{items, number, share, text};
use squeal_json::Value;

type Lines = Vec<String>;

// Human output is a UTF-8 stream, unlike D9 JSON which escapes lone surrogates.
fn display(value: &Value) -> std::borrow::Cow<'_, str> {
    value
        .as_js_str()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default()
}

fn n(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}
fn yes(value: &Value) -> bool {
    value.as_bool() == Some(true)
}
fn plural(n: i64, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn files(n: i64) -> String {
    plural(n, "test file")
}
fn secs(s: f64) -> String {
    let seconds = if s < 10. {
        (s * 10.).round() / 10.
    } else {
        s.round()
    };
    format!("{} s", squeal_json::number(seconds))
}
fn pct(s: f64) -> String {
    if s > 0. && s < 0.005 {
        "<1%".into()
    } else {
        format!("{}%", squeal_json::number((s * 100.).round()))
    }
}
fn mechanism(key: &str) -> &str {
    match key {
        "declared" => "declared input",
        "runtimeRead" => "runtime read",
        "childProcess" => "child process",
        _ => key,
    }
}
fn state(key: &str) -> &str {
    match key {
        "loadedOnly" => "loaded only",
        "notLoaded" => "not loaded",
        "outside" => "outside the test's process",
        "noRecord" => "no record",
        _ => key,
    }
}
fn ordered(value: &Value) -> Vec<(&str, f64)> {
    let mut list: Vec<_> = value
        .as_object()
        .into_iter()
        .flat_map(|o| o.iter())
        .filter_map(|(k, v)| Some((k.as_str()?, number(v))))
        .collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list
}
fn coverage(value: &Value) -> String {
    let total = value
        .as_object()
        .into_iter()
        .flat_map(|o| o.iter())
        .map(|(_, v)| number(v))
        .sum();
    let mut list = ordered(value);
    list.retain(|(_, s)| *s > 0.);
    match list.as_slice() {
        [] => "none".into(),
        [("unknown", _)] => "called: unknown".into(),
        _ => list
            .iter()
            .map(|(k, s)| format!("{} {}", state(k), pct(share(*s, total))))
            .collect::<Lines>()
            .join(", "),
    }
}
fn routes(file: &Value) -> String {
    ordered(&file["mechanisms"])
        .into_iter()
        .map(|(k, s)| {
            let mut line = format!("{} {}", mechanism(k), secs(s));
            let alone = number(&file["exclusive"][k]);
            if alone > 0. {
                line.push_str(&format!(" (alone {})", secs(alone)));
            }
            line
        })
        .collect::<Lines>()
        .join(", ")
}

fn groups(r: &Value) -> Lines {
    let groups = items(&r["groups"]);
    if groups.is_empty() {
        return vec![];
    }
    let mut lines = vec!["Groups:".into()];
    for group in groups {
        let count = n(&group["testFiles"]);
        if count == 0 {
            continue;
        }
        let mut at = text(&group["at"]).to_owned();
        let auto = yes(&group["inSuite"]);
        if !auto {
            at.push_str(", not in the suite");
        }
        let mut line = format!(
            "  {} ({at}): {}, {}",
            text(&group["name"]),
            files(count),
            secs(number(&group["seconds"]))
        );
        if !r["window"].is_null() {
            let cost = secs(number(&group["editSeconds"]));
            if auto {
                line.push_str(&format!(
                    "; the window's edits re-ran {cost}, {}",
                    pct(number(&group["editShare"]))
                ));
            } else {
                line.push_str(&format!("; the window's edits would re-run {cost}"));
            }
        }
        lines.push(line);
    }
    lines
}
fn buckets(r: &Value) -> Lines {
    let mut lines = vec![];
    for b in items(&r["buckets"]) {
        let cost = number(&b["editSeconds"]);
        if cost <= 0. {
            continue;
        }
        if lines.is_empty() {
            lines.push("Routes, by the window's re-run seconds through each (a re-run with several routes counts under each; alone: through no other):".into());
        }
        let mut line = format!(
            "  {}: {}, {}",
            mechanism(text(&b["mechanism"])),
            secs(cost),
            pct(number(&b["editShare"]))
        );
        let exclusive = number(&b["exclusiveEditSeconds"]);
        if exclusive != 0. {
            line.push_str(&format!(
                "; alone {}, {}",
                secs(exclusive),
                pct(number(&b["exclusiveEditShare"]))
            ));
        }
        lines.push(line);
        for o in items(&b["observers"]) {
            lines.push(format!(
                "    {} {}: {}, {}, {}",
                text(&o["mode"]),
                display(&o["group"]),
                files(n(&o["testFiles"])),
                secs(number(&o["editSeconds"])),
                pct(number(&o["editShare"]))
            ));
        }
    }
    lines
}

fn simulation(sim: &Value) -> Lines {
    let spec = &sim["spec"];
    let mut flags = vec![];
    for cut in items(&spec["cuts"]) {
        let to = cut["to"]
            .as_str()
            .map(|s| format!(":{s}"))
            .unwrap_or_default();
        flags.push(format!("--cut {}{to}", text(&cut["from"])));
    }
    for input in items(&spec["withoutInputs"]) {
        flags.push(format!("--without-input {}", text(input)));
    }
    for group in items(&spec["groups"]) {
        flags.push(format!(
            "--group {}={}",
            text(&group["name"]),
            text(&group["at"])
        ));
    }
    let mut lines = vec![format!(
        "Simulation of {}, applied together:",
        flags.join(" ")
    )];
    for (what, key) in [
        ("the window's re-run seconds", "windowSeconds"),
        ("of them at the edit", "editMomentSeconds"),
    ] {
        let b = number(&sim["before"][key]);
        let a = number(&sim["after"][key]);
        let s = number(&sim["saved"][key]);
        let verb = if s < 0. { "adds" } else { "saves" };
        let fraction = if b == 0. {
            String::new()
        } else {
            format!(" ({})", pct(share(s.abs(), b)))
        };
        lines.push(format!(
            "  {what}: {} -> {}, {verb} {}{fraction}",
            secs(b),
            secs(a),
            secs(s.abs())
        ));
    }
    lines.push(format!(
        "  {} no longer re-run on some edit; saved seconds by coverage: {}",
        files(n(&sim["testFiles"])),
        coverage(&sim["byCoverage"]["windowSeconds"])
    ));
    let top = items(&sim["topFiles"])
        .iter()
        .take(5)
        .map(|f| {
            format!(
                "{} {} ({})",
                display(&f["path"]),
                secs(number(&f["savedEditSeconds"])),
                files(n(&f["testFiles"]))
            )
        })
        .collect::<Lines>();
    if !top.is_empty() {
        lines.push(format!("  most saved on edits of: {}", top.join(", ")));
    }
    lines
}

/// Human rendering of an available v3 answer. The CLI supplies its UTC day formatter.
pub fn format_report(r: &Value, command: &str, day: fn(i64) -> String) -> String {
    let proposals = proposals::lines(r);
    if !yes(&r["history"]) {
        return format!("{}\n", proposals.join("\n"));
    }
    let mut lines = head::lines(r, command, day);
    let cuts = if !r["simulation"].is_null() {
        simulation(&r["simulation"])
    } else if r["named"].is_null() {
        lists::cuts(r)
    } else {
        vec![]
    };
    for section in [groups(r), buckets(r), cuts, lists::sources(r), proposals] {
        if !section.is_empty() {
            lines.push(String::new());
            lines.extend(section);
        }
    }
    format!(
        "{}\n\nFor a code-aware audit and refactoring plan, run /squeal:optimize.\n",
        lines.join("\n")
    )
}
