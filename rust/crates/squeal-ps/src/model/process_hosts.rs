//! Runner hosts and unmarked native workers. A host is not itself a test head.
use super::*;
use crate::PsPlatform;

/// The daemon that gave a process its mark, `native-<pid>-…` (`leftovers` in
/// squeal-wire). None once that one is gone: then it ended nothing any more.
pub(super) fn native_owner<'a>(
    token: &str,
    owners: &'a [ProcessOwner],
) -> Option<&'a ProcessOwner> {
    let pid = token.strip_prefix("native-")?.split('-').next()?;
    let pid: f64 = pid.parse::<u32>().ok()?.into();
    owners.iter().find(|o| o.native && o.pid == pid)
}

/// The tests of a daemon before 032-990 carry no SQUEAL_DAEMON_CHILD. Count recognized test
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
        if let Some((runner, target)) = source.cmdline(pid).as_deref().and_then(|args| {
            if parent.native
                && source.platform() == PsPlatform::Darwin
                && args.first().is_some_and(|a| is_ssh(a))
            {
                return darwin_ssh(args).map(|(runner, target)| (Some(runner), Some(target)));
            }
            parse_host(args, parent.native)
        }) {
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

/// `ssh_args` and `host_command` in squeal-remote. Only Darwin has lost
/// the boundary between the destination and the one remote command.
fn darwin_ssh(args: &[String]) -> Option<(String, String)> {
    let [_, tty, option, batch, rest @ ..] = args else {
        return None;
    };
    if tty != "-T" || option != "-o" || batch != "BatchMode=yes" {
        return None;
    }
    // Consume the provider options, not arbitrary words up to an `exec` in
    // another remote command. Agent37's ProxyCommand precedes more -o pairs.
    let mut args = rest;
    while let [flag, tail @ ..] = args
        && flag.starts_with('-')
    {
        args = match flag.as_str() {
            "-o" if tail.first()?.starts_with("ProxyCommand=") => {
                &tail[tail.iter().position(|a| a == "-o")?..]
            }
            "-i" | "-F" | "-S" => after_path_option(args)?,
            "-o" if tail.first()?.starts_with("UserKnownHostsFile=") => after_path_option(args)?,
            "-o" | "-p" | "-J" | "-l" => tail.get(1..)?,
            _ => tail,
        };
    }
    let (target, words) = args.split_first()?;
    if target.is_empty() {
        return None;
    }
    let command = words.join(" ");
    let base = if let Some(base) = command.strip_prefix("exec ") {
        base
    } else {
        // Both branches run the same host, with or without the remote nice utility.
        let branches = command
            .strip_prefix("if command -v nice >/dev/null 2>&1; then exec nice -n ")?
            .strip_suffix("; fi")?;
        let (nice, branches) = branches.split_once(' ')?;
        let (first, fallback) = branches.split_once("; else exec ")?;
        if nice.parse::<u8>().is_err() || first != fallback {
            return None;
        }
        first.strip_suffix(&format!(" --nice {nice}"))?
    };
    let (launch, runner) = base.strip_suffix(" --tree")?.rsplit_once(" --runner ")?;
    let (program, root) = launch.rsplit_once(" runner-host ")?;
    let (node, cli) = program.split_once(" --disable-warning=ExperimentalWarning ")?;
    if node.is_empty()
        || cli.is_empty()
        || root.is_empty()
        || runner.is_empty()
        || runner.contains(' ')
    {
        return None;
    }
    Some((runner.to_owned(), target.clone()))
}

// Darwin loses path boundaries. Only scan for provider suffixes: `exec` and
// `if` can be path words, and `-p 123` can belong to a remote command.
fn after_path_option(args: &[String]) -> Option<&[String]> {
    let [flag, _, rest @ ..] = args else {
        return None;
    };
    for (i, pair) in rest.windows(2).enumerate() {
        let suffix = (pair[0].as_str(), pair[1].as_str());
        let delimiter = if flag == "-i" {
            suffix == ("-o", "IdentitiesOnly=yes") && is_identity_tail(&rest[i + 2..])
        } else {
            matches!(
                suffix,
                (
                    "-o",
                    "ServerAliveInterval=10" | "ServerAliveInterval=15" | "LogLevel=ERROR"
                ) | ("-i", _)
            )
        };
        if delimiter || is_multiplexed_suffix(&rest[i..]) {
            return Some(&rest[i..]);
        }
    }
    Some(rest)
}

fn is_destination_command(dest: &str, cmd_head: &str) -> bool {
    !dest.is_empty() && !dest.starts_with('-') && matches!(cmd_head, "exec" | "if")
}

// After IdentitiesOnly, Proxmox can add one jump before the shared SSH suffix.
fn is_identity_tail(tail: &[String]) -> bool {
    let tail = match tail {
        [flag, jump, rest @ ..] if flag == "-J" && !jump.is_empty() && !jump.starts_with('-') => {
            rest
        }
        _ => tail,
    };
    is_multiplexed_suffix(tail)
        || matches!(tail, [dest, cmd_head, ..] if is_destination_command(dest, cmd_head))
}

// `multiplexed` adds the final options. Even a complete block followed by
// another option can be remote text, not the end of a path.
fn is_multiplexed_suffix(slice: &[String]) -> bool {
    let [
        first,
        master,
        second,
        path,
        third,
        persist,
        dest,
        cmd_head,
        ..,
    ] = slice
    else {
        return false;
    };
    if first != "-o" || master != "ControlMaster=auto" || second != "-o" || third != "-o" {
        return false;
    }
    is_destination_command(dest, cmd_head)
        && path.starts_with("ControlPath=/")
        && path
            .rsplit_once('/')
            .and_then(|(_, name)| name.strip_prefix("squeal-ssh-"))
            .is_some_and(|id| {
                id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            })
        && persist
            .strip_prefix("ControlPersist=")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}
