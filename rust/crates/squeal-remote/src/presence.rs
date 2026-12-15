//! A path is evidence only in the filesystem where the machine was acquired (026-37).
use std::{fs, io::ErrorKind, path::Path, sync::OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorktreePresence {
    Present,
    Gone,
    Unknown,
}

pub fn worktree_presence(path: &Path) -> WorktreePresence {
    match fs::symlink_metadata(path) {
        Ok(_) => WorktreePresence::Present,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            WorktreePresence::Gone
        }
        Err(_) => WorktreePresence::Unknown,
    }
}

pub fn scope_at(host: &str, namespace: &Path) -> String {
    match fs::read_link(namespace) {
        Ok(link) if !link.as_os_str().is_empty() => format!("{host} {}", link.display()),
        _ => host.to_owned(), // macOS, or no readable procfs
    }
}

pub fn machine_scope() -> &'static str {
    static SCOPE: OnceLock<String> = OnceLock::new();
    SCOPE.get_or_init(|| {
        scope_at(
            &rustix::system::uname().nodename().to_string_lossy(),
            Path::new("/proc/self/ns/mnt"),
        )
    })
}
