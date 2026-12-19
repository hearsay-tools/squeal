//! D11. Keep each complete export for later re-keying, outside SQLite's lifetime.
use std::{
    cmp::Reverse,
    fs,
    io::{self, Write},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(super) fn keep(store: &Path, hash: &str, bytes: &[u8]) -> io::Result<()> {
    let folder = store.with_file_name("exports");
    if folder.is_symlink() {
        return Ok(());
    }
    fs::create_dir_all(&folder)?;
    if folder.is_symlink() {
        return Ok(());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let partial = folder.join(format!("{hash}.{}.{now}.partial", std::process::id()));
    let mut out = fs::File::create_new(&partial)?;
    if let Err(e) = out
        .write_all(bytes)
        .and_then(|_| fs::rename(&partial, folder.join(hash)))
    {
        let _ = fs::remove_file(partial);
        return Err(e);
    }
    prune(&folder, hash)
}

fn prune(folder: &Path, kept: &str) -> io::Result<()> {
    let mut exports = vec![];
    let expired = SystemTime::now() - Duration::from_secs(600);
    for file in fs::read_dir(folder)?.flatten() {
        let Ok(name) = file.file_name().into_string() else {
            continue;
        };
        let mut parts = name.split('.');
        let hash = parts.next().unwrap_or_default();
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            continue;
        }
        let Ok(at) = file.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if name == hash {
            exports.push((Reverse(at), name));
        } else if at < expired
            && parts.next().is_some_and(digits)
            && parts.next().is_some_and(digits)
            && parts.eq(["partial"])
        {
            fs::remove_file(file.path())?;
        }
    }
    exports.sort_unstable();
    for (_, name) in exports.into_iter().skip(8) {
        if name != kept {
            fs::remove_file(folder.join(name))?;
        }
    }
    Ok(())
}
