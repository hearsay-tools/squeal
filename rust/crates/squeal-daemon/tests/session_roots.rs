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

#[path = "session_roots/gate.rs"]
mod gate;

#[test]
fn nested_registrations_win_but_an_unregistered_git_entry_never_falls_through() {
    let f = Fixture::new();
    let nested = dir(f.root.join("project"));
    let sub = dir(nested.join("src"));
    git(&nested, &["init", "-q"]);
    let inner = Scratch::initialize(&nested).unwrap();
    let mut outer = f.open(&f.root);
    assert!(outer.locate(&js(&sub)).is_none());
    let mut both = SessionRoots::new(
        &f.sessions,
        &f.root,
        Harness::ClaudeCode,
        &[(&f.root, &f.scratch), (&nested, &inner)],
    )
    .unwrap();
    let mut at = both.locate(&"project/src".into()).unwrap();
    assert_eq!(at.root, nested.to_str().unwrap());
    assert_eq!(both.lookup(&at).unwrap().clone_id(), inner.clone_id());
    both.set(&"s".into(), &at);
    assert!(outer.get(&"s".into()).is_none());
    at.common_dir = f.root.join(".git").to_str().unwrap().to_owned();
    assert!(both.lookup(&at).is_err());
    both.set(&"new".into(), &at);
    assert!(both.take_error().is_some());
    assert!(both.get(&"new".into()).is_none());
    assert!(
        SessionRoots::new(
            &f.sessions,
            &f.root,
            Harness::Codex,
            &[(&nested, &f.scratch)]
        )
        .is_err()
    );
    fs::write(sub.join(".git"), b"not a gitdir").unwrap();
    assert!(both.locate(&js(&sub)).is_none());
}

#[test]
fn rechecks_backlink_and_scratch_on_get_locate_and_lookup() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let child = routes.locate(&js(&f.linked)).unwrap();
    routes.set(&"s\0x".into(), &child);
    let backlink = f.root.join(".git/worktrees/linked/gitdir");
    let original = fs::read(&backlink).unwrap();
    fs::write(&backlink, b"/different/.git\n").unwrap();
    assert!(routes.get(&"s\0x".into()).is_none());
    assert!(routes.locate(&js(&f.linked)).is_none());
    assert!(routes.lookup(&child).is_err());
    fs::write(backlink, original).unwrap();
    assert!(routes.get(&"s\0x".into()).is_some());
    let dev = f.root.join(".git/squeal-dev");
    fs::write(dev.join("unexpected"), "").unwrap();
    assert!(routes.lookup(&child).is_err());
    assert!(routes.get(&"s\0x".into()).is_none());
    fs::rename(&dev, f.root.join(".git/old")).unwrap();
    let fresh = Scratch::initialize(&f.root).unwrap();
    let mut restarted = SessionRoots::new(
        &f.sessions,
        &f.root,
        Harness::ClaudeCode,
        &[(&f.linked, &fresh)],
    )
    .unwrap();
    assert!(restarted.locate(&js(&f.linked)).is_some());
    assert!(restarted.get(&"s\0x".into()).is_none());
}

#[test]
fn raced_invocations_modify_only_their_slot_even_with_different_allowlists() {
    use std::sync::Barrier;
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let parent = routes.locate(&js(&f.root)).unwrap();
    routes.set(&"s".into(), &parent);
    routes.set(&"s\0old".into(), &parent);
    let ready = Barrier::new(9);
    std::thread::scope(|scope| {
        for i in 0..9 {
            let root = if i % 2 == 0 { &f.root } else { &f.linked };
            let mut invocation = SessionRoots::new(
                &f.sessions,
                root,
                Harness::ClaudeCode,
                &[(root, &f.scratch)],
            )
            .unwrap();
            let ready = &ready;
            scope.spawn(move || {
                let at = invocation.locate(&".".into()).unwrap();
                ready.wait();
                if i == 8 {
                    invocation.forget(&"s\0old".into());
                } else {
                    invocation.set(&format!("s\0child{i}").into(), &at);
                }
                assert!(invocation.take_error().is_none());
            });
        }
    });
    assert_eq!(routes.get(&"s".into()).unwrap().root, parent.root);
    assert!(routes.get(&"s\0old".into()).is_none());
    for i in 0..8 {
        let at = routes.get(&format!("s\0child{i}").into()).unwrap();
        assert_eq!(
            Path::new(&at.root),
            if i % 2 == 0 { &f.root } else { &f.linked }
        );
    }
}

#[path = "session_roots/private.rs"]
mod private;
