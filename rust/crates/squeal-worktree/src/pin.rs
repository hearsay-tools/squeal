//! The project pin, not the environment-key identity (018 D18/D19, 032 D14).
use super::{WorktreeEnv, path_first, probe};
use squeal_keys::js::js_trim;
use std::collections::{BTreeMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinnedNode {
    /// Bare version without the optional leading `v`.
    Pinned { binary: PathBuf, version: String },
    /// Preserve the file's spelling in `wanted`, including the `v`.
    Unpinned {
        reason: UnpinnedReason,
        wanted: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnpinnedReason {
    NoPin,
    Range,
    TooOld,
    Missing,
    Session,
}

impl UnpinnedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoPin => "none",
            Self::Range => "range",
            Self::TooOld => "too-old",
            Self::Missing => "missing",
            Self::Session => "session",
        }
    }
}

/// The two Node-specific inputs to `squeal_wire::client::Launch`.
pub struct NodeLaunch {
    pub program: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
}

impl WorktreeEnv {
    /// Call only after releasing store reads. No probe for an ineligible pin.
    pub fn pinned_node(&self) -> PinnedNode {
        self.pinned_node_until(Instant::now() + SEARCH_LIMIT)
    }

    /// The caller can shorten the overall search budget, never extend it.
    pub fn pinned_node_until(&self, deadline: Instant) -> PinnedNode {
        let deadline = deadline.min(Instant::now() + SEARCH_LIMIT);
        let wanted = [".node-version", ".nvmrc"].into_iter().find_map(|name| {
            let text = read(&self.root.join(name))?;
            text.lines()
                .map(|line| js_trim(line.split('#').next().unwrap()))
                .find(|value| !value.is_empty())
                .map(str::to_owned)
        });
        let session = read(&self.root.join("squeal.config.json"))
            .and_then(|text| squeal_json::parse(&text).ok())
            .is_some_and(|config| config["node"].as_str() == Some("session"));
        let reason = if session {
            UnpinnedReason::Session
        } else if let Some(text) = &wanted {
            match exact(text) {
                None => UnpinnedReason::Range,
                Some((_, major, minor)) if (major, minor) < FLOOR => UnpinnedReason::TooOld,
                Some((version, _, _)) => {
                    if let Some(binary) = self.lookup(version, deadline) {
                        return PinnedNode::Pinned {
                            binary,
                            version: version.into(),
                        };
                    }
                    UnpinnedReason::Missing
                }
            }
        } else {
            UnpinnedReason::NoPin
        };
        PinnedNode::Unpinned { reason, wanted }
    }

    /// Only a resolved project pin changes PATH. No implicit Node fallback.
    pub fn node_launch(&self, pin: &PinnedNode) -> io::Result<Option<NodeLaunch>> {
        let mut env = self.vars.clone();
        let program = match pin {
            PinnedNode::Pinned { binary, .. } => {
                let path = env.get(OsStr::new("PATH")).map(OsString::as_os_str);
                env.insert("PATH".into(), path_first(binary, path)?);
                binary.clone()
            }
            PinnedNode::Unpinned { .. } => match &self.session_node {
                Some(node) => node.clone(),
                None => return Ok(None),
            },
        };
        Ok(Some(NodeLaunch { program, env }))
    }

    fn lookup(&self, version: &str, deadline: Instant) -> Option<PathBuf> {
        let expected = format!("v{version}");
        if let Some(node) = &self.session_node
            && let Some(binary) = self.versions.session(self, node, &expected, deadline)
        {
            return Some(binary);
        }
        for binary in self.managers(version) {
            if Instant::now() >= deadline {
                return None;
            }
            if self.versions.version(self, &binary, deadline).as_deref() == Some(&expected) {
                return Some(binary);
            }
        }
        let mut seen = HashSet::new();
        if let Some(real) = self.session_node().and_then(|p| p.canonicalize().ok()) {
            seen.insert(real);
        }
        let path = self.vars.get(OsStr::new("PATH"))?;
        for dir in std::env::split_paths(path).filter(|dir| dir.is_absolute()) {
            if Instant::now() >= deadline {
                break;
            }
            let candidate = dir.join("node");
            if let Ok(real) = candidate.canonicalize()
                && seen.insert(real)
                && let Some(binary) = probe::shim(self, &candidate, &expected, deadline)
            {
                return Some(binary);
            }
        }
        None
    }

    fn managers(&self, version: &str) -> Vec<PathBuf> {
        let home = self.home();
        let dir = |key: &str, default: PathBuf| {
            self.vars
                .get(OsStr::new(key))
                .map_or(default, PathBuf::from)
        };
        let data = dir("XDG_DATA_HOME", home.join(".local/share"));
        let mut paths =
            vec![dir("NVM_DIR", home.join(".nvm")).join(format!("versions/node/v{version}"))];
        let fnm = match self.vars.get(OsStr::new("FNM_DIR")) {
            Some(path) => vec![PathBuf::from(path)],
            None => vec![
                data.join("fnm"),
                home.join(".fnm"),
                home.join("Library/Application Support/fnm"),
            ],
        };
        for path in fnm {
            paths.push(path.join(format!("node-versions/v{version}/installation")));
        }
        paths.extend([
            dir("VOLTA_HOME", home.join(".volta"))
                .join("tools/image/node")
                .join(version),
            dir("ASDF_DATA_DIR", home.join(".asdf"))
                .join("installs/nodejs")
                .join(version),
            dir("MISE_DATA_DIR", data.join("mise"))
                .join("installs/node")
                .join(version),
            dir("N_PREFIX", "/usr/local".into())
                .join("n/versions/node")
                .join(version),
        ]);
        paths
            .into_iter()
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("bin/node"))
            .collect()
    }
}

// Like readPin/loadConfigFile, an unreadable input supplies no value. Do
// not hang opening a FIFO or allocate without limit on a special file.
fn read(path: &Path) -> Option<String> {
    const LIMIT: u64 = 1024 * 1024;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= LIMIT as usize).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

const SEARCH_LIMIT: Duration = Duration::from_secs(5);
const FLOOR: (u32, u32) = (22, 19);

fn exact(text: &str) -> Option<(&str, u32, u32)> {
    let bare = text.strip_prefix('v').unwrap_or(text);
    let mut parts = bare.split('.');
    let mut component = || {
        let s = parts.next()?;
        // Digit strings too large for u32 still exceed the floor.
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().unwrap_or(u32::MAX))
    };
    let major = component()?;
    let minor = component()?;
    component()?;
    parts.next().is_none().then_some((bare, major, minor))
}

#[test]
fn floor_matches_engines() {
    let package = squeal_json::parse(include_str!("../../../../package.json")).unwrap();
    assert_eq!(
        package["engines"]["node"].as_str().unwrap(),
        format!(">={}.{}", FLOOR.0, FLOOR.1)
    );
}
