//! The queue report is separate from the comparison itself.
use super::*;
fn count(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or_default()
}
pub(super) fn lines(out: &mut Vec<String>, run: &Value, at: &str) {
    let (a, b) = (&run["commit"], &run["now"]);
    let queue = run["mode"] == "queue";
    let (flag, verb) = if queue {
        ("--run", "queued")
    } else {
        ("--wait", "joined")
    };
    let (files, here) = (count(a, "files"), count(b, "files"));
    let place = a["tree"]
        .as_str()
        .map(|t| format!(" (its worktree {t})"))
        .unwrap_or_default();
    if let Some(setup) = a["setup"].as_str() {
        out.push(format!("{flag}: still setting up at {at} ({setup}) in its commit daemon{place}; it queues the files with no result there that the change selects, then runs them"));
    } else if files > 0 {
        out.push(format!("{flag}: {verb} {files} test files with no result at {at} in its commit daemon{place}; {} have a result now ({:.1} s)",count(a,"known"),count(run,"usedMs") as f64/1000.));
    } else if queue {
        out.push(match a["problem"].as_str() {
            Some(e) => format!("--run: nothing queued at {at}: {e}"),
            None => format!("--run: no file with no result at {at} that the change selects to run"),
        })
    }
    let n = count(run, "notSelected");
    if n > 0 {
        out.push(format!("{n} more with no result at {at} not selected by the change did not run; `--all-missing` runs {}",if n==1{"it"}else{"them"}));
    }
    if here > 0 {
        out.push(format!("{flag}, now: {verb} {here} test files the change selects with no result in the working tree in this worktree's daemon; {} have a result now",count(b,"known")));
    } else if queue {
        out.push(
            "--run, now: every test file the change selects has a result in the working tree"
                .into(),
        );
    } else if files == 0 {
        out.push(format!(
            "--wait: nothing is queued or running for these files at {at} or in the working tree"
        ));
    }
    for (key, prefix, place) in [
        ("commit", "--wait", format!("at {at}")),
        ("now", "--wait, now", "in the working tree".into()),
    ] {
        let paths = strings(&run["resolved"][key]);
        let n = paths.len();
        if n > 0 {
            out.push(format!(
                "{prefix}: {n} test file{} went from running to a result {place}: {}",
                if n == 1 { "" } else { "s" },
                paths.join(", ")
            ));
        }
    }
    idle::lines(out, &run["idle"], at);
    let mut parts = Vec::new();
    for (side, place) in [
        ("commit", format!("at {at}")),
        ("now", "in the working tree".into()),
    ] {
        let e = &run["estimate"][side];
        if !e.is_null() {
            parts.push(format!("{place}: {}", estimate(e)));
        }
    }
    if !parts.is_empty() {
        let mut line = format!("Still to run, {}", parts.join("; "));
        if let Some(cmd) = run["narrow"].as_str() {
            line.push_str(&format!("; name test files or folders to narrow it: {cmd}"));
        }
        out.push(line);
    }
    let (there, here) = (count(a, "running"), count(b, "running"));
    if let Some(again) = run["again"].as_str()
        && (there + here > 0 || !a["setup"].is_null())
    {
        let there = if let Some(setup) = a["setup"].as_str() {
            format!("still setting up at {at} ({setup})")
        } else {
            format!("{there} still running at {at} (its worktree)")
        };
        out.push(format!("{there}, {here} in the working tree; their runs go on in the daemons. {again} waits for them; squeal ps shows them."));
    }
}

fn estimate(e: &Value) -> String {
    let n = count(e, "files");
    let files = format!("{n} test file{}", if n == 1 { "" } else { "s" });
    let known = count(e, "known");
    if let Some(groups) = e["groups"].as_array() {
        let head = e["seconds"].as_i64().map_or_else(
            || format!("{files}, time unknown"),
            |s| format!("about {} for {files}", time(s)),
        );
        let parts = groups
            .iter()
            .map(|g| format!("{}: {}", text(&g["group"]), estimate(g)))
            .collect::<Vec<_>>();
        return format!("{head}, by group: {}", parts.join("; "));
    }
    let Some(seconds) = e["seconds"].as_i64() else {
        let why = if known == 0 {
            "none has a stored duration".into()
        } else {
            format!("too few runs stored ({known} of them have a stored duration)")
        };
        let other = &e["elsewhere"];
        let rate = if other.is_null() {
            "this call measured no rate".into()
        } else {
            format!(
                "this call measured no rate for the {} group ({} of its {} results there in {} s were that group's)",
                text(&e["group"]),
                other["own"],
                other["done"],
                other["seconds"]
            )
        };
        return format!("{files}, time unknown: {why} and {rate}");
    };
    let time = time(seconds);
    if e["basis"] == "measured" {
        let group = e["group"]
            .as_str()
            .map_or_else(|| "there".to_owned(), |g| format!("for the {g} group"));
        return format!(
            "about {time} for {files}, at this call's rate {group} ({} results in {} s)",
            e["rate"]["done"], e["rate"]["seconds"]
        );
    }
    let load = e
        .get("load")
        .map(|n| format!(", times {n} for the host's load per CPU"))
        .unwrap_or_default();
    let unknown = if e["limits"] == "unknown" {
        " (its group limits not read)"
    } else {
        ""
    };
    let text = format!(
        "about {time} for {files}, up to {} at once{unknown}",
        count(e, "width")
    );
    if e["basis"] == "guess" {
        format!(
            "{text}{load}; a guess: {known} of them have a stored duration, the others count at their median"
        )
    } else {
        format!("{text}, from their stored durations{load}")
    }
}

fn time(seconds: i64) -> String {
    let minutes = (seconds + 30) / 60;
    if seconds < 120 {
        format!("{seconds} s")
    } else if minutes < 120 {
        format!("{minutes} min")
    } else {
        format!("{} h", ((minutes + 3) / 6) as f64 / 10.)
    }
}
