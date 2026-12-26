//! 032-876: the process list shows the processes in containers too. `squeal
//! update` stops no daemon there. It refuses, before it stops anything, beside
//! one that runs this installation or works in a repository of this machine,
//! and passes over any other, also at an equal project path. The twin of
//! test/cli/install-sh-containers.test.ts. Needs Docker with a local Node image.
#![cfg(target_os = "linux")]
use super::*;
use std::{
    os::unix::net::UnixStream,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static BOXES: AtomicUsize = AtomicUsize::new(0);

fn docker(args: &[&str]) -> Option<String> {
    let out = Command::new("docker").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).unwrap();
    out.status.success().then(|| text.trim().to_owned())
}

fn image() -> Option<String> {
    let listed = docker(&["images", "--format", "{{.Repository}}:{{.Tag}}"])?;
    let named = std::env::var("SQUEAL_TEST_NODE_IMAGE").ok();
    let found = named.or_else(|| {
        listed
            .lines()
            .find(|i| i.starts_with("node:2"))
            .map(Into::into)
    });
    if found.is_none() {
        eprintln!("skipped: no local Node image");
    }
    found
}

struct Box {
    name: String,
    inside: Child,
    go: PathBuf,
}
impl Drop for Box {
    fn drop(&mut self) {
        docker(&["rm", "-f", &self.name]);
        let _ = self.inside.wait();
    }
}
impl Box {
    /// A stable command or daemon in a container that has `files` at the
    /// plugin's path and `mount`, or a folder of its own, at `app`.
    fn new(f: &Fixture, files: &Path, app: &Path, mount: Option<&Path>, daemon: bool) -> Self {
        let n = BOXES.fetch_add(1, Relaxed);
        let name = format!("sq-876-{}-{n}", std::process::id());
        let marks = f.home().join("marks");
        fs::create_dir_all(&marks).unwrap();
        let volume =
            |from: &Path, to: &Path| format!("--volume={}:{}", from.display(), to.display());
        let mut args = vec![
            "run".into(),
            "-d".into(),
            "--init".into(),
            "--pull=never".into(),
        ];
        args.extend([format!("--name={name}"), "--user=0".into()]);
        args.extend([volume(files, &f.plugin), volume(&marks, &marks)]);
        args.extend(mount.map(|m| volume(m, app)));
        args.extend(["--entrypoint=sleep".into(), image().unwrap(), "600".into()]);
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        docker(&args).expect("a container");
        let (at, user) = (app.display(), squeal_presence::host::uid());
        let own = format!("mkdir -p '{at}' && chown {user} '{at}'");
        if mount.is_none() {
            docker(&["exec", &name, "sh", "-c", &own]).unwrap();
        }
        let id = squeal_store::layout::worktree_id_of_real_path(app.to_str().unwrap());
        let entry = f.plugin.join("dist/cli/squeal.mjs");
        let locks = format!("{at}/.git/squeal/locks");
        let run = format!("mkdir -p '{locks}' && exec node '{}'", entry.display());
        let run = if daemon {
            format!("{run} daemon '{at}' 3>>'{locks}/{id}.sqlite'")
        } else {
            format!("{run} hold")
        };
        let (loaded, go) = (marks.join("loaded"), marks.join("go"));
        let inside = Command::new("docker")
            .args([
                "exec",
                &format!("--user={user}"),
                &format!("--workdir={at}"),
            ])
            .args(["-e", &format!("HOME={}", f.home().display())])
            .args(["-e", &format!("LOADED={}", loaded.display())])
            .args(["-e", &format!("GO={}", go.display())])
            .args([&name, "sh", "-c", &run])
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        while !loaded.exists() {
            assert!(Instant::now() < end, "never loaded");
            thread::sleep(Duration::from_millis(50));
        }
        Self { name, inside, go }
    }
    fn running(&mut self) -> bool {
        self.inside.try_wait().unwrap().is_none()
    }
    fn release(mut self) {
        fs::write(&self.go, "").unwrap();
        self.inside.wait().unwrap();
    }
}

fn copied(f: &Fixture) -> PathBuf {
    let copy = f.home().join("copy");
    ok(Command::new("cp").arg("-r").args([&f.plugin, &copy]));
    copy
}

/// The repository of this machine, with the stable daemon when `served`.
fn project(f: &Fixture, served: bool) -> (live::Repo<'_>, PathBuf) {
    let repo = live::Repo::new(f.home(), "app");
    if served {
        ok(repo.stable().arg("start"));
        // The update refuses while the list of daemons still changes.
        repo.wait_for_store(|| repo.stable());
    }
    (repo, f.home().join("app"))
}

/// Whether the project's daemon on this machine answers.
fn alive(f: &Fixture) -> bool {
    let app = f.home().join("app");
    let id = squeal_store::layout::worktree_id_of_real_path(app.to_str().unwrap());
    UnixStream::connect(f.home().join(format!("run/squeal-{id}.sock"))).is_ok()
}

#[test]
fn passes_over_a_daemon_of_another_installation_at_an_equal_path() {
    if image().is_none() {
        return;
    }
    let f = Fixture::new();
    let (_repo, app) = project(&f, true);
    assert!(alive(&f));
    let mut other = Box::new(&f, &copied(&f), &app, None, true);
    let (listed, _) = f.update(&["--check"]);
    assert_eq!(
        text(&listed.stdout).matches("TS daemon").count(),
        1,
        "{listed:?}"
    );
    let (done, _) = f.update(&["--yes"]);
    assert!(done.status.success(), "{done:?}");
    assert!(other.running() && !alive(&f));
    other.release();
}

/// A session's sandbox and a systemd service with a `/tmp` of its own have a
/// mount namespace, but the disk of this machine.
#[test]
fn stops_a_daemon_in_a_mount_namespace_with_this_disk() {
    let sandboxes = [
        &["unshare", "-Um"][..],
        &["bwrap", "--bind", "/", "/", "--dev", "/dev"],
    ];
    for sandbox in sandboxes {
        let run = |args: &[&str]| {
            let mut cmd = Command::new(sandbox[0]);
            cmd.args(&sandbox[1..]).args(args);
            cmd
        };
        if !run(&["true"]).status().is_ok_and(|s| s.success()) {
            eprintln!("skipped: {sandbox:?}");
            continue;
        }
        let f = Fixture::new();
        let (repo, _) = project(&f, false);
        let stable = || {
            let (plain, mut cmd) = (repo.stable(), repo.cmd(sandbox[0]));
            cmd.args(&sandbox[1..]).arg(plain.get_program());
            cmd.args(plain.get_args());
            cmd
        };
        ok(stable().arg("start"));
        repo.wait_for_store(stable);
        assert!(alive(&f));
        let (done, _) = f.update(&["--yes"]);
        assert!(done.status.success(), "{sandbox:?}: {done:?}");
        assert!(!alive(&f));
    }
}

/// `ours`: the container has the files of this installation, or else the
/// repository of this machine. `served`: this machine has a daemon for that.
fn refuses(ours: bool, daemon: bool, served: bool) {
    if image().is_none() {
        return;
    }
    let f = Fixture::new();
    let before = f.state();
    let (_repo, app) = project(&f, served);
    let mut other = if ours {
        Box::new(&f, &f.plugin, Path::new("/tmp/app"), None, daemon)
    } else {
        Box::new(&f, &copied(&f), &app, Some(&app), daemon)
    };
    let (refused, _) = f.update(&["--yes"]);
    let stderr = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let id = docker(&["inspect", "-f", "{{.Id}}", &other.name]).unwrap();
    let place = format!("in container {}", &id[..12]);
    assert!(stderr.contains(&place), "{stderr}");
    assert!(stderr.contains("Nothing changed."), "{stderr}");
    assert!(other.running());
    assert_eq!((alive(&f), f.state()), (served, before), "{stderr}");
    other.release();
    let (done, _) = f.update(&["--yes"]);
    assert!(done.status.success(), "{done:?}");
}

#[test]
fn refuses_beside_a_command_of_this_installation_in_a_container() {
    refuses(true, false, false);
}

#[test]
fn refuses_beside_a_daemon_of_this_installation_in_a_container() {
    refuses(true, true, false);
}

/// It stops nothing first.
#[test]
fn refuses_beside_a_command_in_our_repository_in_a_container() {
    refuses(false, false, true);
}

#[test]
fn refuses_beside_the_only_daemon_of_our_repository_in_a_container() {
    refuses(false, true, false);
}
