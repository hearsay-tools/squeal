//! `processes.ts` (spec 014 D5): the test processes of each daemon, from one table and the
//! marks, and the daemons' runner hosts (spec 021 D17).

use crate::js::pattern;
use crate::model::pids::{PidMap, PidSet, sort_numeric};
use crate::model::types::{
    Attribution, Mark, ProcessOwner, RunnerHostModel, TestProcessModel, Unowned,
};
use crate::{ProcessTable, PsSource};

/// `parseMark`: `<token>`, `<token>:<lane>` or `<token>:<lane>#<runId>`.
pub fn parse_mark(mark: &str) -> Mark {
    let Some(colon) = mark.find(':') else {
        return Mark {
            token: mark.to_owned(),
            lane: None,
            run_id: None,
        };
    };
    let rest = &mark[colon + 1..];
    let hash = rest.find('#');
    let lane = hash.map_or(rest, |h| &rest[..h]);
    Mark {
        token: mark[..colon].to_owned(),
        lane: (!lane.is_empty()).then(|| lane.to_owned()),
        run_id: hash.map(|h| rest[h + 1..].to_owned()),
    }
}

/// `attribute`.
pub fn attribute(
    source: &dyn PsSource,
    table: &ProcessTable,
    owners: &[ProcessOwner],
) -> Attribution {
    let owner: PidMap<&ProcessOwner> = owners.iter().map(|o| (o.pid, o)).collect();
    let mut marks: PidMap<String> = PidMap::new();
    if source.reads_marks() {
        for row in table.iter() {
            if owner.contains(row.pid) {
                continue;
            }
            if let Some(mark) = source.mark_of(row.pid) {
                marks.insert(row.pid, mark);
            }
        }
    }
    let hosts = runner_hosts(source, table, &owner, &marks);
    let host_pids: PidSet = hosts.iter().map(|h| h.pid).collect();
    let is_head = |pid: f64| -> bool {
        if owner.contains(pid) || host_pids.contains(pid) {
            return false;
        }
        let parent = table.get(pid).map(|r| r.ppid);
        if !source.reads_marks() {
            return parent.is_some_and(|p| owner.contains(p));
        }
        if !marks.contains(pid) {
            return false;
        }
        let above = nearest(table, parent, &|p| owner.contains(p) || marks.contains(p));
        above.is_none_or(|a| owner.contains(a))
    };
    let mut pids: Vec<f64> = table.iter().map(|r| r.pid).collect();
    sort_numeric(&mut pids);
    let heads: PidSet = pids.iter().copied().filter(|&p| is_head(p)).collect();

    let mut descendants: PidMap<Vec<f64>> =
        heads.to_vec().into_iter().map(|h| (h, vec![])).collect();
    for &pid in &pids {
        if owner.contains(pid) || heads.contains(pid) {
            continue;
        }
        let parent = table.get(pid).map(|r| r.ppid);
        let head = nearest(table, parent, &|p| owner.contains(p) || heads.contains(p));
        if let Some(list) = head.and_then(|h| descendants.get_mut(h)) {
            list.push(pid);
        }
    }

    let mut by_token: Vec<(&squeal_json::JsString, &ProcessOwner)> = Vec::new();
    for o in owners {
        if let Some(token) = &o.token
            && !by_token.iter().any(|(t, _)| *t == token)
        {
            by_token.push((token, o));
        }
    }
    let tokens_known = owners.iter().all(|o| o.token.is_some());

    let mut processes = Vec::new();
    let mut unowned = Vec::new();
    for head in heads.to_vec() {
        let mark = marks.get(head);
        let parsed = mark.map(|m| parse_mark(m));
        let parent = table.get(head).map(|r| r.ppid);
        let ancestor = nearest(table, parent, &|p| owner.contains(p));
        let by = match (ancestor, &parsed) {
            (Some(a), _) => owner.get(a).copied(),
            (None, None) => None,
            // A mark's token is decoded from environ bytes, so it never holds a lone surrogate.
            (None, Some(p)) => by_token
                .iter()
                .find(|(t, _)| **t == *p.token.as_str())
                .map(|(_, o)| *o),
        };
        let Some(by) = by else {
            if mark.is_none() || !tokens_known {
                continue;
            }
            let below = descendants.get(head).cloned().unwrap_or_default();
            for pid in std::iter::once(head).chain(below) {
                if let Some(carried) = marks.get(pid) {
                    unowned.push(Unowned {
                        pid,
                        mark: carried.clone(),
                    });
                }
            }
            continue;
        };
        let args = source.cmdline(head);
        processes.push(TestProcessModel {
            pid: head,
            daemon_pid: by.pid,
            escaped: ancestor.is_none(),
            lane: parsed.as_ref().and_then(|p| p.lane.clone()),
            run_id: parsed.as_ref().and_then(|p| run_of(p, by)),
            runner: args.as_deref().and_then(runner_of).map(str::to_owned),
            files: args.as_deref().and_then(files_of),
            descendants: descendants.get(head).cloned().unwrap_or_default(),
        });
    }
    Attribution {
        processes,
        unowned,
        hosts: (!hosts.is_empty()).then_some(hosts),
    }
}

/// `runnerHosts`: the daemons' unmarked children whose command line is a runner host's.
fn runner_hosts(
    source: &dyn PsSource,
    table: &ProcessTable,
    owner: &PidMap<&ProcessOwner>,
    marks: &PidMap<String>,
) -> Vec<RunnerHostModel> {
    let mut hosts = Vec::new();
    if !source.reads_marks() {
        return hosts;
    }
    for row in table.iter() {
        let pid = row.pid;
        if !owner.contains(row.ppid) || owner.contains(pid) || marks.contains(pid) {
            continue;
        }
        if let Some((runner, target)) = source.cmdline(pid).as_deref().and_then(host_of) {
            hosts.push(RunnerHostModel {
                pid,
                daemon_pid: row.ppid,
                runner,
                target,
            });
        }
    }
    hosts
}

/// `/(^|\/)ssh$/`.
fn is_ssh(arg: &str) -> bool {
    arg == "ssh" || arg.ends_with("/ssh")
}

/// `hostOf`: a runner host's runner and SSH target (`None` for a local one); `None` when the
/// arguments are neither a local host's nor an `ssh` running one.
pub fn host_of(args: &[String]) -> Option<(Option<String>, Option<String>)> {
    let first = args.first().map_or("", String::as_str);
    let at = args.iter().position(|a| a == "runner-host");
    if let Some(at) = at.filter(|&at| at > 0)
        && !is_ssh(first)
    {
        let flag = args[at..]
            .iter()
            .position(|a| a == "--runner")
            .map(|i| i + at);
        let runner = flag.and_then(|f| args.get(f + 1)).cloned();
        return Some((runner, None));
    }
    let command = args.last().map_or("", String::as_str);
    if !is_ssh(first) || !command.contains(" runner-host ") {
        return None;
    }
    let runner = pattern(r"--runner ([^{S}]+)")
        .captures(command)
        .ok()
        .flatten()
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned());
    let target = args.len().checked_sub(2).map(|i| args[i].clone());
    Some((runner, target))
}

/// `nearest`: the first of `pid` and its ancestors that `is`; `None` when none is.
fn nearest(table: &ProcessTable, pid: Option<f64>, is: &dyn Fn(f64) -> bool) -> Option<f64> {
    let mut at = pid;
    let mut steps = 0usize;
    while let Some(p) = at {
        if steps > table.len() {
            break;
        }
        if is(p) {
            return Some(p);
        }
        let row = table.get(p)?;
        if row.ppid == p {
            return None;
        }
        at = Some(row.ppid);
        steps += 1;
    }
    None
}

/// `runOf`: from the mark's `#<runId>`, or its lane's one open run.
fn run_of(mark: &Mark, owner: &ProcessOwner) -> Option<String> {
    if let Some(run) = &mark.run_id {
        return Some(run.clone());
    }
    let lane = if mark.lane.as_deref().is_some_and(|l| l.starts_with("slow:")) {
        "slow"
    } else {
        "fast"
    };
    let of_lane: Vec<_> = owner
        .tiers
        .iter()
        .filter(|t| t.lane.as_deref() == Some(lane))
        .collect();
    if !of_lane.is_empty() {
        return (of_lane.len() == 1).then(|| of_lane[0].run_id.clone());
    }
    match owner.tiers.as_slice() {
        [only] if only.lane.is_none() => Some(only.run_id.clone()),
        _ => None,
    }
}

fn runner_of(args: &[String]) -> Option<&'static str> {
    let worker = pattern(r"/vitest/dist/workers/[^/]+\.js$");
    if args.iter().any(|a| worker.is_match(a).unwrap_or(false)) {
        return Some("vitest");
    }
    if args.iter().any(|a| a.starts_with("--basetemp=")) && is_pytest(args) {
        return Some("pytest");
    }
    if args.iter().any(|a| a == "--test") {
        return Some("node-test");
    }
    None
}

fn is_pytest(args: &[String]) -> bool {
    args.iter().enumerate().any(|(i, a)| {
        (a == "-m" && args.get(i + 1).is_some_and(|n| n == "pytest"))
            || a == "pytest"
            || a.ends_with("/pytest")
    })
}

/// `filesOf`: a node:test process's files after `--test`, a pytest batch's after the last
/// `--basetemp=`; `None` for any other process.
fn files_of(args: &[String]) -> Option<Vec<String>> {
    match runner_of(args)? {
        "pytest" => {
            let last = args.iter().rposition(|a| a.starts_with("--basetemp="));
            Some(args[last.map_or(0, |i| i + 1)..].to_vec())
        }
        "node-test" => {
            let at = args.iter().position(|a| a == "--test").map_or(0, |i| i + 1);
            Some(
                args[at..]
                    .iter()
                    .filter(|a| !a.starts_with('-'))
                    .cloned()
                    .collect(),
            )
        }
        _ => None,
    }
}
