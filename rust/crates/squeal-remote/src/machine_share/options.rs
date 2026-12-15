use super::*;
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
pub type Live = Arc<dyn Fn(&Path) -> Liveness + Send + Sync>;
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;
pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Owned inputs for the borrowed `MachineRequest` made at each acquisition.
pub struct ShareOptions {
    pub env: Arc<WorktreeEnv>,
    pub lane: RemoteLane,
    pub repository_key: String,
    pub worktree_id: String,
    pub common_dir: PathBuf,
    pub remote_urls: Vec<String>,
    pub node_version: String,
    pub pool: Option<String>,
    pub slot: Option<Arc<dyn CarriedSlot>>,
    pub log: Log,
    pub note: Log,
    pub idle_released: Arc<dyn Fn(f64) + Send + Sync>,
    pub now: Clock,
    pub heartbeat: Duration,
    pub evict: Duration,
    pub daemon_live: Option<Live>,
}
impl ShareOptions {
    pub fn new(env: Arc<WorktreeEnv>, lane: RemoteLane, key: &str, id: &str, node: &str) -> Self {
        Self {
            common_dir: env.root().into(),
            env,
            lane,
            repository_key: key.into(),
            worktree_id: id.into(),
            node_version: node.into(),
            remote_urls: vec![],
            pool: None,
            slot: None,
            log: Arc::new(|_| {}),
            note: Arc::new(|_| {}),
            idle_released: Arc::new(|_| {}),
            now: Arc::new(now_ms),
            heartbeat: Duration::from_millis(HEARTBEAT_MS as u64),
            evict: Duration::from_millis(EXIT_EVICT_MS),
            daemon_live: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub id: String,
    pub provider: String,
    pub capabilities: MachineCapabilities,
    pub ssh: SshTarget,
    pub places: crate::provider::RemotePlaces,
    pub incarnation: u64,
    pub awake: bool,
    pub git_current: bool,
    pub(super) managed_git: bool,
}
