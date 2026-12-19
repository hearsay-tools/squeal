//! Bucket each side with its own settled policy. Only explicit maxParallel
//! slots, not the daemon's tier size, are shared across worktrees.
use super::*;
use rate::Group;
use squeal_policy::facts::PolicyFacts;

pub(super) struct Work {
    pub groups: Vec<Group>,
    pub unknown: bool,
    pub done: usize,
    pub owners: HashMap<File, usize>,
    shared: Vec<bool>,
}
impl Work {
    pub fn read(root: &Path, db: &Snapshot<'_>, files: &[&File], done: &[&File]) -> Self {
        let loaded = squeal_policy::load_policy(root);
        let facts = PolicyFacts::of(root, &loaded)
            .ok()
            .filter(|_| root.is_dir());
        let policy = Value::Object(loaded.policy);
        let mut work = Self {
            groups: vec![],
            unknown: facts.is_none(),
            done: done.len(),
            owners: HashMap::new(),
            shared: vec![],
        };
        let Some(facts) = facts else {
            work.groups.push(Group {
                times: files.iter().map(|f| duration(db, f)).collect(),
                workers: 1,
                ..Default::default()
            });
            return work;
        };
        let owner =
            |f: &File| facts.owner_of(&f.project, &f.path.encode_utf16().collect::<Vec<_>>());
        let mut buckets = HashMap::new();
        let mut low = vec![];
        for &f in files {
            let index = owner(f);
            let bucket = *buckets.entry(index).or_insert_with(|| {
                let g = &facts.groups()[index];
                let default_slow = g.index.is_none() && g.name == "slow";
                let limits = match g.index {
                    Some(i) => &policy["checks"][i]["limits"],
                    None if default_slow => &policy["slow"],
                    None => &Value::Null,
                };
                let priority = default_slow || limits["priority"] == "low";
                let workers = limits["maxWorkers"].as_i64();
                let gated = g.at != "edit"
                    || !g.after.is_empty()
                    || g.quiet_ms != 0.
                    || priority
                    || workers.is_some();
                let slot = limits["maxParallel"].as_i64();
                let cap = slot
                    .or_else(|| gated.then(|| policy["runner"]["tierSize"].as_i64().unwrap_or(1)));
                low.push(priority);
                work.shared.push(slot.is_some());
                work.groups.push(Group {
                    name: g.name.to_string_lossy().into_owned(),
                    cap: cap.map(|n| n.max(1) as usize),
                    workers: workers.unwrap_or(1).max(1) as usize,
                    ..Default::default()
                });
                work.groups.len() - 1
            });
            work.groups[bucket].times.push(duration(db, f));
            work.owners.insert(f.clone(), bucket);
        }
        if low.contains(&false) {
            for (g, is_low) in work.groups.iter_mut().zip(low) {
                if is_low {
                    g.cap = Some(1);
                }
            }
        }
        for f in done {
            if let Some(&i) = buckets.get(&owner(f)) {
                work.groups[i].done += 1;
            }
        }
        work
    }
    pub fn share(&mut self, other: &Self) {
        if other.unknown {
            return;
        }
        for (g, &shared) in self.groups.iter_mut().zip(&self.shared) {
            if shared && let Some(s) = other.groups.iter().find(|s| s.name == g.name) {
                g.shared.clone_from(&s.times);
            }
        }
    }
}
