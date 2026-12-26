use super::*;
use squeal_daemon::{hook_presence::tree_print, scratch::Scratch};
use squeal_keys::{
    digest::{sha1_hex, sha256_hex},
    files::worktree_id,
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(3)
}
use crate::common::git;
struct Fixture {
    scratch: Scratch,
    env: WorktreeEnv,
    _dir: tempfile::TempDir,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap().join("work");
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let env = environment(&root, Path::new("/usr/bin/git"));
        Self {
            scratch,
            env,
            _dir: dir,
        }
    }
    fn path(&self) -> PathBuf {
        path(&self.scratch, &self.env)
    }
    fn check(&self) -> io::Result<Decision> {
        check(&self.scratch, &self.env)
    }
    fn print(&self) -> String {
        tree_print(&self.scratch, &self.env, end())
            .unwrap_or_else(|| panic!("Git print failed or timed out: {:?}", self.env.git()))
    }
    fn mark(&self, raw: &str) {
        let path = self.path();
        let temp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        fs::write(temp.path(), raw).unwrap();
        temp.persist(path).unwrap();
    }
}
fn environment(root: &Path, git: &Path) -> WorktreeEnv {
    let tmp = root.parent().unwrap();
    WorktreeEnv::new(
        root.into(),
        tmp.into(),
        tmp.into(),
        git.into(),
        None,
        Default::default(),
    )
    .unwrap()
}
fn path(s: &Scratch, e: &WorktreeEnv) -> PathBuf {
    let digest = sha256_hex(&[
        s.clone_id().as_bytes(),
        b"\0",
        worktree_id(e.root().to_str().unwrap()).as_bytes(),
    ]);
    s.socket()
        .unwrap()
        .with_file_name(format!("stop-{digest}.json"))
}
fn check(s: &Scratch, e: &WorktreeEnv) -> io::Result<Decision> {
    preflight(s, e, 100_000, end(), |_| panic!("no SQL mutation expected"))
}
const STOP: Decision = Decision::Stopped { until_start: false };
const UNTIL: Decision = Decision::Stopped { until_start: true };

#[test]
fn rowless_first_print_holds_equal_print_holds_second_edit_clears() {
    let mut f = Fixture::new();
    let stub = git_stub::Stub::new(f.env.temp());
    f.env = environment(f.env.root(), &stub.path);
    assert_eq!(f.check().unwrap(), Decision::Open);
    assert_eq!(f.print(), sha1_hex(&[git_stub::HEAD.as_bytes(), b"\0"]));
    let p = f.env.root().join("test file");
    fs::write(&p, "abc").unwrap();
    f.mark(r#"{"at":10,"tree":null}"#);
    assert_eq!(f.check().unwrap(), STOP);
    assert_eq!(
        fs::read_to_string(f.path()).unwrap(),
        format!(r#"{{"at":10,"tree":"{}"}}"#, f.print())
    );
    assert_eq!(f.check().unwrap(), STOP);
    fs::write(&p, "different").unwrap();
    assert_eq!(f.check().unwrap(), Decision::Open);
    assert!(!f.path().exists());
    assert_eq!(
        stub.log(),
        format!("head\nclean\n{}", "head\ndirty\n".repeat(4))
    );
}

#[test]
fn real_git_unborn_head_and_untracked_print() {
    let f = Fixture::new();
    let empty = f.print();
    assert_eq!(empty, sha1_hex(&[b"\0"]));
    fs::write(f.env.root().join("test file"), "abc").unwrap();
    assert_ne!(f.print(), empty);
}

impl Fixture {
    fn script(&self, script: &str) -> WorktreeEnv {
        let p = self.env.temp().join("git");
        fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
        environment(self.env.root(), &p)
    }
}
const OLD: &str = r#"{"at":10,"tree":"old"}"#;
const HELD: &str = r#"{"at":10,"tree":"old","untilStart":true}"#;

#[test]
fn no_git_for_absent_or_until_start_and_no_clear_on_failure() {
    let f = Fixture::new();
    let called = f.env.temp().join("called");
    let git = f.script("umask >../called; exit 1");
    assert_eq!(check(&f.scratch, &git).unwrap(), Decision::Open);
    f.mark(HELD);
    assert_eq!(check(&f.scratch, &git).unwrap(), UNTIL);
    assert!(!called.exists());
    f.mark(OLD);
    assert_eq!(check(&f.scratch, &git).unwrap(), STOP);
    assert_eq!(fs::read_to_string(called).unwrap().trim(), "0077");
    assert_eq!(fs::read_to_string(f.path()).unwrap(), OLD);
    fs::remove_file(f.path()).unwrap();
}

#[test]
fn git_timeout_retains_mark() {
    let f = Fixture::new();
    let stub = git_stub::Stub::new(f.env.temp());
    let _never_release = stub.gate();
    let stall = environment(f.env.root(), &stub.path);
    f.mark(OLD);
    let start = Instant::now();
    assert_eq!(check(&f.scratch, &stall).unwrap(), STOP);
    let elapsed = start.elapsed();
    assert_eq!(stub.log(), "waiting\n");
    assert!(
        (Duration::from_secs(1)..Duration::from_secs(2)).contains(&elapsed),
        "Git timeout: {elapsed:?}"
    );
    assert_eq!(fs::read_to_string(f.path()).unwrap(), OLD);
    fs::remove_file(f.path()).unwrap();
}

#[test]
fn linked_root_can_clear_while_git_is_out_and_same_ms_replacement_wins() {
    if crate::isolate_handoff() {
        return;
    }
    let f = Fixture::new();
    git(f.env.root(), &["commit", "--allow-empty", "-qm", "first"]);
    let peer = f.env.temp().join("peer");
    git(
        f.env.root(),
        &["worktree", "add", "-q", "--detach", peer.to_str().unwrap()],
    );
    let peer = environment(&peer, f.env.git());
    let git = f.script(
        r#"if [ "$1" = status ]; then
        : >../entered
        while ! test -f ../released; do /bin/sleep 0.005; done
    fi
    exec /usr/bin/git "$@""#,
    );
    for (replacement, expected) in [
        (Some(HELD), UNTIL),
        (Some(OLD), STOP),
        (None, Decision::Open),
    ] {
        f.mark(OLD);
        let peer_path = path(&f.scratch, &peer);
        let peer_file = tempfile::NamedTempFile::new_in(peer_path.parent().unwrap()).unwrap();
        fs::write(peer_file.path(), OLD).unwrap();
        peer_file.persist(&peer_path).unwrap();
        let entered = f.env.temp().join("entered");
        let released = f.env.temp().join("released");
        std::thread::scope(|scope| {
            let job = scope.spawn(|| check(&f.scratch, &git));
            let by = end();
            while !entered.exists() {
                assert!(Instant::now() < by);
                std::thread::sleep(Duration::from_millis(2));
            }
            // Neither lifetime nor stop lock may cross the Git boundary.
            let guard = squeal_daemon::launch::ServerGuard::acquire(&f.scratch).unwrap();
            let old = fs::File::open(f.path()).unwrap();
            old.try_lock().unwrap();
            match replacement {
                Some(mark) => f.mark(mark),
                None => fs::remove_file(f.path()).unwrap(),
            }
            drop(old);
            drop(guard);
            assert_eq!(check(&f.scratch, &peer).unwrap(), Decision::Open);
            fs::write(&released, "").unwrap();
            assert_eq!(job.join().unwrap().unwrap(), expected);
        });
        assert!(!peer_path.exists());
        assert_eq!(fs::read_to_string(f.path()).ok().as_deref(), replacement);
        fs::remove_file(entered).unwrap();
        fs::remove_file(released).unwrap();
    }
}

#[test]
fn wrong_clone_alias_or_untrusted_file_is_not_absence() {
    let f = Fixture::new();
    let other = Fixture::new();
    assert!(check(&f.scratch, &other.env).is_err());
    assert!(
        check(
            &f.scratch,
            &environment(&f.env.root().join("."), f.env.git())
        )
        .is_err()
    );
    let path = f.path();
    let t = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(t.path(), OLD).unwrap();
    std::os::unix::fs::symlink(t.path(), &path).unwrap();
    assert!(f.check().is_err());
    fs::remove_file(&path).unwrap();
    fs::hard_link(t.path(), &path).unwrap();
    assert!(f.check().is_err());
    fs::remove_file(&path).unwrap();
    f.mark(OLD);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(f.check().is_err());
    for bad in ["bogus", &"x".repeat(4097)] {
        f.mark(bad);
        assert!(f.check().is_err());
    }
    fs::remove_file(path).unwrap();
}

#[path = "legacy.rs"]
mod legacy;
#[path = "umask.rs"]
mod umask;

#[test]
#[ignore = "requires explicit Node executable"]
fn git_print_matches_node_for_rename_deleted_symlink_and_untracked_paths() {
    let f = Fixture::new();
    let root = f.env.root();
    for file in ["one", "deleted"] {
        fs::write(root.join(file), file).unwrap();
    }
    git(root, &["add", "one", "deleted"]);
    git(root, &["commit", "-qm", "files"]);
    git(root, &["mv", "one", "new name"]);
    fs::remove_file(root.join("deleted")).unwrap();
    std::os::unix::fs::symlink("nowhere", root.join("link")).unwrap();
    fs::write(root.join("🌿\nfile"), "untracked").unwrap();
    let oracle = r#"
process.umask(0o077);
const git=(...args)=>require('child_process').execFileSync('/usr/bin/git',args,{encoding:'utf8'});
const status=git('status','--porcelain=v1','-z','--untracked-files=all','--ignore-submodules=all');
if (!status.includes('R  new name\0one\0')) throw Error('missing rename');
const hash=require('crypto').createHash('sha1').update(git('rev-parse','HEAD').trim()).update('\0').update(status);
const fields=status.split('\0'); fields.pop();
for(let i=0;i<fields.length;i++) {
  const field=fields[i];
  const stat=require('fs').lstatSync(field.slice(3),{throwIfNoEntry:false});
  hash.update(stat ? `${stat.size} ${stat.mtimeMs} ${stat.ino}\0` : '-\0');
  if (field[0]==='R' || field[0]==='C') i++;
}
process.stdout.write(hash.digest('hex'));
"#;
    let output = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .env_clear()
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .current_dir(root)
        .args(["-e", oracle])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(f.print().as_bytes(), output.stdout);
}
