//! The JS host adds its own process identity and session to these daemon pins.
//! 032-384: the Ready owner decides the stop. Eligible: engine pins as
//! before. Stopped (or the cleanup phase): `registration: null` and the exact
//! History epoch, for the private history route. Never settings or env.
use super::{Harness, Io, provider, skill};
use squeal_daemon::{scratch::Scratch, socket::BindPhase};
use squeal_json::{Value, object, to_string};
use squeal_store::layout;
use std::{path::Path, time::Duration};

/// Why there are no pins. Only `Unavailable` is worth a later retry.
enum Miss {
    NotOptedIn,
    Unavailable,
}

pub(super) fn run(
    name: &str,
    phase: Option<BindPhase>,
    cwd: Option<&String>,
    io: &mut Io<'_>,
) -> u8 {
    let harness = match name {
        "pi" => Harness::Pi,
        "opencode" => Harness::OpenCode,
        _ => return 2,
    };
    let dir = cwd.map_or_else(|| io.cwd.clone(), |p| io.cwd.join(p));
    // The legacy unphased call keeps its answer: `null` for every miss.
    let pins = pins(harness, phase.unwrap_or(BindPhase::Prepare), &dir, io);
    match (pins, phase) {
        (Ok(facts), _) => {
            let _ = writeln!(io.stdout, "{}", to_string(&facts));
            0
        }
        (Err(Miss::NotOptedIn), _) | (Err(Miss::Unavailable), None) => {
            let _ = writeln!(io.stdout, "null");
            0
        }
        // A phased caller retries at its next safe boundary. No diagnostic.
        (Err(Miss::Unavailable), Some(_)) => 1,
    }
}

fn pins(harness: Harness, phase: BindPhase, dir: &Path, io: &Io<'_>) -> Result<Value, Miss> {
    // LiveRoots stores shell session routes and admits only the three shell
    // harnesses. JS hosts supply their cwd each time. Check opt-in before
    // creating anything and use the same XDG runtime as the shipping daemon.
    let root = dir
        .canonicalize()
        .ok()
        .and_then(|d| layout::find_worktree_root(&d))
        .ok_or(Miss::NotOptedIn)?;
    let regular = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_file());
    let store = || {
        layout::resolve_common_dir(&root)
            .ok()
            .flatten()
            .is_some_and(|common| regular(&common.join("squeal/store.sqlite")))
    };
    if !regular(&root.join("squeal.config.json")) && !store() {
        return Err(Miss::NotOptedIn);
    }
    let pins = (|| {
        let scratch = Scratch::ensure_live(&root).ok()?;
        let endpoint = scratch.socket().ok()?;
        let root = root.to_str()?;
        let end = io.origin + Duration::from_secs(2);
        let (owner, bound) = provider::bind(scratch, root, harness, phase, end).ok()?;
        let (registration, history) = match bound {
            provider::Bound::Engine(id) => (Value::from(id), None),
            provider::Bound::History(epoch) => (Value::Null, Some(epoch)),
        };
        let exe = std::env::current_exe().ok()?;
        let mut facts = object! {
            "endpoint" => endpoint.to_str()?, "version" => owner.version,
            "clone" => owner.clone_id, "server" => owner.incarnation,
            "registration" => registration, "root" => root,
            "command" => squeal_status::harness::status_command(io.env, &exe),
            "skill" => skill(harness, &exe).map_or(Value::Null, Value::from)
        };
        if let (Some(epoch), Value::Object(o)) = (history, &mut facts) {
            o.insert("history", epoch);
        }
        Some(facts)
    })();
    pins.ok_or(Miss::Unavailable)
}
