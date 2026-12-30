//! No global temp root. Each run owns a private directory, including on early returns.
use squeal_worktree::WorktreeEnv;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const REPORTER: &str = include_str!("../../../../../src/runners/pytest/runtime/squeal_pytest.py");
const SITE: &str = include_str!("../../../../../src/runners/pytest/runtime/sitecustomize.py");

pub(super) struct Scratch(pub PathBuf, fs::File);
impl Scratch {
    pub fn new(tree: &WorktreeEnv) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        fs::create_dir_all(tree.temp())?;
        let temp = tree.temp().canonicalize()?;
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = temp.join(format!("pytest-{}-{id}", std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => {
                    let pin = fs::File::open(&dir)?;
                    return Ok(Self(dir, pin));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// Pin the inode, not just its name. A removed/recreated directory belongs
    /// to somebody else, including any logs now at our former paths.
    pub fn check(&self) -> io::Result<()> {
        let current = fs::symlink_metadata(&self.0)?;
        let ours = self.1.metadata()?;
        if (current.dev(), current.ino()) != (ours.dev(), ours.ino()) {
            return Err(io::Error::other(format!(
                "pytest scratch replaced: {}",
                self.0.display()
            )));
        }
        Ok(())
    }

    pub fn materialize(&self, computed_plugins: bool) -> io::Result<PathBuf> {
        let dir = self.0.join("runtime");
        fs::create_dir(&dir)?;
        let reporter = dir.join("squeal_pytest.py");
        fs::write(&reporter, REPORTER)?;
        if computed_plugins {
            use std::io::Write;
            fs::OpenOptions::new()
                .append(true)
                .open(reporter)?
                .write_all(include_bytes!("plugins.py"))?;
        }
        fs::write(dir.join("sitecustomize.py"), SITE)?;
        fs::write(self.0.join("pytest.ini"), "[pytest]\n")?;
        Ok(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if self.check().is_ok()
            && let Err(e) = fs::remove_dir_all(&self.0)
            && e.kind() != io::ErrorKind::NotFound
        {
            eprintln!("pytest: cannot clean {}: {e}", self.0.display());
        }
    }
}
