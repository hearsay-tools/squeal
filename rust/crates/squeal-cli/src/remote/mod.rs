//! Remote CLI commands (026 D12, D30). Only the proxy command knows a vendor.
mod list;
pub(crate) mod owner;
mod prune;
mod sleep;
pub(crate) use sleep::{TIMEOUT, ask, ask_checked};
pub mod tunnel;

use crate::Io;
use squeal_remote::{
    prune::registry_path, registry::read_machines_at, settings::load_remote_settings,
};
use squeal_worktree::WorktreeEnv;
use std::io;

fn registration(io: &Io<'_>) -> io::Result<WorktreeEnv> {
    WorktreeEnv::new(
        io.cwd.clone(),
        std::env::temp_dir(),
        squeal_presence::host::home_dir().into(),
        "/usr/bin/git".into(),
        None,
        std::env::vars_os().collect(),
    )
}
pub fn run(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    let json = args.iter().any(|a| a == "--json");
    if name == "remote" && !json {
        let _ = writeln!(
            io.stderr,
            "squeal remote is deprecated: use squeal pools, which gives the same answer."
        );
    }
    let Ok(env) = registration(io) else {
        let _ = writeln!(io.stderr, "squeal pools: invalid environment");
        return 1;
    };
    let (sub, rest) = args
        .split_first()
        .map_or(("", args), |(s, r)| (s.as_str(), r));
    let list = sub == "list" && rest.iter().all(|a| a == "--json");
    if sub == "prune" && rest.iter().all(|a| a == "--dry-run") {
        return prune::run(io, env, !rest.is_empty());
    }
    let sleep =
        sub == "sleep" && rest.len() <= 1 && !rest.first().is_some_and(|s| s.starts_with('-'));
    if !list && !sleep {
        let _ = writeln!(
            io.stderr,
            "usage: squeal pools list [--json] | sleep [<worktree>] | prune [--dry-run]"
        );
        return 2;
    }
    let read = read_machines_at(&registry_path(&env));
    if let Some(problem) = read.problem {
        let _ = writeln!(io.stderr, "squeal pools: {} {problem}", read.path.display());
        return 1;
    }
    if sleep {
        sleep::run(io, &env, read, rest.first().map_or(".", String::as_str))
    } else {
        list::show(io, read, load_remote_settings(&env), json)
    }
}
