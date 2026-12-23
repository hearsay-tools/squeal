use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};

/// Harness identity (`src/harness/shared/harness-process.ts`). Without procfs
/// or a reliable ancestor leave expiry to the existing session timeout.
pub fn harness_process() -> Option<squeal_hooks::Process> {
    let ns = squeal_presence::host::pid_namespace()?;
    let mut pid = rustix::process::getppid()?.as_raw_pid() as u32;
    for hop in 0..4 {
        if pid <= 1 {
            return None;
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (_, tail) = stat.split_once('(')?;
        let (comm, rest) = tail.rsplit_once(')')?;
        let mut fields = rest.split_ascii_whitespace();
        if fields.next()? == "Z" || comm == "systemd" {
            return None;
        }
        let parent = fields.next()?.parse().ok()?;
        // The installed Codex adapters spawnSync this hook and exit. Only
        // that immediate parent is disposable; Node itself can be the host.
        // Recent Node versions report "MainThread" in stat, not "node".
        let forwarder = hop == 0 && codex_forwarder(pid)?;
        let launcher = matches!(
            comm,
            "run"
                | "sh"
                | "dash"
                | "bash"
                | "zsh"
                | "ksh"
                | "mksh"
                | "fish"
                | "env"
                | "nohup"
                | "timeout"
        );
        if !launcher && !forwarder {
            return Some(squeal_hooks::Process::Identified {
                pid,
                start_time: fields.nth(17)?.parse().ok()?,
                pid_namespace: ns,
            });
        }
        pid = parent;
    }
    None
}

fn codex_forwarder(pid: u32) -> Option<bool> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "hook" || args.next()? != "codex" {
        return Some(false);
    }
    let event = args.next()?.into_string().ok()?;
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(adapter_script(&cmdline, &event))
}

// Match the script argument from plugins/codex/hooks/hooks.json, not a
// substring in a Node host's arguments or an inline script.
fn adapter_script(cmdline: &[u8], event: &str) -> bool {
    let Some(argv) = cmdline.strip_suffix(&[0]) else {
        return false;
    };
    let mut args = argv.split(|&byte| byte == 0);
    let executable = Path::new(OsStr::from_bytes(args.next().unwrap_or_default()));
    if !matches!(
        executable.file_name().and_then(OsStr::to_str),
        Some("node" | "nodejs")
    ) {
        return false;
    }
    let script = match args.next() {
        Some(b"--disable-warning=ExperimentalWarning") => args.next(),
        other => other,
    };
    let Some(script) = script else { return false };
    args.next().is_none()
        && !script.starts_with(b"-")
        && Path::new(OsStr::from_bytes(script)).ends_with(format!("dist/{event}.mjs"))
}

#[cfg(test)]
mod tests {
    use super::adapter_script;

    #[test]
    fn only_the_matching_codex_entrypoint_is_a_forwarder() {
        assert!(adapter_script(
            b"node\0/with spaces/dist/session-start.mjs\0",
            "session-start"
        ));
        assert!(adapter_script(
            b"/bin/node\0--disable-warning=ExperimentalWarning\0/plugin/dist/post-tool-use.mjs\0",
            "post-tool-use",
        ));
        for cmdline in [
            b"host\0/plugin/dist/stop.mjs\0".as_slice(),
            b"node\0host.mjs\0",
            b"node\0host.mjs\0/plugin/dist/stop.mjs\0",
            b"node\0-e\0/plugin/dist/stop.mjs\0",
            b"node\0--eval=/plugin/dist/stop.mjs\0",
            b"node\0/plugin/dist/stop.mjs\0extra\0",
            b"node\0/plugin/not-dist/stop.mjs\0",
            b"node\0/plugin/dist/stop-slow.mjs\0",
        ] {
            assert!(!adapter_script(cmdline, "stop"));
        }
    }
}
