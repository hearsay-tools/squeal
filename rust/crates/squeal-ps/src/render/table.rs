//! Repository columns are padded and clipped in UTF-16 code units, as in `render.ts`.
use super::{flags, lower, units::*};
use crate::model::measure::Skipped;
use crate::snapshot::shape::*;
use squeal_json::{JsString, number};

const STATE_WIDTH: usize = 19;

pub(super) fn repository(lines: &mut Vec<String>, r: &PsRepository, s: &PsSnapshot, full: bool) {
    let name = r.common_dir.as_deref().unwrap_or("repository unknown");
    let name = name.strip_suffix("/.git").unwrap_or(name);
    let here = if r.current { " (this repository)" } else { "" };
    let cpu = lower(r.cpu_pct, r.skipped.cpu_pct, "unknown", cpus);
    let mem = lower(r.private_bytes, r.skipped.private_bytes, "unknown", |n| {
        bytes(n, false)
    });
    let (kind, heading) = if s.memory == "rss" {
        ("RSS", "RSS")
    } else {
        ("memory", "MEMORY")
    };
    lines.push(format!(
        "\n{name}{here} · {} · CPU {cpu} · {kind} {mem}",
        count(r.daemons.len() as f64, "daemon")
    ));
    lines.push(format!("  STATE              PID      WORKTREE  VERSION          UP   CPU  CPU TIME  {heading:<8}SWAP  WORK"));
    for d in &r.daemons {
        let own = d.state.encode_utf16().count() < STATE_WIDTH;
        let flagged = !d.flags.is_empty();
        if !own {
            lines.push(format!("{}{}", margin(flagged), d.state));
        }
        let id = d
            .worktree_id
            .as_deref()
            .map_or_else(|| "?".into(), |v| JsString::from(v).slice(0, 8).to_string());
        let mut version = d.version.as_deref().unwrap_or("?").to_owned();
        if let Some(h) = &d.harness {
            version.push(' ');
            version.push_str(h);
        }
        lines.push(
            Row {
                state: if own { d.state.clone() } else { String::new() },
                flagged: own && flagged,
                pid: d.pid,
                left: pad(&id, 10) + &pad(&version, 15),
                up: age(d.started_at, s.at),
                cost: d.cost,
                skipped: None,
                work: work(d, s.at),
            }
            .line(),
        );
        flags(lines, &d.flags);
        for h in d.hosts.iter().flatten() {
            lines.push(host(h, s.at));
        }
        for p in &d.processes {
            process(lines, p, s.at, full);
        }
    }
}

fn margin(flagged: bool) -> &'static str {
    if flagged { "! " } else { "  " }
}
fn pad(text: &str, width: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(width.saturating_sub(text.encode_utf16().count()))
    )
}
fn detail(text: &str) -> String {
    let n = text.encode_utf16().count();
    if n <= 24 {
        pad(text, 25)
    } else {
        format!("…{} ", JsString::from(text).slice(n - 23, n))
    }
}
struct Row {
    flagged: bool,
    state: String,
    pid: f64,
    left: String,
    up: String,
    cost: Cost,
    skipped: Option<Skipped>,
    work: String,
}
impl Row {
    fn line(self) -> String {
        let plus = |mut text: String, out: fn(Skipped) -> f64| {
            if text != "?" && self.skipped.is_some_and(|s| out(s) > 0.0) {
                text.push('+');
            }
            text
        };
        format!(
            "{}{}{:<9}{}{:>4}{:>6}{:>10}  {:<8}{:<6}{}",
            margin(self.flagged),
            pad(&self.state, STATE_WIDTH),
            number(self.pid),
            self.left,
            self.up,
            plus(percent(self.cost.cpu_pct), |s| s.cpu_pct),
            cpu_time(self.cost.cpu_ms),
            plus(size(self.cost.private_bytes), |s| s.private_bytes),
            plus(size(self.cost.swap_bytes), |s| s.swap_bytes),
            self.work
        )
        .trim_end()
        .to_owned()
    }
}

fn host(h: &PsRunnerHost, at: f64) -> String {
    let placement = match (&h.target, &h.machine) {
        (None, _) => "local".into(),
        (_, Some(m)) => format!("remote {}", m.provider),
        (Some(t), None) => format!("remote {t} (ssh)"),
    };
    Row {
        flagged: false,
        state: format!("  host {}", h.runner.as_deref().unwrap_or("runner")),
        pid: h.pid,
        left: detail(&placement),
        up: age(h.started_at, at),
        cost: h.cost,
        skipped: None,
        work: h
            .machine
            .as_ref()
            .map_or_else(String::new, |m| format!("{}, {}", m.id, m.state)),
    }
    .line()
}

fn process(lines: &mut Vec<String>, p: &PsTestProcess, at: f64, full: bool) {
    let d = &p.descendants;
    let sum = |own: Option<f64>, children: Option<f64>| {
        if d.count == 0.0 {
            own
        } else {
            Some(own? + children?)
        }
    };
    let cost = Cost {
        cpu_pct: sum(p.cost.cpu_pct, d.sum.cpu_pct),
        cpu_ms: sum(p.cost.cpu_ms, Some(d.sum.cpu_ms)),
        private_bytes: sum(p.cost.private_bytes, d.sum.private_bytes),
        swap_bytes: sum(p.cost.swap_bytes, d.sum.swap_bytes),
    };
    let runner = p.runner.as_deref();
    let name = match p.files.as_deref() {
        None if runner == Some("vitest") => "fork worker".into(),
        None => runner.unwrap_or("").to_owned(),
        Some([only]) => only.clone(),
        Some(list) => format!(
            "{}, {}",
            runner.unwrap_or("test"),
            count(list.len() as f64, "file")
        ),
    };
    let mut work = vec![];
    if p.escaped {
        work.push("escaped".into());
    }
    work.push(format!("nice {}", number(p.nice)));
    if d.count != 0.0 {
        work.push(format!("+{}", count(d.count, "child")));
    }
    lines.push(
        Row {
            flagged: !p.flags.is_empty(),
            state: format!("  {}", p.lane.as_deref().or(runner).unwrap_or("test")),
            pid: p.pid,
            left: detail(&name),
            up: age(p.started_at, at),
            cost,
            skipped: Some(d.sum.skipped),
            work: work.join(", "),
        }
        .line(),
    );
    flags(lines, &p.flags);
    if full {
        for c in d.list.iter().flatten() {
            lines.push(
                Row {
                    flagged: false,
                    state: format!("    {}", c.comm),
                    pid: c.pid,
                    left: detail(""),
                    up: String::new(),
                    cost: c.cost,
                    skipped: None,
                    work: String::new(),
                }
                .line(),
            );
        }
    }
}

fn work(d: &PsDaemon, at: f64) -> String {
    if d.phase == "waiting" {
        return "waits for its lock".into();
    }
    let w = &d.work;
    let mut parts: Vec<_> = w
        .tiers
        .iter()
        .map(|t| {
            format!(
                "{}tier, {}",
                t.lane
                    .as_ref()
                    .map_or_else(String::new, |l| format!("{l} ")),
                count(t.files, "file")
            )
        })
        .collect();
    if parts.is_empty() {
        parts.extend(
            w.checkpoints
                .iter()
                .map(|c| format!("checkpoint, {}", count(c.files, "file"))),
        );
    }
    match w.pending {
        None => parts.push("work unknown".into()),
        Some(n) if n > 0.0 => parts.push(format!("{} pending", number(n))),
        _ => (),
    }
    if !d.consumers.is_empty() {
        parts.push(count(d.consumers.len() as f64, "session"));
    } else if w
        .departed_at
        .zip(d.started_at)
        .is_some_and(|(left, start)| left >= start)
    {
        parts.push(format!("session left {} ago", age(w.departed_at, at)));
    }
    if parts.is_empty() {
        "idle".into()
    } else {
        parts.join("; ")
    }
}

#[test]
fn skipped_children_give_a_lower_bound_not_an_exact_cost() {
    let row = Row {
        flagged: false,
        state: "  vitest".into(),
        pid: 3704700.0,
        left: detail("fork worker"),
        up: "4m".into(),
        cost: Cost {
            cpu_pct: Some(12.0),
            cpu_ms: Some(29000.0),
            private_bytes: Some(310.0 * 1048576.0),
            swap_bytes: Some(0.0),
        },
        skipped: Some(Skipped {
            cpu_pct: 0.0,
            private_bytes: 1.0,
            swap_bytes: 0.0,
        }),
        work: "nice 10, +2 children".into(),
    };
    assert_eq!(
        row.line(),
        "    vitest           3704700  fork worker                4m   12%     0m29s  310M+   0     nice 10, +2 children"
    );
}
