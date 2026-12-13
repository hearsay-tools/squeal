#[allow(dead_code)]
mod journal {
    use super::super::daemon as squeal_daemon;
    include!("../journal/fixture.rs");
}
use super::daemon::{registration::Owners, socket::Settings};
pub use journal::Repo;
use squeal_scheduler::capacity::Capacity;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub fn end() -> Instant {
    Instant::now() + Duration::from_secs(15)
}
#[allow(dead_code)]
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
