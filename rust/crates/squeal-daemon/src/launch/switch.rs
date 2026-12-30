//! 032-1161: both installers lock the native directory from before stopping
//! the old daemons through publication. A killed installer drops the lock.
//! Detached children get no HOME: the installed binary itself names the lock.
use std::{fs, path::Path};

pub fn switching(program: &Path) -> bool {
    let home = program
        .ancestors()
        .nth(3)
        .filter(|dir| dir.ends_with("versions") && program.ends_with("bin/squeal"))
        .and_then(Path::parent)
        .map(Path::to_owned)
        .or_else(|| std::env::var_os("SQUEAL_NATIVE_HOME").map(Into::into));
    home.filter(|path| path.is_dir())
        .and_then(|path| fs::File::open(path).ok())
        .is_some_and(|file| matches!(file.try_lock_shared(), Err(fs::TryLockError::WouldBlock)))
}
