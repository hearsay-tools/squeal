//! `render.ts`: all the text comes from the same shape as `ps --json`.
mod table;
#[cfg(test)]
mod tests;
mod units;

use crate::js::math_round;
use crate::model::{checkouts::PsFlag, held_commands::PsHeldCommand};
use crate::snapshot::shape::PsSnapshot;
use squeal_json::number;
use squeal_text::js::to_fixed;
use units::*;

pub(crate) fn render(s: &PsSnapshot, full: bool) -> String {
    let mut lines = vec![first_line(s), host_line(s), squeal_line(s)];
    if s.repositories.is_empty() {
        lines.push("\nNo Squeal daemon runs.".into());
    }
    for r in &s.repositories {
        table::repository(&mut lines, r, s, full);
    }
    if !s.held_commands.is_empty() {
        lines.push("\nHeld commands".into());
        lines.extend(s.held_commands.iter().map(held_line));
    }
    if !s.orphans.is_empty() {
        lines.push("\nProcesses no live daemon owns".into());
        for p in &s.orphans {
            for f in &p.flags {
                lines.push(format!(
                    "  ! {}  pid {} {}, up {} ({})",
                    f.flag,
                    number(p.pid),
                    p.comm,
                    age(p.started_at, s.at),
                    f.reason
                ));
                lines.push(end(f));
            }
        }
    }
    if !s.files.is_empty() {
        lines.push("\nFiles no live process uses".into());
        for f in &s.files {
            lines.push(format!("  ! {}  {} ({})", f.flag, f.path, f.reason));
            lines.push(format!("      ends it: {}", f.command));
        }
    }
    if !s.store_processes.is_empty() {
        lines.push("\nStore processes".into());
        for p in &s.store_processes {
            lines.push(format!(
                "  {}  {}.sqlite of {}",
                number(p.pid),
                p.file,
                p.common_dir.as_deref().unwrap_or("an unknown clone")
            ));
        }
    }
    if let Some(list) = s.containers.as_ref().filter(|l| !l.is_empty()) {
        lines.push("\nSqueal containers".into());
        for c in list {
            let owner = match c.pid {
                None => "no owning daemon".into(),
                Some(pid) if c.owner_alive => format!("daemon {}", number(pid)),
                Some(pid) => format!("daemon {} gone, removed at the next start", number(pid)),
            };
            lines.push(format!(
                "  {}  {}  {}  target {} · {owner}",
                c.id, c.name, c.state, c.target
            ));
        }
    }
    if !s.checkouts.is_empty() {
        lines.push("\nTemporary checkouts".into());
        for c in &s.checkouts {
            let mark = if c.flags.is_empty() { " " } else { "!" };
            let kind = if c.commit_daemon.is_some() {
                "commit worktree  "
            } else {
                ""
            };
            let who = if c.commit_daemon == Some(true) {
                "daemon pid"
            } else {
                "pid"
            };
            let commit = c
                .commit
                .as_ref()
                .map_or_else(|| "?".into(), |id| id.slice(0, 12).to_string());
            let owner = match c.owner.text() {
                "live" => String::new(),
                v => format!("  owner {v}"),
            };
            lines.push(format!(
                "  {mark} {kind}{}  {who} {}  age {}  at {commit}{owner}",
                c.path,
                pid(c.pid),
                age(c.created_at, s.at)
            ));
            flags(&mut lines, &c.flags);
        }
    }
    if let Some(files) = &s.unflagged_files {
        let counts = files
            .iter()
            .map(|f| format!("{} {}", f.kind, thousands(f.count)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "\nFiles that never get a flag: {}",
            if counts.is_empty() { "none" } else { &counts }
        ));
    }
    if !s.unknown.is_empty() {
        if full {
            lines.push("\nUnknown".into());
            lines.extend(s.unknown.iter().map(|u| format!("  {}: {}", u.what, u.why)));
        } else {
            lines.push(format!(
                "\nUnknown: {}; --full names each",
                count(s.unknown.len() as f64, "value")
            ));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn pid(pid: Option<f64>) -> String {
    pid.map_or_else(|| "?".into(), number)
}
fn end(f: &PsFlag) -> String {
    format!(
        "      ends it: {}",
        f.command
            .as_ref()
            .map_or_else(|| "none".into(), ToString::to_string)
    )
}
fn flags(lines: &mut Vec<String>, flags: &[PsFlag]) {
    for f in flags {
        lines.push(format!("      {}: {}", f.flag, f.reason));
        lines.push(end(f));
    }
}

fn first_line(s: &PsSnapshot) -> String {
    let daemons = s.repositories.iter().flat_map(|r| &r.daemons);
    let names = daemons
        .flat_map(|d| {
            d.flags
                .iter()
                .chain(d.processes.iter().flat_map(|p| &p.flags))
        })
        .chain(s.orphans.iter().flat_map(|p| &p.flags))
        .map(|f| f.flag)
        .chain(s.files.iter().map(|f| f.flag))
        .chain(s.checkouts.iter().flat_map(|c| &c.flags).map(|f| f.flag));
    let mut counts: Vec<(&str, usize)> = vec![];
    for name in names {
        if let Some((_, n)) = counts.iter_mut().find(|(k, _)| *k == name) {
            *n += 1;
        } else {
            counts.push((name, 1));
        }
    }
    let listed = counts
        .into_iter()
        .map(|(name, n)| {
            if n == 1 {
                name.into()
            } else {
                format!("{name} ×{n}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let flags = if s.flags == 0.0 {
        "no flags".into()
    } else {
        format!("{}: {listed}", count(s.flags, "flag"))
    };
    format!(
        "squeal ps · {}, {} · {flags}",
        count(s.squeal.daemons, "daemon"),
        count(s.squeal.test_processes, "test process")
    )
}

fn host_line(s: &PsSnapshot) -> String {
    let h = &s.host;
    let unknown = || "unknown".to_owned();
    let load = h
        .load
        .map_or_else(unknown, |v| v.map(|l| to_fixed(l, 1)).join(" "));
    let ceiling = number(math_round(s.squeal.pool.ceiling * 10.0) / 10.0);
    let cpu = h.cpu_pressure.map_or_else(unknown, share);
    let pressure = h.memory_pressure.map_or_else(unknown, |v| {
        format!("{} ({} full)", share(v.some), share(v.full))
    });
    let used = h
        .mem_total
        .zip(h.mem_available)
        .map_or_else(unknown, |(t, a)| format!("{} used", of_gib(t - a, t)));
    let swap = h
        .swap_used
        .zip(h.swap_total)
        .map_or_else(unknown, |(a, t)| of_gib(a, t));
    format!(
        "Host    load {load} on {} · background ceiling {ceiling} busy CPUs · CPU pressure {cpu} · memory pressure {pressure} · memory {used}, swap {swap}",
        count(h.cpus, "CPU")
    )
}

fn lower(
    value: Option<f64>,
    skipped: f64,
    fallback: &str,
    format: impl FnOnce(f64) -> String,
) -> String {
    match value {
        None => fallback.into(),
        Some(v) if skipped > 0.0 => format!("at least {}", format(v)),
        Some(v) => format(v),
    }
}

fn squeal_line(s: &PsSnapshot) -> String {
    let q = &s.squeal;
    let out = q.skipped;
    let busy = lower(q.cpu_share, out.cpu_pct, "share of busy unknown", |v| {
        format!("{} of busy", share(v))
    });
    let cpu = lower(q.cpu_pct, out.cpu_pct, "unknown", |v| {
        format!("{} CPUs ({busy})", cpus(v))
    });
    let used = lower(
        q.memory_share,
        out.private_bytes,
        "share of used unknown",
        |v| format!("{} of used", share(v)),
    );
    let amount = lower(q.private_bytes, out.private_bytes, "unknown", |v| {
        bytes(v, false)
    });
    let (kind, note) = if s.memory == "rss" {
        ("RSS", ", shared pages counted more than once")
    } else {
        ("memory", "")
    };
    let swap = lower(q.swap_bytes, out.swap_bytes, "swap unknown", |v| {
        format!("{} swap", bytes(v, false))
    });
    let pool = match q.pool.held {
        None => format!("{} permits, held unknown", number(q.pool.slots)),
        Some(n) => format!("{} of {}", number(n), count(q.pool.slots, "permit")),
    };
    format!("Squeal  CPU {cpu} · {kind} {amount} ({used}){note} + {swap} · pool {pool}")
}

fn held_line(h: &PsHeldCommand) -> String {
    let worktree = h.root.clone().unwrap_or_else(|| {
        h.worktree_id.as_ref().map_or_else(
            || "worktree unknown".into(),
            |id| format!("worktree {}", id.slice(0, 8)),
        )
    });
    let placement = match h.placement.as_deref() {
        Some("local") => "local".into(),
        Some("remote") => format!(
            "remote {}",
            h.remote_machine_id
                .as_ref()
                .map_or_else(|| "machine unknown".into(), ToString::to_string)
        ),
        _ => "placement not recorded".into(),
    };
    let remote = h.placement.as_deref() == Some("remote");
    let cost = if remote {
        "CPU and memory on the remote".into()
    } else {
        format!(
            "CPU {} · memory {}",
            percent(h.cpu_pct),
            size(h.private_bytes)
        )
    };
    let permit = match h.permit_index {
        Some(n) => format!("permit {}", number(n)),
        None if remote => "no local permit".into(),
        None => "no permit held".into(),
    };
    let left = h
        .remaining_ms
        .map_or_else(String::new, |v| format!(" · {} left", duration(v)));
    format!(
        "  pid {} · {worktree} · {placement} · {cost} · {permit}{left} · `{}`",
        pid(h.pid),
        h.command
    )
}
