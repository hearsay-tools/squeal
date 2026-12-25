//! 032-711: a runner that outlived its daemon can make a folder of ours again,
//! with the mode of its umask, after something else removed it.
use super::geteuid;
use std::{
    fs, io,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

/// Makes `path` private again through its own descriptor. Only for a folder
/// below one that is private already, so that nobody else can have put
/// anything in. A link, another user, another place or a mode that stays wrong
/// is refused. True: it was healed.
pub(crate) fn private_again(path: &Path) -> io::Result<bool> {
    let refused = || io::Error::other(format!("not our private folder: {}", path.display()));
    let dir = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(path)
        .map_err(|_| refused())?;
    let ours = || -> io::Result<u32> {
        let (held, named) = (dir.metadata()?, path.symlink_metadata()?);
        if (held.dev(), held.ino()) != (named.dev(), named.ino())
            || !named.is_dir()
            || named.uid() != geteuid().as_raw()
            || path.canonicalize()?.as_os_str() != path.as_os_str()
        {
            return Err(refused());
        }
        Ok(named.mode() & 0o7777)
    };
    if ours()? == 0o700 {
        return Ok(false);
    }
    dir.set_permissions(fs::Permissions::from_mode(0o700))?;
    if ours()? != 0o700 {
        return Err(refused());
    }
    Ok(true)
}
