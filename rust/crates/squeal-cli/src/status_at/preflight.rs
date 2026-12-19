//! Explicit comparison must not undo `stop`, `stop --until-start` or a hold.
use super::*;
use squeal_daemon::{hook_presence, scratch::Scratch};
use squeal_presence::host::{HarnessProcess, harness_gone, pid_namespace};
use std::{
    fs, io,
    time::{SystemTime, UNIX_EPOCH},
};

fn tree(c: &Call, end: Instant) -> Option<String> {
    let scratch = Scratch::open_live(&c.root).ok()?;
    let s = crate::daemon::settings(&c.root).ok()?;
    let env =
        squeal_worktree::WorktreeEnv::new(s.root, std::env::temp_dir(), s.home, s.git, None, s.env)
            .ok()?;
    hook_presence::tree_print(&scratch, &env, end)
}
fn active(entry: &Value, at: i64) -> bool {
    let ns = pid_namespace();
    let mut processes = ["child", "wrapper"]
        .iter()
        .filter_map(|k| {
            let record = &entry[*k];
            Some(HarnessProcess {
                pid: record["pid"].as_i64()?,
                record: record.clone(),
            })
        })
        .peekable();
    entry["until"].as_i64().is_some_and(|t| t > at)
        && (processes.peek().is_none() || processes.any(|p| !harness_gone(&p, ns.as_deref())))
}
pub(super) fn allowed(c: &Call, end: Instant) -> io::Result<()> {
    if !c.store.try_exists()? || c.store.metadata()?.len() == 0 {
        return Ok(());
    }
    let (mut stop, hold) = squeal_store::read(&c.store, StoreKind::Main, |db| {
        let get = |prefix: &str| {
            db.meta(&format!("{prefix}:{}", c.own)).map(|raw| {
                raw.and_then(|s| squeal_json::parse(&s).ok())
                    .unwrap_or(Value::Null)
            })
        };
        Ok((get("daemon-stopped")?, get("command-hold")?))
    })
    .map_err(io::Error::other)?;
    let path = c
        .common
        .join(format!("squeal/locks/{}.sqlite.stopped", c.own));
    if path.try_exists()? {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.len() > 4096 {
            return Err(io::Error::other("unsafe stop mark"));
        }
        stop = squeal_json::parse(&fs::read_to_string(path)?).map_err(io::Error::other)?;
    }
    if stop["at"].as_i64().is_some()
        && (stop["untilStart"].as_bool() == Some(true)
            || tree(c, end).is_none_or(|t| stop["tree"] == t.as_str()))
    {
        return Err(io::Error::other(
            "the daemon is stopped (squeal stop); squeal start resumes it",
        ));
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    if let Some(h) = list(&hold["entries"]).iter().find(|e| active(e, at)) {
        return Err(io::Error::other(format!(
            "the daemon is held (squeal hold {}); it validates again when the command ends",
            text(&h["command"])
        )));
    }
    Ok(())
}
