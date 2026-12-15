//! Pool validation and ordered repository stacks (026 D18, D19 and D25).
use crate::provider::{MachineRecord, SLOT_PROVIDER};
use crate::settings::*;
use squeal_json::{JsString, Object, Value};
use squeal_worktree::WorktreeEnv;
use std::path::Path;

pub const LOCAL_POOL: &str = "local";
names!(WhenFull { Wait => "wait", Local => "local", NotRun => "not-run" });

#[derive(Clone, Debug, PartialEq)]
pub struct LanePool {
    pub name: Option<String>,
    pub max_leases: Option<usize>,
    pub lane: RemoteLane,
    pub defaults_environment_mode: bool,
}

impl LanePool {
    pub fn legacy(lane: &RemoteLane) -> Self {
        Self {
            name: None,
            max_leases: None,
            lane: lane.clone(),
            defaults_environment_mode: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RemotePool {
    Local {
        name: String,
        max_leases: Option<usize>,
    },
    Remote(Box<LanePool>),
}

impl RemotePool {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local { .. })
    }
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Local { name, .. } => Some(name),
            Self::Remote(p) => p.name.as_deref(),
        }
    }
    pub fn provider(&self) -> &str {
        self.lane().map_or(LOCAL_POOL, |l| &l.provider)
    }
    pub fn lane(&self) -> Option<&RemoteLane> {
        match self {
            Self::Local { .. } => None,
            Self::Remote(p) => Some(&p.lane),
        }
    }
    pub fn max_leases(&self) -> Option<usize> {
        match self {
            Self::Local { max_leases, .. } => *max_leases,
            Self::Remote(p) => p.max_leases,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteStack {
    pub pools: Vec<RemotePool>,
    pub start: LaneStart,
    pub when_full: WhenFull,
    pub list_when_dormant: bool,
}

pub fn pool_names(pools: &[RemotePool]) -> String {
    pools
        .iter()
        .map(|p| p.name().unwrap_or_else(|| p.provider()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn valid_name(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub(crate) fn pool_of(
    name: &str,
    value: &Value,
) -> Result<(RemotePool, Option<&'static str>), String> {
    if !valid_name(name) {
        return Err("has a bad name: it starts with a letter or digit and holds only letters, digits, '.', '_' and '-'".into());
    }
    let c = value
        .as_object()
        .ok_or_else(|| format!("must be an object, got {}", squeal_json::to_string(value)))?;
    let max_leases = c
        .get("maxLeases")
        .map(|v| {
            whole(v)
                .filter(|n| *n > 0)
                .ok_or("\"maxLeases\" must be a whole number of 1 or more")
        })
        .transpose()?;
    if value["provider"] == LOCAL_POOL {
        if let Some(key) = other(c, &["provider", "maxLeases"]) {
            return Err(format!(
                r#"is a "local" pool: it takes only "provider" and "maxLeases", not "{key}""#
            ));
        }
        return Ok((
            RemotePool::Local {
                name: name.into(),
                max_leases,
            },
            None,
        ));
    }
    if c.get("start").is_some() {
        return Err(r#"names "start", which belongs to the repository's stack, not a pool"#.into());
    }
    if c.get("listWhenDormant").is_some() {
        return Err(
            r#"names "listWhenDormant", which belongs to the repository's entry, not a pool"#
                .into(),
        );
    }
    let (lane, note) = parse_lane(c, true)?;
    Ok((
        RemotePool::Remote(Box::new(LanePool {
            lane,
            name: Some(name.into()),
            max_leases,
            defaults_environment_mode: c.get("environmentMode").is_none(),
        })),
        note,
    ))
}

pub(crate) fn stack_of(
    c: &Object,
    known: &Entries<RemotePool>,
    left_out: &[String],
) -> Result<RemoteStack, String> {
    if let Some(key) = other(c, &["stack", "start", "whenFull", "listWhenDormant"]) {
        return Err(format!(
            r#"names "{key}" beside "stack": a stacked entry has only "stack", "start", "whenFull" and "listWhenDormant""#
        ));
    }
    let names = c
        .get("stack")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .and_then(|a| a.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
        .ok_or("\"stack\" must be a non-empty array of pool names")?;
    let mut pools = Vec::new();
    for (i, &name) in names.iter().enumerate() {
        if names[..i].contains(&name) {
            return Err(format!(r#""stack" names "{name}" twice"#));
        }
        let pool = known.get(name).ok_or_else(|| {
            let why = if left_out.iter().any(|k| k == name) {
                "a pool left out for its own problem"
            } else {
                "which \"pools\" does not have"
            };
            format!(r#""stack" names "{name}", {why}"#)
        })?;
        pools.push(pool.clone());
    }
    let local = pools.iter().any(RemotePool::is_local);
    let mut mode = None;
    for pool in &mut pools {
        let RemotePool::Remote(p) = pool else {
            continue;
        };
        if p.defaults_environment_mode && local {
            p.lane.environment_mode = EnvironmentMode::MatchLocal;
        }
        if mode
            .replace(p.lane.environment_mode)
            .is_some_and(|m| m != p.lane.environment_mode)
        {
            return Err(r#""stack" mixes pools of different "environmentMode""#.into());
        }
    }
    if local && mode == Some(EnvironmentMode::RemoteKey) {
        return Err(r#""stack" has a "local" pool beside pools of "environmentMode" "remote-key"; they must be "match-local""#.into());
    }
    let start = start(c)?.unwrap_or_else(|| match pools.as_slice() {
        [RemotePool::Remote(p)] => p.lane.start_of(),
        _ => LaneStart::OnDemand,
    });
    let when_full = c
        .get("whenFull")
        .map_or(Some(WhenFull::Wait), |v| {
            v.as_str().and_then(WhenFull::parse)
        })
        .ok_or(r#""whenFull" must be "wait", "local" or "not-run""#)?;
    Ok(RemoteStack {
        pools,
        start,
        when_full,
        list_when_dormant: listing(c)?,
    })
}

impl RemoteSettings {
    pub fn stack_for(&self, root: &Path, common_dir: &Path) -> Option<(String, RemoteStack)> {
        find_entry(root, common_dir, |key| {
            if let Some(lane) = self.repositories.get(key) {
                return Some(RemoteStack {
                    pools: vec![RemotePool::Remote(Box::new(LanePool::legacy(lane)))],
                    start: lane.start_of(),
                    when_full: WhenFull::Wait,
                    list_when_dormant: lane.list_when_dormant.unwrap_or(true),
                });
            }
            self.stacks.get(key).cloned()
        })
    }
    /// A named slot may refer to a local pool. Legacy entries precede migrated stacks.
    pub fn lane_of_record<K: ?Sized>(
        &self,
        pool: Option<&str>,
        key: &K,
        provider: &str,
    ) -> Option<RemotePool>
    where
        JsString: PartialEq<K>,
    {
        if let Some(name) = pool {
            return self
                .pools
                .get::<str>(name)
                .filter(|p| provider == SLOT_PROVIDER || p.provider() == provider)
                .cloned();
        }
        if let Some(lane) = self.repositories.get(key) {
            return Some(RemotePool::Remote(Box::new(LanePool::legacy(lane))));
        }
        self.stacks
            .get(key)?
            .pools
            .iter()
            .find(|p| p.provider() == provider)
            .cloned()
    }
    pub fn machine_lane_of(&self, record: &MachineRecord) -> Option<LanePool> {
        match self.lane_of_record(
            match &record.pool {
                Some(name) => Some(name.as_str()?),
                None => None,
            },
            &record.repository_key,
            record.provider.as_str()?,
        )? {
            RemotePool::Remote(p) if record.provider == p.lane.provider.as_str() => Some(*p),
            _ => None,
        }
    }
}

/// A live pool without a cap overrides a previously loaded cap; a missing pool does not.
pub fn max_leases_of(env: &WorktreeEnv, pool: &str, loaded: Option<usize>) -> Option<usize> {
    load_remote_settings(env)
        .pools
        .get(pool)
        .map_or(loaded, RemotePool::max_leases)
}
