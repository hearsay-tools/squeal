//! Spec 030 D2-D3. Placement belongs to the daemon; the CLI only applies
//! whenLost when no placement arrived, never after starting a command.
use crate::{Io, exec_ssh::RemoteCommand, hold::Session, outage_text};
use squeal_json::Value;
use squeal_remote::{
    exec_host::ExecSshTarget,
    pools::RemotePool,
    settings::{WhenLost, load_remote_settings},
};
use squeal_store::layout::resolve_common_dir;
use squeal_worktree::WorktreeEnv;
use std::path::Path;

pub(crate) const NOT_RECORDED: &str =
    "output is not recorded; Squeal's stored results are unchanged";
pub(crate) enum Plan {
    Local(String),
    Remote(WhenLost),
}

pub(crate) fn plan(root: Option<&Path>, io: &Io<'_>) -> Plan {
    let Some(root) = root else {
        return Plan::Local(format!("{} is not inside a git worktree", io.cwd.display()));
    };
    let Ok(Some(common)) = resolve_common_dir(root) else {
        return Plan::Local(format!("{} has no Git common directory", root.display()));
    };
    let Ok(env) = WorktreeEnv::new(
        root.to_owned(),
        std::env::temp_dir(),
        squeal_presence::host::home_dir().into(),
        "/usr/bin/git".into(),
        None,
        std::env::vars_os().collect(),
    ) else {
        return Plan::Remote(WhenLost::NotRun);
    };
    let repo = common
        .parent()
        .filter(|_| common.ends_with(".git"))
        .unwrap_or(root);
    let settings = load_remote_settings(&env);
    let stack = settings.stack_for(repo, &common);
    let pools = stack.as_ref().map_or(&[][..], |(_, s)| s.pools.as_slice());
    let Some(remote) = pools.iter().find_map(RemotePool::lane) else {
        return Plan::Local("no remote pool is configured for this repository".into());
    };
    if squeal_policy::load_policy(root)
        .policy
        .get("remote")
        .is_some_and(|p| p["allowed"].as_bool() == Some(false))
    {
        return Plan::Local("remote lanes are forbidden here (remote.allowed: false)".into());
    }
    Plan::Remote(if pools[0].is_local() {
        WhenLost::Local
    } else {
        remote.when_lost
    })
}

pub(crate) fn place(s: &Session<'_>, policy: WhenLost, io: &mut Io<'_>) -> u8 {
    let lost = |why: &str, io: &mut Io<'_>| match policy {
        WhenLost::Local => s.fallback(&format!("not on the remote: {why}"), io),
        WhenLost::NotRun => refuse(
            s,
            &format!("{why}, and the remote stack's whenLost is \"not-run\""),
            true,
            io,
        ),
    };
    if let Some(e) = &s.failed {
        return lost(&format!("its daemon did not take the hold ({e})"), io);
    }
    let Some(daemon) = &s.daemon else {
        return lost(
            if s.has_store() {
                "no Squeal daemon serves this worktree"
            } else {
                "no Squeal daemon has run in this worktree"
            },
            io,
        );
    };
    let placed = daemon.begin(&s.token, &s.signals);
    if let Some((code, sig)) = s.signals.pending() {
        sweep(s, io);
        let _ = writeln!(
            io.stderr,
            "squeal exec: `{}` did not start: stopped by SIG{sig}",
            s.text
        );
        return code;
    }
    let outcome = match placed {
        Ok(v) => v,
        Err(e) => {
            sweep(s, io);
            return lost(&format!("its daemon could not place the command ({e})"), io);
        }
    };
    // socket::call validates the closed placement union before returning it.
    match outcome["placement"].as_str() {
        Some("local") => s.fallback(outcome["reason"].as_str().unwrap(), io),
        Some("refused") => {
            sweep(s, io);
            refuse(s, outcome["reason"].as_str().unwrap(), false, io)
        }
        Some("remote") => {
            let code = remote(s, &outcome, io);
            sweep(s, io);
            code
        }
        _ => unreachable!("validated placement"),
    }
}

fn sweep(s: &Session<'_>, io: &mut Io<'_>) {
    let problem = match s.daemon.as_ref().unwrap().end(&s.token) {
        Err(e) => Some(e),
        Ok(v) if v["kind"] == "sweep-failed" => v["error"].as_str().map(String::from),
        Ok(_) => None,
    };
    if let Some(e) = problem {
        let _ = writeln!(
            io.stderr,
            "squeal exec: the remote tree was not swept ({e}); the next Squeal run there sweeps it"
        );
    }
}

fn refuse(s: &Session<'_>, why: &str, not_run: bool, io: &mut Io<'_>) -> u8 {
    let line = outage_text::exec_refusal(&s.text, why);
    let _ = writeln!(io.stderr, "{line}");
    if not_run && let Some(o) = s.outage() {
        let _ = writeln!(
            io.stderr,
            "Last recorded outage: {}",
            outage_text::outage_text(&o, "squeal", None)
        );
    }
    125
}

fn remote(s: &Session<'_>, out: &Value, io: &mut Io<'_>) -> u8 {
    let field = |key: &str| out[key].as_str().unwrap();
    let pool = out["pool"]
        .as_str()
        .map(|p| format!(", pool {p}"))
        .unwrap_or_default();
    let _ = writeln!(
        io.stderr,
        "squeal exec: running `{}` on remote machine {}{pool} (Node {}, {}); {}; {NOT_RECORDED}",
        s.text,
        field("machineId"),
        field("nodeVersion"),
        field("platform"),
        s.held()
    );
    let target = &out["ssh"];
    let ssh = ExecSshTarget {
        destination: target["destination"].as_str().unwrap().into(),
        args: target["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect(),
        ssh: target["ssh"].as_str().map(String::from),
    };
    let c = RemoteCommand {
        ssh: &ssh,
        tree_root: field("treeRoot"),
        env_path: field("envPath"),
        token: &s.token,
        command: s.command,
        tty: None,
    };
    let result = s.signals.run_remote(&c, |child| s.child(child, io));
    s.finish(result, io)
}
