// The library fault probes use registration but not the journal drivers.
#[allow(dead_code)]
pub mod journal;
use super::daemon::{
    registration::{Handle, Owners},
    socket::Settings,
};
pub use journal::Repo;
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
#[track_caller]
pub fn wait(done: impl FnMut() -> bool) {
    crate::poll::until(end(), 5, done);
}
/// One comparison with the disk beside an edit of the test. macOS can tell of
/// that edit while the comparison runs. The engine then answers `WouldBlock`,
/// ask again, as the hooks do. Linux tells of it before, so one ask is enough.
#[allow(dead_code)]
pub fn compared<T>(mut ask: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let by = end();
    loop {
        match ask() {
            Err(e)
                if cfg!(target_os = "macos")
                    && e.kind() == std::io::ErrorKind::WouldBlock
                    && Instant::now() < by =>
            {
                eprintln!("the engine was told of an edit meanwhile: asked again");
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}
/// The first failure is told, and the file has run once more. Not for the
/// library fault probes.
#[allow(dead_code)]
#[track_caller]
pub fn failed(h: &Handle) {
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    wait(|| {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        files.iter().all(|f| !f.looks_again) && !h.last().unwrap().running
    });
}

pub fn single_slot(repo: &Repo) -> (Owners, Capacity) {
    let capacity = Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let owners = Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        capacity.clone(),
        temp(repo),
        Duration::from_secs(30),
    )
    .unwrap();
    (owners, capacity)
}

pub const BLOCK: &str = r#"import test from 'node:test';
import {existsSync,appendFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('works',async()=>{
 const dir=tmpdir();appendFileSync(dir+'/starts','x');
 const end=Date.now()+15000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
 throw Error('failed');
});"#;
