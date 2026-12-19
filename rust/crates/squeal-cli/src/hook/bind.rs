//! The JS host adds its own process identity and session to these daemon pins.
use super::{Harness, Io, provider, skill};
use squeal_daemon::scratch::Scratch;
use squeal_json::{Value, object, to_string};
use squeal_store::layout;
use std::{path::Path, time::Duration};

pub(super) fn run(name: &str, cwd: Option<&String>, io: &mut Io<'_>) -> u8 {
    let harness = match name {
        "pi" => Harness::Pi,
        "opencode" => Harness::OpenCode,
        _ => return 2,
    };
    let dir = cwd.map_or_else(|| io.cwd.clone(), |p| io.cwd.join(p));
    let facts = pins(harness, &dir, io).unwrap_or(Value::Null);
    let _ = writeln!(io.stdout, "{}", to_string(&facts));
    0
}

fn pins(harness: Harness, dir: &Path, io: &Io<'_>) -> Option<Value> {
    // LiveRoots stores shell session routes and admits only the three shell
    // harnesses. JS hosts supply their cwd each time. Check opt-in before
    // creating anything and use the same XDG runtime as the shipping daemon.
    let root = layout::find_worktree_root(&dir.canonicalize().ok()?)?;
    let regular = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_file());
    if !regular(&root.join("squeal.config.json"))
        && !regular(
            &layout::resolve_common_dir(&root)
                .ok()??
                .join("squeal/store.sqlite"),
        )
    {
        return None;
    }
    let scratch = Scratch::ensure_live(&root).ok()?;
    let endpoint = scratch.socket().ok()?;
    let root = root.to_str()?;
    let (owner, registration) =
        provider::bind(scratch, root, io.origin + Duration::from_secs(2)).ok()?;
    let exe = std::env::current_exe().ok()?;
    Some(object! {
        "endpoint" => endpoint.to_str()?, "version" => owner.version,
        "clone" => owner.clone_id, "server" => owner.incarnation,
        "registration" => registration, "root" => root,
        "command" => squeal_status::harness::status_command(io.env, &exe),
        "skill" => skill(harness, &exe).map_or(Value::Null, Value::from)
    })
}
