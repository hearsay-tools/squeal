//! Standalone gates keep diagnostics, not a second SQLite writer. A failed
//! copy is a warning, never a reason to change a test's verdict.
use super::{cache, runner::Evidence};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Logs(HashMap<&'static str, PathBuf>);
impl Logs {
    pub fn path(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.to_str()
    }
    pub fn retain(&mut self, root: &Path, name: &'static str, file: &str, ev: &Evidence) {
        if let Some(src) = &ev.log
            && let Err(e) = self.keep(root, name, file, ev, src)
        {
            eprintln!("squeal code: {name} log for {file} was not kept: {e}");
        }
    }
    fn keep(
        &mut self,
        root: &Path,
        name: &'static str,
        file: &str,
        ev: &Evidence,
        src: &Path,
    ) -> io::Result<()> {
        let store = cache::paths(root).ok_or_else(|| io::Error::other("no git directory"))?;
        let runs = store.dir.join("runs");
        for p in [&store.dir, &runs] {
            if let Err(e) = fs::DirBuilder::new().mode(0o700).create(p)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e);
            }
            check_dir(p, 0o002)?;
        }
        let existing = self.0.get(name);
        if let Some(path) = existing {
            check_dir(path, 0o077)?;
        }
        // One private folder per runner, then one per additional failed file,
        // so the host's fixed output names can never overwrite another run.
        let dir = tempfile::Builder::new()
            .prefix(if existing.is_some() { "run-" } else { "gate-" })
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(existing.unwrap_or(&runs))?;
        let mut summary = create(&dir.path().join("failure.log"))?;
        writeln!(summary, "{file}: {}", ev.why.as_deref().unwrap_or(ev.end))?;
        for failure in &ev.failures {
            writeln!(summary, "{}", squeal_json::to_string(failure))?;
        }
        copy_logs(src, dir.path(), 0)?;
        self.0.entry(name).or_insert(dir.keep());
        Ok(())
    }
}
fn check_dir(path: &Path, forbidden: u32) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.uid() != squeal_presence::host::uid() || meta.mode() & forbidden != 0
    {
        return Err(io::Error::other(format!(
            "unsafe log directory {}",
            path.display()
        )));
    }
    Ok(())
}
fn create(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}
// Only adapter diagnostics, not coverage payloads, trees of arbitrary depth,
// links or special files a project may have left in the scratch directory.
fn copy_logs(src: &Path, dest: &Path, depth: u8) -> io::Result<()> {
    if !fs::symlink_metadata(src)?.is_dir() {
        return Err(io::Error::other("log source is not a directory"));
    }
    for child in fs::read_dir(src)? {
        let child = child?;
        let kind = child.file_type()?;
        let target = dest.join(child.file_name());
        if kind.is_dir() && ((depth == 0 && child.file_name() == "node-test") || depth == 1) {
            fs::DirBuilder::new().mode(0o700).create(&target)?;
            copy_logs(&child.path(), &target, depth + 1)?;
        } else if kind.is_file()
            && (matches!(
                target.extension().and_then(|e| e.to_str()),
                Some("log" | "ndjson")
            ) || child.file_name() == "run.json"
                || (depth == 0 && child.file_name() == "report.json"))
            && child.file_name() != "failure.log"
        {
            let mut input = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(child.path())?;
            let meta = input.metadata()?;
            if meta.is_file() && meta.nlink() == 1 {
                io::copy(&mut input, &mut create(&target)?)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_root_report_json_but_skips_arbitrary_json() {
        let src = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        fs::write(src.path().join("report.json"), r#"{"completedFiles":[]}"#).unwrap();
        fs::write(src.path().join("run.json"), r#"{"ok":false}"#).unwrap();
        fs::write(src.path().join("vitest.log"), "marker\n").unwrap();
        fs::write(src.path().join("other.json"), r#"{"ignored":true}"#).unwrap();
        copy_logs(src.path(), dest.path(), 0).unwrap();
        assert_eq!(
            fs::read_to_string(dest.path().join("report.json")).unwrap(),
            r#"{"completedFiles":[]}"#
        );
        assert!(dest.path().join("run.json").is_file());
        assert!(dest.path().join("vitest.log").is_file());
        assert!(!dest.path().join("other.json").exists());
        assert_eq!(
            fs::metadata(dest.path().join("report.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    #[test]
    fn ancestor_check_allows_owned_0775_but_refuses_world_writable() {
        let dir = tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o775)).unwrap();
        check_dir(dir.path(), 0o002).unwrap();
        assert!(check_dir(dir.path(), 0o077).is_err());
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o777)).unwrap();
        assert!(check_dir(dir.path(), 0o002).is_err());
    }
}
