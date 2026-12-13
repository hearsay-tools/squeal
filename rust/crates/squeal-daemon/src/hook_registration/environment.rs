use crate::{
    scratch::Scratch,
    socket::{Refusal, Settings},
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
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

/// No child ever runs here. The private directory must remain empty. Do not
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

/// One pre-engine call, including on an already running clone. Do not use
/// this as a fallback for an existing engine or return an environment from it.
pub fn before_engine<T>(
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
