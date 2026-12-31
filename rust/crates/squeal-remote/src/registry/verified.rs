//! Clone-wide remote-machine meta rows (026 D26), independent of a particular store writer.
use crate::{
    pools::{LanePool, RemotePool, RemoteStack},
    remote_key::MachineCore,
};
use squeal_json::{Object, Value, object, parse, to_string};

#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedMachine {
    pub pool: String,
    pub machine: MachineCore,
    pub at: f64,
}

fn sorted(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        Value::Object(obj) => {
            let mut entries: Vec<_> = obj.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            entries
                .into_iter()
                .map(|(k, v)| (k, sorted(v)))
                .collect::<Object>()
                .into()
        }
        other => other.clone(),
    }
}
pub fn machine_record_meta_key(entry: &str, pool: &LanePool) -> String {
    let lane = &pool.lane;
    let settings = object! {
        "provider" => &lane.provider,
        "target" => lane.target.as_deref(),
        "node" => &lane.node,
        "providerConfig" => lane.provider_config.clone(),
    };
    let hash = squeal_keys::digest::sha256_text(&to_string(&sorted(&settings)));
    format!(
        "remote-machine:{}:{}",
        &hash[..16],
        pool.name.as_deref().unwrap_or(entry)
    )
}

/// What `places::text` says of the tree of one worktree there. None: no such worktree.
pub fn places_meta_key(entry: &str, pool: &LanePool, root: &std::path::Path) -> Option<String> {
    let id = squeal_store::layout::worktree_id_for(root).ok()?;
    let machine = machine_record_meta_key(entry, pool);
    Some(machine.replacen("remote-machine:", &format!("remote-git:{id}:"), 1))
}

/// The writer's result (including any error) goes back to the caller.
pub fn record_verified_machine<T>(
    entry: &str,
    pool: &LanePool,
    machine: &MachineCore,
    at: f64,
    set: impl FnOnce(String, String) -> T,
) -> T {
    set(
        machine_record_meta_key(entry, pool),
        to_string(&object! {
            "nodeVersion" => &machine.node_version,
            "platform" => &machine.platform,
            "arch" => &machine.arch,
            "at" => at,
        }),
    )
}
fn read(
    entry: &str,
    pool: &LanePool,
    get: &impl Fn(&str) -> Option<String>,
) -> Option<VerifiedMachine> {
    let v = parse(&get(&machine_record_meta_key(entry, pool))?).ok()?;
    Some(VerifiedMachine {
        pool: pool.name.as_deref().unwrap_or(entry).into(),
        machine: MachineCore {
            node_version: v["nodeVersion"].as_str()?.into(),
            platform: v["platform"].as_str()?.into(),
            arch: v["arch"].as_str()?.into(),
        },
        at: crate::settings::number(&v["at"])?,
    })
}
/// Adapts the shared meta reader to `dormant::VerifiedReader`.
pub fn verified_reader(
    get: impl Fn(&str) -> Option<String>,
) -> impl Fn(&str, &LanePool) -> Option<MachineCore> {
    move |entry, pool| read(entry, pool, &get).map(|v| v.machine)
}
pub fn verified_machine(
    entry: &str,
    stack: &RemoteStack,
    get: impl Fn(&str) -> Option<String>,
) -> Option<VerifiedMachine> {
    stack.pools.iter().find_map(|pool| match pool {
        RemotePool::Local { .. } => None,
        RemotePool::Remote(pool) => read(entry, pool, &get),
    })
}
