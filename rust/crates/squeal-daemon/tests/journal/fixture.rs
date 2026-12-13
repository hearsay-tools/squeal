use squeal_daemon::{
    journal::{Journal, Progress},
    results::Notification,
    scratch::Scratch,
    writer::{self, Writer, Writers},
};
use squeal_engine::assembly::Registration;
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("sh")
        .args(["-c", "umask 077; exec git \"$@\"", "git"])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
pub struct Repo {
    _writers: Writers,
    pub writer: Writer,
    pub scratch: Scratch,
    pub root: PathBuf,
    _tmp: tempfile::TempDir,
}
impl Repo {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(root.join("tracked"), "hello").unwrap();
        git(&root, &["add", "."]);
        git(
            &root,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "init",
            ],
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        Self {
            writer: writers.writer(StoreKind::Main),
            scratch,
            root,
            _writers: writers,
            _tmp: tmp,
        }
    }
    pub fn start(&self, incarnation: &str) -> Journal {
        let tmp = self.root.parent().unwrap().join(incarnation);
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        let env = WorktreeEnv::new(
            self.root.clone(),
            tmp.clone(),
            tmp,
            "/usr/bin/git".into(),
            Some("/usr/bin/true".into()),
            [("PATH".into(), "/usr/bin:/bin".into())].into(),
        )
        .unwrap();
        let reg = Registration::new(env, "/unused".into(), incarnation.into());
        Journal::start(&self.scratch, &self.writer, reg, 0, 100).unwrap()
    }
    pub fn read<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> rusqlite::Result<T>) -> T {
        writer::snapshot(&self.scratch, StoreKind::Main, f).unwrap()
    }
}
pub fn commit(j: &mut Journal) -> Vec<Notification> {
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(5));
        match j.poll(9999).unwrap() {
            Progress::Idle => panic!("missing write"),
            Progress::Committed(v) => return v,
            Progress::Pending => thread::sleep(Duration::from_millis(1)),
        }
    }
}
