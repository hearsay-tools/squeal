//! A private directory for the user config tests, and the load they call.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::{UserConfig, load_user_config};

/// `load_user_config` of a file the test expects to be read, not refused.
pub(super) fn load(path: &Path, cpus: usize) -> UserConfig {
    load_user_config(path, cpus).unwrap_or_else(|e| panic!("refused {}: {e}", path.display()))
}

pub(super) struct Dir(pub(super) PathBuf);
impl Dir {
    pub(super) fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("squeal-user-config-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }
    pub(super) fn file(&self, text: &str) -> PathBuf {
        let path = self.0.join("config.json");
        fs::write(&path, text).unwrap();
        path
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
