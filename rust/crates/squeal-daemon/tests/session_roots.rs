use squeal_daemon::{scratch::Scratch, session_roots::SessionRoots};
use squeal_hooks::{Harness, shell::Roots};
use squeal_json::JsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("sh")
        .args(["-c", "umask 077; exec git \"$@\"", "git"])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn dir(path: PathBuf) -> PathBuf {
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn js(path: &Path) -> JsString {
    path.to_str().unwrap().into()
}

struct Fixture {
    _tmp: tempfile::TempDir,
    sessions: PathBuf,
    root: PathBuf,
    linked: PathBuf,
    scratch: Scratch,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let sessions = dir(base.join("routes"));
        let root = dir(base.join("main"));
        git(&root, &["init", "-q"]);
        git(
            &root,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "--allow-empty",
                "-qm",
                "base",
            ],
        );
        let linked = base.join("linked");
        git(
            &root,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                linked.to_str().unwrap(),
            ],
        );
        let scratch = Scratch::initialize(&root).unwrap();
        Self {
            _tmp: tmp,
            sessions,
            root,
            linked,
            scratch,
        }
    }

    fn open(&self, cwd: &Path) -> SessionRoots {
        SessionRoots::new(
            &self.sessions,
            cwd,
            Harness::ClaudeCode,
            &[(&self.root, &self.scratch), (&self.linked, &self.scratch)],
        )
        .unwrap()
    }
}

#[test]
fn separate_invocations_keep_children_and_main_across_cd_until_parent_end() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let main = routes.locate(&".".into()).unwrap();
    let child = routes.locate(&js(&f.linked)).unwrap();
    assert_eq!(main.common_dir, child.common_dir);
    assert_eq!(child.common_dir, f.root.join(".git").to_str().unwrap());
    routes.set(&"session".into(), &main);
    routes.set(&"session\0child".into(), &child);
    routes.set(&"session2".into(), &child);
    drop(routes);
    let mut next = f.open(&f.linked);
    assert_eq!(next.get(&"session".into()).unwrap().root, main.root);
    assert_eq!(next.get(&"session\0child".into()).unwrap().root, child.root);
    next.forget(&"session".into());
    let mut last = f.open(&f.root);
    assert!(last.get(&"session".into()).is_none());
    assert!(last.get(&"session\0child".into()).is_none());
    assert_eq!(last.get(&"session2".into()).unwrap().root, child.root);
}
