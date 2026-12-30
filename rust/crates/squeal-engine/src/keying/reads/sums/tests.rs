use super::*;
use crate::{
    install::DiskInstall,
    keying::{names::Names, reads::Inputs},
    listing::Listing,
    revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger},
};
use squeal_keys::{digest::sha1_hex, files::ObjectFormat};
use squeal_worktree::WorktreeEnv;
use std::{
    cell::Cell,
    fs::{self, File, FileTimes},
    io,
    os::unix::fs::{DirBuilderExt, symlink},
    path::PathBuf,
    process::Command,
    time::Duration,
};

thread_local! {
    pub(in crate::keying::reads) static AHEAD: Cell<f64> = const { Cell::new(0.0) };
    pub(in crate::keying::reads) static READ: Cell<usize> = const { Cell::new(0) };
}

struct Tree {
    tmp: PathBuf,
    listing: Listing,
    ledger: Ledger,
    names: Names,
    sums: Sums,
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.tmp).unwrap();
    }
}
impl Tree {
    fn new(name: &str) -> Self {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let tmp = tmp.join(format!("squeal-sums-{name}-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        let git = Command::new("/usr/bin/git")
            .env_clear()
            .current_dir(&tmp)
            .args(["init", "-q"])
            .status();
        assert!(git.unwrap().success());
        let at = || tmp.clone();
        let git = "/usr/bin/git".into();
        let env = WorktreeEnv::new(at(), at(), at(), git, None, Default::default()).unwrap();
        AHEAD.set(0.0);
        Self {
            listing: Listing::new(&env, Duration::from_secs(5)).unwrap(),
            ledger: Ledger::default(),
            names: Names::default(),
            sums: Sums::default(),
            tmp,
        }
    }
    fn write(&self, name: &str, text: &str) {
        // More than a tick of the clock that gives a file its times.
        std::thread::sleep(Duration::from_millis(20));
        fs::write(self.tmp.join(name), text).unwrap();
    }
    fn id(&self) -> PathId {
        self.ledger.paths().lookup(b"m").unwrap()
    }
    /// A look of the ledger at this file.
    fn look(&mut self, name: &str) {
        let id = self.ledger.intern(name.as_bytes()).unwrap();
        let clock = || now() as i64;
        let mut disk = Disk::new(&self.tmp, ObjectFormat::Sha1, clock).unwrap();
        let batch = Batch {
            trigger: Trigger::Watch,
            created_at: 1,
            head: HeadState {
                head: None,
                dirty: true,
                unmerged: None,
            },
            candidates: vec![Candidate::file(id)],
        };
        let staged = self.ledger.stage(&mut disk, batch).unwrap();
        self.ledger.accept(staged).unwrap();
    }
    /// What a key step takes for the bytes, and how many files it read.
    fn key(&self, name: &str) -> (io::Result<String>, usize) {
        let before = READ.get();
        let source = DiskInstall::new(&self.tmp).unwrap();
        let inputs = Inputs {
            beyond: Default::default(),
            ledger: &self.ledger,
            listing: &self.listing,
            names: &self.names,
            facts: self.names.each(),
            git: None,
            head: Default::default(),
            elsewhere: false,
            sums: &self.sums,
        };
        (inputs.verify(&source, name), READ.get() - before)
    }
    /// Read once at a time that proves it, so that the next step reads nothing.
    fn known(name: &str) -> Self {
        let mut t = Self::new(name);
        t.write("m", "old");
        t.look("m");
        AHEAD.set(10_000.0);
        assert_eq!(t.reads(), ("old", 1));
        assert_eq!(t.reads(), ("old", 0));
        t
    }
    fn reads(&self) -> (&'static str, usize) {
        let (sum, read) = self.key("m");
        let sum = sum.unwrap();
        let text = ["old", "new"]
            .into_iter()
            .find(|t| sha1_hex(&[t.as_bytes()]) == sum);
        (text.unwrap(), read)
    }
    /// The bytes on the disk are new and no look has seen them.
    fn is_noticed(&mut self) {
        let (sum, read) = self.key("m");
        assert_eq!(sum.unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert_eq!(read, 1);
        self.look("m");
        assert_eq!(self.reads(), ("new", 1));
    }
}

#[test]
fn a_change_between_the_look_and_the_key_step_is_noticed() {
    let mut t = Tree::known("between");
    t.write("m", "new");
    t.is_noticed();
    assert_eq!(t.reads(), ("new", 0));
}

#[test]
fn a_change_with_the_same_size_and_mtime_is_noticed() {
    let mut t = Tree::known("put-back");
    let path = t.tmp.join("m");
    let mtime = path.metadata().unwrap().modified().unwrap();
    t.write("m", "new");
    let times = FileTimes::new().set_modified(mtime);
    let file = File::options().write(true).open(&path).unwrap();
    file.set_times(times).unwrap();
    let (stat, meta) = (t.ledger.record(t.id()).unwrap().stat, path.metadata());
    assert_eq!(stat.size, meta.as_ref().unwrap().len());
    assert_eq!(meta.unwrap().modified().unwrap(), mtime);
    t.is_noticed();
}

#[test]
fn a_file_that_another_one_replaced_is_noticed() {
    let mut t = Tree::known("renamed");
    let (from, to) = (t.tmp.join("other"), t.tmp.join("m"));
    std::thread::sleep(Duration::from_millis(20));
    let mtime = to.metadata().unwrap().modified().unwrap();
    fs::write(&from, "new").unwrap();
    let file = File::options().write(true).open(&from).unwrap();
    let times = FileTimes::new().set_modified(mtime);
    file.set_times(times).unwrap();
    fs::rename(from, to).unwrap();
    t.is_noticed();
}

#[test]
fn a_file_that_went_or_became_a_link_is_noticed() {
    for name in ["gone", "link"] {
        let t = Tree::known(name);
        fs::rename(t.tmp.join("m"), t.tmp.join("moved")).unwrap();
        if name == "link" {
            symlink("moved", t.tmp.join("m")).unwrap();
        }
        let found = t.key("m").0;
        // The link leads to the very bytes that the ledger holds.
        assert_eq!(found.is_ok(), name == "link", "{found:?}");
        assert_eq!(t.key("m").1, 1);
    }
}

/// Until the times are old enough the bytes are read each time, whether it is
/// the mtime or only the ctime that is new, or a time to come.
#[test]
fn times_that_cannot_prove_the_bytes_keep_nothing() {
    let mut t = Tree::new("recent");
    t.write("m", "old");
    let path = t.tmp.join("m");
    let set = |ms: f64| {
        let at = UNIX_EPOCH + Duration::from_millis(ms as u64);
        let file = File::options().write(true).open(&path).unwrap();
        file.set_times(FileTimes::new().set_modified(at)).unwrap();
    };
    // By the mtime this file is from yesterday.
    set(now() - 86_400_000.0);
    t.look("m");
    for ahead in [0.0, 1_000.0, 1_500.0] {
        AHEAD.set(ahead);
        assert_eq!(t.reads(), ("old", 1), "{ahead}");
    }
    AHEAD.set(-5_000.0);
    assert_eq!(t.reads(), ("old", 1));
    AHEAD.set(5_000.0);
    assert_eq!(t.reads(), ("old", 1));
    assert_eq!(t.reads(), ("old", 0));
    // An mtime an hour from now.
    set(now() + 3_600_000.0);
    t.look("m");
    for _ in 0..2 {
        assert_eq!(t.reads(), ("old", 1));
    }
}

/// The ledger looked again and found other bytes, then the old ones: each
/// record stands for itself.
#[test]
fn another_record_of_the_ledger_is_read_again() {
    let mut t = Tree::known("record");
    t.write("m", "new");
    t.look("m");
    assert_eq!(t.reads(), ("new", 1));
    t.write("m", "old");
    t.look("m");
    assert_eq!(t.reads(), ("old", 1));
    assert_eq!(t.reads(), ("old", 0));
    t.sums.retain(|_| false);
    assert_eq!(t.reads(), ("old", 1));
}
