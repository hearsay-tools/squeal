use super::*;
const FORBIDS: &str =
    "this repository's squeal.config.json forbids remote lanes (remote.allowed: false)";
fn core_worktree(common: &Path) -> Option<PathBuf> {
    let config = std::fs::read_to_string(common.join("config")).ok()?;
    let mut core = false;
    for line in config.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            core = header
                .trim_start()
                .split([']', ' ', '\t', '"'])
                .next()?
                .eq_ignore_ascii_case("core");
            continue;
        }
        if core
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("worktree")
            && !value.trim().is_empty()
        {
            let path = value.trim();
            return Some(
                common.join(
                    path.strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or(path),
                ),
            );
        }
    }
    None
}
fn repository_root(root: &Path, common: &Path) -> PathBuf {
    let matches = |path: &Path| {
        squeal_store::layout::git_dir_of(path)
            .ok()
            .flatten()
            .and_then(|p| p.canonicalize().ok())
            .is_some_and(|p| Some(p) == common.canonicalize().ok())
    };
    if matches(root) {
        return root.into();
    }
    core_worktree(common)
        .into_iter()
        .chain(common.parent().map(Path::to_owned))
        .find(|p| matches(p))
        .and_then(|p| p.canonicalize().ok())
        .unwrap_or_else(|| common.into())
}
/// Select the same repository and pool stack before any worktree registers.
pub fn configured_remote(common: &Path, pools: PathBuf) -> bool {
    let mut omitted = Omitted::default();
    let settings = load_remote_settings_at(pools, &mut omitted);
    let root = repository_root(common, common);
    omitted.file_or_pool
        || (!omitted.repositories.is_empty()
            && find_entry(&root, common, |key| omitted.repositories.get(key)).is_some())
        || settings
            .stack_for(&root, common)
            .is_some_and(|(_, stack)| stack.pools.iter().any(|p| p.lane().is_some()))
}

impl DaemonOptions {
    // Like scheduler D1.1: stop at a complete deferred selector, including
    // coverage of all listed entries by separate whole-project groups.
    pub(super) fn eager(&self, kind: RemoteRunner) -> bool {
        if kind == RemoteRunner::Jest {
            return true;
        }
        let p = (self.policy)();
        let key = kind.key();
        let mut entries = p
            .policy
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|v| &v["name"])
            .collect::<Vec<_>>();
        let listed = kind != RemoteRunner::Vitest;
        if listed && entries.is_empty() {
            return false;
        }
        let Ok(facts) = squeal_policy::facts::PolicyFacts::of(self.env.root(), &p) else {
            return true;
        };
        for g in facts.groups() {
            let entry = g
                .index
                .and_then(|i| p.policy.get("checks")?.as_array()?.get(i));
            if entry.is_some_and(|e| e.get("lint").is_some() || e["runner"] != key) {
                continue;
            }
            if g.at == "edit" || g.at == "pause" {
                return true;
            }
            if let Some(e) = entry
                && e.get("tests").is_none()
            {
                let Some(project) = e.get("project") else {
                    return false;
                };
                entries.retain(|v| *v != project);
                if listed && entries.is_empty() {
                    return false;
                }
            }
        }
        false
    }
    fn clear(&self, topic: &str) {
        if (self.last_note)(topic).is_some_and(|s| !s.is_empty()) {
            self.say("", topic)
        }
    }
}
pub fn create_daemon_remote(options: DaemonOptions) -> Result<Option<DaemonRemote>> {
    Ok(create_with_defer(options, false)?.0)
}
pub fn create_daemon_remote_deferred(
    options: DaemonOptions,
) -> Result<(Option<DaemonRemote>, bool)> {
    create_with_defer(options, true)
}
fn create_with_defer(
    options: DaemonOptions,
    defer_start: bool,
) -> Result<(Option<DaemonRemote>, bool)> {
    let o = Arc::new(options);
    let settings = load_remote_settings(&o.env);
    if let Some(text) = settings.note() {
        o.say(&text, REMOTE_SETTINGS_TOPIC)
    }
    let root = repository_root(o.env.root(), &o.common_dir);
    let Some((key, stack)) = settings.stack_for(&root, &o.common_dir) else {
        o.clear(REMOTE_POOL_TOPIC);
        if (o.last_note)(REMOTE_TOPIC).is_some() {
            o.say("no remote lane: every run is here", REMOTE_TOPIC)
        }
        o.clear(REMOTE_SUMMARY_TOPIC);
        return Ok((None, false));
    };
    let legacy = match stack.pools.as_slice() {
        [RemotePool::Remote(l)] if l.name.is_none() => Some(l.as_ref()),
        _ => None,
    };
    let target = legacy.map_or_else(|| stack_label(&stack), |l| l.lane.label().to_owned());
    let allowed = RemotePolicy::from(&(o.policy)()).pools_allowed(&stack);
    if legacy.is_some() || allowed == Eligibility::None || o.cli.is_none() {
        o.clear(REMOTE_POOL_TOPIC)
    }
    if allowed == Eligibility::None || o.cli.is_none() {
        let reason = if allowed == Eligibility::None {
            FORBIDS
        } else {
            "this daemon starts no runner hosts"
        };
        o.say(
            &format!("remote {target} not used: {reason}; every run is here"),
            REMOTE_TOPIC,
        );
        return Ok((None, false));
    }
    if allowed == Eligibility::Local && stack.pools.iter().any(|p| !p.is_local()) {
        o.say(
            &format!("remote pools in {target} not used: {FORBIDS}; only local pools apply"),
            REMOTE_TOPIC,
        )
    }
    if let Some(lane) = legacy {
        let pool = Pool::new(o.clone(), key, lane.clone(), None)?;
        let l = &lane.lane;
        let runs = format!(
            "{} runs of {}",
            tiers_text(&l.lanes),
            l.runners
                .iter()
                .map(|r| r.id())
                .collect::<Vec<_>>()
                .join(", ")
        );
        let status = if pool.dormant() {
            DORMANT_TEXT.to_owned()
        } else if l.runners.iter().any(|&r| o.eager(r)) {
            let meanwhile = if l.when_lost == WhenLost::Local {
                "run here"
            } else {
                "are not run"
            };
            let kept = pool.kept_eager_by().map_or_else(String::new, |r| {
                format!(
                    " (started at once: {} runs here, not on the remote)",
                    r.id()
                )
            });
            format!("connecting; {runs} {meanwhile} until it answers{kept}")
        } else {
            format!(
                "connects at the first {}",
                runs.replacen(" runs ", " run ", 1)
            )
        };
        o.say(&format!("remote {target}: {status}"), REMOTE_TOPIC);
        pool.summarize();
        return Ok((Some(DaemonRemote::Legacy(pool)), false));
    }
    let eager = stack.start == LaneStart::Eager;
    let mut r = RouterOptions::new(o.env.clone(), &key, stack);
    configure_router(&mut r, o.policy.clone());
    r.room.now = o.now.clone();
    r.room.daemon_live = o.daemon_live.clone();
    r.log = o.log.clone();
    r.failed = o.failed.clone();
    r.heartbeat = o.heartbeat;
    r.lease_retry = o.lease_retry;
    r.defer_start = defer_start;
    r.on_bound = o.on_bound.clone();
    let out = o.clone();
    r.say = Arc::new(move |line, topic| out.say(line, topic));
    r.machine_records(&verified_reader(|k| (o.get_meta)(k)));
    Ok((
        Some(DaemonRemote::Stack(create_pool_router(r, move |ctx| {
            Pool::new(o.clone(), key.clone(), ctx.lane.clone(), Some(ctx))
        })?)),
        eager,
    ))
}
