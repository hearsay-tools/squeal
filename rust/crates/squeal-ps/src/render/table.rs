//! Repository columns are padded and clipped in UTF-16 code units, as in `render.ts`.
use super::{flags, lower, units::*};
use crate::js::basename;
use crate::model::measure::Skipped;
use crate::model::worktrees::ServedWorktree;
use crate::snapshot::shape::*;
use squeal_json::{JsString, number};

const STATE_WIDTH: usize = 19;
const LEFT_WIDTH: usize = 25;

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
    let (first, second) = widths(&r.daemons);
    let wide = first + second;
    lines.push(format!(
        "  STATE              PID      {}{}  UP   CPU  CPU TIME  {heading:<8}SWAP  WORK",
        pad("WORKTREE", first),
        pad("VERSION", second)
    ));
    for d in &r.daemons {
        let own = d.state.encode_utf16().count() < STATE_WIDTH;
        let flagged = !d.flags.is_empty();
        if !own {
            lines.push(format!("{}{}", margin(flagged), d.state));
        }
        lines.push(
            Row {
                state: if own { d.state.clone() } else { String::new() },
                flagged: own && flagged,
                pid: d.pid,
                left: pad(&worktree(d), first) + &pad(&version(d), second),
                wide,
                up: age(d.started_at, s.at),
                cost: d.cost,
                skipped: None,
                work: work(d, s.at),
            }
            .line(),
        );
        if let Some(served) = served(d).filter(|w| w.len() > 1) {
            worktrees(lines, served);
        }
        flags(lines, &d.flags);
        for h in d.hosts.iter().flatten() {
            lines.push(host(h, s.at, wide));
        }
        for p in &d.processes {
            process(lines, p, s.at, full, wide);
        }
    }
}

fn short(id: &str) -> String {
    JsString::from(id).slice(0, 8).to_string()
}

fn served(d: &PsDaemon) -> Option<&[ServedWorktree]> {
    d.worktrees.as_ref()?.as_deref()
}

fn worktree(d: &PsDaemon) -> String {
    match served(d) {
        None => d.worktree_id.as_deref().map_or_else(|| "?".into(), short),
        Some([]) => "none".into(),
        Some([only]) => name(only).to_owned(),
        Some(all) => count(all.len() as f64, "worktree"),
    }
}

fn version(d: &PsDaemon) -> String {
    let version = d.version.as_deref().unwrap_or("?");
    match &d.harness {
        Some(h) => format!("{version} {h}"),
        None => version.to_owned(),
    }
}

/// WORKTREE and VERSION. They grow only where every daemon is native: a line of a TypeScript
/// daemon keeps its places.
fn widths(daemons: &[PsDaemon]) -> (usize, usize) {
    let fit = |least: usize, cell: fn(&PsDaemon) -> String| {
        let cells = daemons.iter().map(|d| units(&cell(d)) + 2);
        cells.max().unwrap_or(0).max(least)
    };
    if daemons.iter().any(|d| d.worktrees.is_none()) {
        return (10, LEFT_WIDTH - 10);
    }
    (fit(10, worktree), fit(LEFT_WIDTH - 10, version))
}

/// The folder's name; the start of the id where the store does not give it.
fn name(w: &ServedWorktree) -> &str {
    match &w.root {
        Some(root) => basename(root),
        None => w.id.get(..8).unwrap_or(&w.id),
    }
}

/// One line for each worktree, below WORKTREE. Folders of one name show their paths.
fn worktrees(lines: &mut Vec<String>, served: &[ServedWorktree]) {
    let shown = |w: &ServedWorktree| {
        let same = served.iter().filter(|o| name(o) == name(w)).count() > 1;
        let path = w.root.as_ref().filter(|_| same);
        path.map_or_else(|| name(w).to_owned(), Clone::clone)
    };
    let names: Vec<String> = served.iter().map(shown).collect();
    let width = names.iter().map(|n| units(n)).max().unwrap_or(0);
    for (w, name) in served.iter().zip(&names) {
        let line = format!(
            "{}{}  {}",
            " ".repeat(STATE_WIDTH + 11),
            pad(name, width),
            waiting(w.running, w.pending, std::slice::from_ref(w))
        );
        lines.push(line.trim_end().to_owned());
    }
}

/// Empty when nothing waits.
fn waiting(running: Option<f64>, pending: Option<f64>, trees: &[ServedWorktree]) -> String {
    let (Some(running), Some(pending)) = (running, pending) else {
        return "work unknown".into();
    };
    let mut parts = vec![];
    if running > 0.0 {
        parts.push(format!("{} running", number(running)));
    }
    if pending > 0.0 {
        let mut waits = trees
            .iter()
            .filter(|w| w.pending > Some(0.0))
            .map(|w| w.wait);
        let mut label = format!("{} pending", number(pending));
        if let Some(Some(reason)) = waits.next()
            && waits.all(|w| w == Some(reason))
        {
            label.push_str(&format!(" ({reason})"));
        }
        parts.push(label);
    }
    let requested = trees.iter().filter_map(|w| w.on_request).sum::<f64>();
    if requested > 0.0 {
        let mut groups = trees.iter().flat_map(|w| &w.request_groups);
        let mut label = format!("{} on request", number(requested));
        if let Some(name) = groups.next()
            && groups.all(|g| g == name)
        {
            let word = squeal_text::words::shell_word(&JsString::from(name.as_str()));
            label.push_str(&format!(" (squeal run {})", word.to_string_lossy()));
        }
        parts.push(label);
    }
    parts.join(", ")
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}
fn margin(flagged: bool) -> &'static str {
    if flagged { "! " } else { "  " }
}
fn pad(text: &str, width: usize) -> String {
    format!("{text}{}", " ".repeat(width.saturating_sub(units(text))))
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
    /// The width of `left`.
    wide: usize,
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
            pad(&self.left, self.wide),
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

fn host(h: &PsRunnerHost, at: f64, wide: usize) -> String {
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
        wide,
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

fn process(lines: &mut Vec<String>, p: &PsTestProcess, at: f64, full: bool, wide: usize) {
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
            wide,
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
                    wide,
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
    if let Some(trees) = &d.worktrees {
        return waiting(
            d.work.running,
            d.work.pending,
            trees.as_deref().unwrap_or_default(),
        );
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
        wide: LEFT_WIDTH,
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
