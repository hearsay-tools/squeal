use crate::{
    hook_presence::{self, Decision, Git, LegacyChange},
    scratch::Scratch,
    socket::{Refusal, Settings},
    stop_facts,
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
    time::Instant,
};

fn separate(scratch: &Scratch, root: &Path, temp: &Path) -> Result<(), Refusal> {
    scratch.validate_root(root).map_err(|_| Refusal::Invalid)?;
    // Same private layout as service::temp. A linked root must also stay
    // clear of the main repository containing the common directory.
    let lock = scratch.launch_lock().map_err(|_| Refusal::Invalid)?;
    let main = lock.ancestors().nth(3).ok_or(Refusal::Invalid)?;
    if [main, root]
        .iter()
        .any(|r| temp.starts_with(r) || r.starts_with(temp))
    {
        return Err(Refusal::Invalid);
    }
    Ok(())
}

/// Rebuild the selected engine's environment using its pinned handle.temp().
/// The caller checks settings equality and keeps that registration alive.
pub fn environment(
    scratch: &Scratch,
    settings: &Settings,
    temp: &Path,
) -> Result<WorktreeEnv, Refusal> {
    separate(scratch, &settings.root, temp)?;
    let meta = temp.symlink_metadata().map_err(|_| Refusal::Invalid)?;
    if !meta.is_dir()
        || meta.mode() & 0o7777 != 0o700
        || meta.uid() != rustix::process::geteuid().as_raw()
        || temp
            .canonicalize()
            .map_err(|_| Refusal::Invalid)?
            .as_os_str()
            != temp.as_os_str()
    {
        return Err(Refusal::Invalid);
    }
    WorktreeEnv::new(
        settings.root.clone(),
        temp.into(),
        settings.home.clone(),
        settings.git.clone(),
        Some(settings.node.clone()),
        settings.env.clone(),
    )
    .map_err(|_| Refusal::Invalid)
}

/// The private directory must be empty at the end of each attempt. Do not
/// sweep the socket parent or follow unexpected entries on cleanup.
struct Attempt<'a>(Option<&'a Path>);
impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if let Some(path) = self.0 {
            // Unwinding. Normal returns report cleanup errors below.
            let _ = fs::remove_dir(path);
        }
    }
}

/// One childless pre-engine call, including on an already running clone. Do not use
/// this as a fallback for an existing engine or return an environment from it.
pub fn before_engine<T>(
    scratch: &Scratch,
    settings: &Settings,
    run: impl FnOnce(&WorktreeEnv) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    scoped(scratch, settings, run)
}

fn scoped<T>(
    scratch: &Scratch,
    settings: &Settings,
    run: impl FnOnce(&WorktreeEnv) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let socket = scratch.socket().map_err(|_| Refusal::Invalid)?;
    let parent = socket.parent().ok_or(Refusal::Invalid)?;
    separate(scratch, &settings.root, parent)?;
    let mut nonce = [0; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut nonce))
        .map_err(|_| Refusal::Failed)?;
    let path = parent.join(format!("hook-{:032x}", u128::from_be_bytes(nonce)));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .map_err(|_| Refusal::Failed)?;
    let mut attempt = Attempt(Some(&path));
    let result = environment(scratch, settings, &path).and_then(|env| run(&env));
    attempt.0 = None;
    fs::remove_dir(&path).map_err(|_| Refusal::Failed)?;
    result
}

impl Git<'_> {
    fn attempt<T>(
        &self,
        deadline: Instant,
        run: impl FnOnce(&WorktreeEnv) -> io::Result<T>,
    ) -> io::Result<T> {
        self.settings.check_size()?;
        if !self.settings.env.contains_key(std::ffi::OsStr::new("PATH")) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let result = scoped(self.scratch, self.settings, |env| Ok(run(env)))
            .map_err(|why| io::Error::other(format!("private Git environment: {why:?}")))??;
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(result)
    }

    /// Run 130 before ensure. Acquire authority only in `write`, after the
    /// print, release it before returning, and reobserve before admission.
    pub fn preflight(
        &self,
        at: i64,
        deadline: Instant,
        write: impl FnOnce(LegacyChange) -> io::Result<bool>,
    ) -> io::Result<Decision> {
        self.attempt(deadline, |env| {
            hook_presence::StopCheck::validated(self.scratch, env, at, deadline)?
                .finish(false, write)
                .map(|proof| proof.decision())
        })
    }

    /// 184: split after Git and temp cleanup. Resume the original owner or
    /// fail before applying any changes. Never adopt a raced decision.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn strict_preflight(
        &self,
        at: i64,
        deadline: Instant,
    ) -> io::Result<hook_presence::StopCheck<'_>> {
        self.attempt(deadline, |env| {
            hook_presence::StopCheck::validated(self.scratch, env, at, deadline)
        })
    }

    /// 115's one-call no-edit fallback, not a stop mark print. `None` grants
    /// no exemption. Recheck the decision inputs at the owner after Git.
    pub fn clean_head(&self, deadline: Instant) -> io::Result<Option<String>> {
        self.attempt(deadline, |env| {
            Ok(stop_facts::clean_head(self.scratch, env, deadline))
        })
    }
}
