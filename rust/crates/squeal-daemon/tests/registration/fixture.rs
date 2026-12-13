#[allow(dead_code)]
#[path = "../journal/fixture.rs"]
mod journal;
pub use journal::Repo;
use squeal_daemon::{registration::Owners, socket::Settings};
use squeal_scheduler::capacity::Capacity;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub fn end() -> Instant {
    Instant::now() + Duration::from_secs(15)
}
pub fn owners(repo: &Repo) -> Owners {
    Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap()),
        temp(repo),
        Duration::from_secs(1),
    )
    .unwrap()
}
pub fn settings(root: &Path) -> Settings {
    let node =
        PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap_or_else(|| "/usr/bin/true".into()));
    Settings {
        root: root.into(),
        home: root.parent().unwrap().into(),
        git: "/usr/bin/git".into(),
        env: [(
            "PATH".into(),
            squeal_worktree::path_first(&node, None).unwrap(),
        )]
        .into(),
        node,
        bundle: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
    }
}
pub fn temp(repo: &Repo) -> PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    let tmp = repo.root.parent().unwrap().join("owners");
    std::fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
    tmp
}
pub fn wait(mut done: impl FnMut() -> bool) {
    let limit = end();
    while !done() {
        assert!(Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(5));
    }
}
