//! A registration's host pool settings (row 032-372): the `host::Config` and the one note
//! TypeScript 0.1.812's daemon reads at start (`capacityReader`, `#poolCapacity` and
//! `repositoryRootOf` in `src/core/daemon/`, 011 C10, 021 D18), from the registered worktree's
//! own id, root, common dir and environment (032 D14), never the launching shell's.
//!
//! [`resolve`] reads the user config and the repository's git layout through nonblocking
//! descriptors, with no git process. It is still file I/O with no time bound, so it runs once per
//! registration on the starting root's own owner, during its asynchronous startup (row 032-410),
//! never on the socket thread, on the host agent or under the registry lock (C10: an edit
//! applies to daemons started after). No process environment is read or changed.

mod repository;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use squeal_policy::user::load_user_config;
use squeal_presence::host::{HostEnv, user_config_path};
use squeal_scheduler::capacity::host::{Config, Project};

pub use repository::repository_root;

/// What one registration supplies.
pub struct Inputs<'a> {
    /// The stored worktree id the marks state.
    pub worktree_id: &'a str,
    /// The registered worktree root, as stored.
    pub root: &'a Path,
    /// The clone's git common dir.
    pub common_dir: &'a Path,
    /// The worktree's environment ([`host_env`]): names the user config.
    pub env: &'a HostEnv,
    /// The CPUs the daemon process may use (`availableParallelism()`,
    /// `squeal_presence::host::host_load().cpus`).
    pub cpus: usize,
}

/// The registration's settings for the host agent.
#[derive(Clone, Debug, PartialEq)]
pub struct HostSettings {
    pub config: Config,
    pub user_group_slots: bool,
    /// The user config read: the note names it, and its newest stored note is keyed by it.
    pub path: PathBuf,
    /// `capacity.projects`' key for this worktree: its repository's main worktree root, or
    /// the common dir where Git records none.
    pub repository: PathBuf,
    /// The user config's problems and cut, one line, before deduplication ([`Self::note_after`]).
    pub note: Option<String>,
}

impl HostSettings {
    /// The note to persist, given the newest persisted note whose text starts with
    /// [`Self::path`]: none when that already says the same (`capacityReader` at start).
    pub fn note_after(&self, last: Option<&str>) -> Option<&str> {
        self.note.as_deref().filter(|note| Some(*note) != last)
    }
}

/// The worktree's `HostEnv` from its registered variables, `home` standing in for an unset or
/// empty `HOME` (the same fallback `WorktreeEnv` takes).
pub fn host_env(vars: &BTreeMap<OsString, OsString>, home: &Path) -> HostEnv {
    let var = |name: &str| {
        vars.get(&OsString::from(name))
            .map(|v| v.to_string_lossy().into_owned())
    };
    let home = home.to_string_lossy().into_owned();
    HostEnv::from_env(&var, &|| home.clone())
}

/// The settings of one registration. A missing, unreadable or malformed user config is its
/// defaults and a note, as in TypeScript, and an unreadable layout names the common dir. The
/// error is [`load_user_config`]'s refusal (a FIFO, a device, a file too large to read): the
/// registration must not run work under guessed limits. Its text names the user config, the
/// reason and a remedy.
pub fn resolve(inputs: &Inputs<'_>) -> io::Result<HostSettings> {
    let path = user_config_path(inputs.env);
    let user = load_user_config(&path, inputs.cpus)?;
    let repository = repository_root(inputs.root, inputs.common_dir);
    let project = user.project_slots(&repository).map(|slots| Project {
        id: repository.to_string_lossy().into_owned(),
        slots,
    });
    let config = Config {
        id: inputs.worktree_id.to_owned(),
        host_slots: user.host_slots,
        cpus: inputs.cpus,
        background_share: user.background_share,
        project,
        // The TypeScript daemon always gives its pool its log.
        log: true,
    };
    Ok(HostSettings {
        config,
        user_group_slots: user.user_group_slots,
        note: user.note(),
        path,
        repository,
    })
}
