//! Shared helpers for reading provider config after the settings registry validates it.
use squeal_json::{Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{ffi::OsStr, path::PathBuf};

pub fn unknown_key(config: &Object, known: &[&str]) -> Option<String> {
    crate::settings::other(config, known).map(|key| format!("has unknown key \"{key}\""))
}
pub fn plain_string(s: &str) -> bool {
    !s.chars().any(char::is_control)
}
pub fn string<'a>(c: &'a Object, key: &str) -> Option<&'a str> {
    c.get(key)?.as_str()
}
pub fn argument_list(v: &Value, nonempty: bool) -> Option<Vec<String>> {
    let args = v.as_array()?;
    if nonempty && args.first()?.as_str()?.is_empty() {
        return None;
    }
    args.iter()
        .map(|arg| arg.as_str().filter(|s| plain_string(s)).map(str::to_owned))
        .collect()
}
pub fn places_problem(c: &Object) -> Option<String> {
    ["node", "cache"]
        .into_iter()
        .find(|k| !string(c, k).is_some_and(|s| !s.is_empty() && plain_string(s)))
        .map(|k| format!("\"{k}\" must be a non-empty string"))
}
pub fn env_value<'a>(env: &'a WorktreeEnv, key: &str) -> Option<&'a str> {
    env.vars()
        .get(OsStr::new(key))?
        .to_str()
        .filter(|s| !s.is_empty())
}
/// Keep a registration's explicit inputs, not the daemon's process environment.
pub fn owned_env(env: &WorktreeEnv) -> WorktreeEnv {
    WorktreeEnv::new(
        env.root().into(),
        env.temp().into(),
        env.home().into(),
        env.git().into(),
        env.session_node().map(PathBuf::from),
        env.vars().clone(),
    )
    .expect("validated worktree inputs")
}

pub fn recorded_places(r: &crate::provider::MachineRecord) -> crate::provider::RemotePlaces {
    crate::provider::RemotePlaces {
        node: r.places.node.to_string_lossy().into_owned(),
        cache: r.places.cache.to_string_lossy().into_owned(),
        tree: r
            .places
            .tree
            .as_ref()
            .map(|s| s.to_string_lossy().into_owned()),
    }
}
pub fn recorded_target(
    r: &crate::provider::MachineRecord,
    env: Option<&WorktreeEnv>,
) -> crate::provider::SshTarget {
    crate::provider::SshTarget {
        destination: r.destination.to_string_lossy().into_owned(),
        args: r
            .ssh_args
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        env: env.map(|e| e.vars().clone()),
        ssh: None,
    }
}
