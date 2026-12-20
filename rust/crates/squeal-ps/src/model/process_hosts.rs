//! Runner hosts and unmarked native workers. A host is not itself a test head.
use super::*;

/// The Rust hosts launch tests without SQUEAL_DAEMON_CHILD. Count recognized test
/// commands immediately below the server or its runner host, not helpers such as git.
pub(super) fn native_tests(
    source: &dyn PsSource,
    table: &ProcessTable,
    owner: &PidMap<&ProcessOwner>,
    hosts: &[RunnerHostModel],
) -> PidSet {
    let mut launchers: PidSet = owner.values().filter(|o| o.native).map(|o| o.pid).collect();
    if launchers.is_empty() {
        return PidSet::new();
    }
    for h in hosts {
        if launchers.contains(h.daemon_pid) {
            launchers.insert(h.pid);
        }
    }
    table
        .iter()
        .filter(|row| launchers.contains(row.ppid) && !launchers.contains(row.pid))
        .filter(|row| {
            source
                .cmdline(row.pid)
                .as_deref()
                .and_then(runner_of)
                .is_some()
        })
        .map(|r| r.pid)
        .collect()
}

/// `runnerHosts`: the daemons' unmarked children whose command line is a runner host's.
pub(super) fn runner_hosts(
    source: &dyn PsSource,
    table: &ProcessTable,
    owner: &PidMap<&ProcessOwner>,
    marks: &PidMap<String>,
) -> Vec<RunnerHostModel> {
    let mut hosts = Vec::new();
    for row in table.iter() {
        let pid = row.pid;
        let Some(parent) = owner.get(row.ppid) else {
            continue;
        };
        if owner.contains(pid) || (!parent.native && (!source.reads_marks() || marks.contains(pid)))
        {
            continue;
        }
        if let Some((runner, target)) = source
            .cmdline(pid)
            .as_deref()
            .and_then(|args| parse_host(args, parent.native))
        {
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
    parse_host(args, false)
}

fn parse_host(args: &[String], native: bool) -> Option<(Option<String>, Option<String>)> {
    let first = args.first().map_or("", String::as_str);
    let at = args.iter().position(|a| {
        a == "runner-host" || (native && std::path::Path::new(a).ends_with("runner-host.mjs"))
    });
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
