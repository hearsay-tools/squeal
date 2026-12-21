//! 023 D7.3: max-min shares across fresh demand marks. Apply each
//! repository cap before sharing host slots, in waiter seniority order.
use super::*;
use squeal_presence::host;
use std::{fs, io};

#[derive(Default)]
struct Demand {
    id: String,
    want: usize,
    since: Option<i64>,
    slow: bool,
    least: usize,
    project: Option<(String, usize)>,
}
fn fill(slots: usize, demand: &[usize]) -> Vec<usize> {
    let mut out = vec![0; demand.len()];
    let mut left = slots;
    let mut pending: Vec<_> = (0..demand.len()).collect();
    while !pending.is_empty() {
        let count = pending.len();
        let level = left / count;
        pending.retain(|&i| {
            if demand[i] > level {
                return true;
            }
            out[i] = demand[i];
            left -= demand[i];
            false
        });
        if pending.len() == count {
            for (j, &i) in pending.iter().enumerate() {
                out[i] = level + usize::from(j < left % count);
            }
            break;
        }
    }
    out
}
fn shares(slots: usize, mut demands: Vec<Demand>) -> HashMap<String, usize> {
    demands.sort_by_key(|d| {
        (
            d.since.is_none(),
            d.since.is_some() && d.slow,
            d.since,
            d.id.clone(),
        )
    });
    let mut projects: HashMap<&str, (usize, Vec<usize>)> = HashMap::new();
    let mut wants = Vec::new();
    for (i, d) in demands.iter().enumerate() {
        wants.push(d.want.max(1));
        if let Some((project, cap)) = &d.project {
            let p = projects.entry(project).or_insert((*cap, vec![]));
            p.0 = p.0.min(*cap);
            p.1.push(i);
        }
    }
    for (cap, idx) in projects.values() {
        let project: Vec<_> = idx.iter().map(|&i| wants[i]).collect();
        for (&i, n) in idx.iter().zip(fill(*cap, &project)) {
            wants[i] = n;
        }
    }
    let mut grants = fill(slots, &wants);
    for (i, d) in demands.iter().enumerate() {
        let mut short = d.least.min(wants[i]).saturating_sub(grants[i]);
        if grants[i] == 0 || short == 0 || grants[i + 1..].iter().sum::<usize>() < short {
            continue;
        }
        grants[i] += short;
        for junior in grants[i + 1..].iter_mut().rev() {
            let take = short.min(*junior);
            *junior -= take;
            short -= take;
        }
    }
    demands.into_iter().map(|d| d.id).zip(grants).collect()
}
fn mark(entry: fs::DirEntry) -> Option<Demand> {
    let name = entry.file_name();
    let name = name.to_str()?;
    if !name.starts_with("pool.mark.")
        || name.ends_with(".tmp")
        || !entry.file_type().ok()?.is_file()
        || entry
            .metadata()
            .ok()?
            .modified()
            .ok()?
            .elapsed()
            .is_ok_and(|age| age >= Duration::from_secs(30))
    {
        return None;
    }
    let v = squeal_json::parse(&fs::read_to_string(entry.path()).ok()?).ok()?;
    if v["want"].as_i64()? <= 0
        || v["grant"].as_i64()? < 0
        || !matches!(v.get("since"), Some(Value::Int(_) | Value::Null))
    {
        return None;
    }
    let p = &v["project"];
    Some(Demand {
        id: v["id"].as_str()?.into(),
        want: v["want"].as_i64()? as usize,
        since: v["since"].as_i64(),
        slow: v["slow"].as_bool() == Some(true),
        least: v["least"].as_i64().unwrap_or(1).max(1) as usize,
        project: p["id"]
            .as_str()
            .zip(p["slots"].as_i64().filter(|n| *n >= 0))
            .map(|(id, n)| (id.into(), n as usize)),
    })
}
fn repository(root: &Path, common: &Path) -> String {
    let configured = git(root, &["config", "--path", "--get", "core.worktree"])
        .ok()
        .map(|s| common.join(s));
    [Some(root), configured.as_deref(), common.parent()]
        .into_iter()
        .flatten()
        .find(|p| {
            layout::git_dir_of(p)
                .ok()
                .flatten()
                .and_then(|d| d.canonicalize().ok())
                .as_deref()
                == Some(common)
        })
        .unwrap_or(common)
        .to_string_lossy()
        .into_owned()
}
/// What this call's daemons divide: the host's slots and the repository's cap, keyed as its
/// marks name it.
#[derive(Debug, PartialEq)]
struct Capacity {
    slots: usize,
    project: Option<(String, usize)>,
}
fn capacity(env: &host::HostEnv, root: &Path, common: &Path, cpus: i64) -> io::Result<Capacity> {
    let cfg = fs::read_to_string(host::user_config_path(env))
        .ok()
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null);
    let capacity = &cfg["capacity"];
    let slots = capacity["hostSlots"]
        .as_i64()
        .filter(|n| *n > 0)
        .unwrap_or(cpus - 1)
        .clamp(1, cpus) as usize;
    let repo = repository(root, common);
    let project = capacity["projects"][repo.as_str()]["slots"]
        .as_i64()
        .filter(|n| *n > 0)
        .map(|n| (repo, slots.min(n as usize)));
    Ok(Capacity { slots, project })
}
pub(super) fn widths(c: &Call, cpus: i64, ids: [&str; 2], wants: [usize; 2]) -> [usize; 2] {
    let env = host::HostEnv::of_process();
    let Capacity { slots, project } =
        capacity(&env, &c.root, &c.common, cpus).expect("the base reader never fails");
    let mut all: Vec<_> = fs::read_dir(host::slow_slot_dir(&env, host::uid()))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(mark)
        .filter(|d| !ids.contains(&d.id.as_str()))
        .collect();
    let ours = [0, 1].map(|i| format!("{i}:{}", ids[i]));
    for i in [0, 1] {
        if wants[i] > 0 && !ids[i].is_empty() {
            all.push(Demand {
                id: ours[i].clone(),
                want: wants[i],
                project: project.clone(),
                ..Default::default()
            });
        }
    }
    let got = shares(slots, all);
    ours.map(|id| got.get(&id).copied().unwrap_or(1).max(1))
}
#[cfg(test)]
#[path = "pool_tests.rs"]
mod capacity_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_peer_demand_and_repository_cap() {
        let d = |id: &str, project| Demand {
            id: id.into(),
            want: 9,
            project,
            ..Default::default()
        };
        let p = Some(("repo".into(), 3));
        let mut peer = d("peer", None);
        peer.since = Some(1);
        let v = shares(8, vec![peer, d("commit", p.clone()), d("now", p)]);
        assert_eq!([v["peer"], v["commit"], v["now"]], [5, 2, 1]);
        let mut prior = d("older", None);
        prior.since = Some(1);
        prior.least = 3;
        let v = shares(5, vec![prior, d("commit", None), d("now", None)]);
        assert_eq!([v["older"], v["commit"], v["now"]], [3, 2, 0]);
    }
}
