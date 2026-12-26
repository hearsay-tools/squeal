//! 032-876: the process list shows the processes in containers too. `squeal
//! update` stops no daemon there. It refuses, before it stops anything, beside
//! one that runs this installation or works in a repository of this machine,
//! and passes over any other, also at an equal project path. The twin of
//! test/cli/install-sh-containers.test.ts. The kernel hides a process with our
//! user but another group, such as group 0 in an image that does not know the
//! user: its command line, cgroup and mounts must do. Needs Docker with a local Node image.
#![cfg(target_os = "linux")]
use super::*;
use std::{
    os::unix::{fs::MetadataExt, net::UnixStream},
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

#[derive(Clone, Copy, PartialEq)]
enum Runs {
    Session,
    Daemon,
    /// A daemon of a program named `squeal`, by its command line.
    Native,
}
use Runs::*;

fn our_group() -> u32 {
    fs::metadata("/proc/self").unwrap().gid()
}

struct Box {
    name: String,
    inside: Child,
    go: PathBuf,
    alone: bool,
}
impl Drop for Box {
    fn drop(&mut self) {
        docker(&["rm", "-f", &self.name]);
        let _ = self.inside.wait();
    }
}
impl Box {
    /// A stable command or daemon in a container that has `files` at the
    /// plugin's path and `mount`, or a folder of its own, at `app`. `alone`:
    /// it has a copy of the files and no folder of this machine.
    fn new(
        f: &Fixture,
        (files, alone): (&Path, bool),
        (app, mount): (&Path, Option<&Path>),
        (runs, group): (Runs, u32),
    ) -> Self {
        Self::at(f, &f.plugin, (files, alone), (app, mount), (runs, group))
    }
    fn at(
        f: &Fixture,
        plugin: &Path,
        (files, alone): (&Path, bool),
        (app, mount): (&Path, Option<&Path>),
        (runs, group): (Runs, u32),
    ) -> Self {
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
        if !alone {
            args.extend([volume(files, plugin), volume(&marks, &marks)]);
        }
        args.extend(mount.map(|m| volume(m, app)));
        args.extend(["--entrypoint=sleep".into(), image().unwrap(), "600".into()]);
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        docker(&args).expect("a container");
        let (at, user) = (app.display(), squeal_presence::host::uid());
        let own = format!(
            "mkdir -p '{at}' '{0}' '{1}' && chown {user} '{at}' '{0}' && chmod a+x '{2}'",
            marks.display(),
            plugin.parent().unwrap().display(),
            app.parent().unwrap().display(),
        );
        if mount.is_none() {
            docker(&["exec", &name, "sh", "-c", &own]).unwrap();
        }
        if alone {
            let to = format!("{name}:{}", plugin.display());
            docker(&["cp", files.to_str().unwrap(), &to]).unwrap();
        }
        let id = squeal_store::layout::worktree_id_of_real_path(app.to_str().unwrap());
        let entry = plugin.join("dist/cli/squeal.mjs");
        let locks = format!("{at}/.git/squeal/locks");
        let run = format!("mkdir -p '{locks}' && exec node '{}'", entry.display());
        let run = match runs {
            Session => format!("{run} hold"),
            Daemon => format!("{run} daemon '{at}' 3>>'{locks}/{id}.sqlite'"),
            Native => {
                let copy =
                    "cp $(which sh) /usr/local/bin/squeal && chmod 755 /usr/local/bin/squeal";
                docker(&["exec", &name, "sh", "-c", copy]).unwrap();
                // The shell runs its first argument, a file in the project.
                let hold = r#": > "$LOADED"; until [ -e "$GO" ]; do sleep 0.05; done"#;
                format!("echo '{hold}' > daemon; exec /usr/local/bin/squeal daemon '{at}'")
            }
        };
        let (loaded, go) = (marks.join("loaded"), marks.join("go"));
        let inside = Command::new("docker")
            .args([
                "exec",
                &format!("--user={user}:{group}"),
                &format!("--workdir={at}"),
            ])
            .args(["-e", &format!("HOME={}", f.home().display())])
            .args(["-e", &format!("LOADED={}", loaded.display())])
            .args(["-e", &format!("GO={}", go.display())])
            .args([&name, "sh", "-c", &run])
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        let there = |path: &Path| {
            let seen = ["exec", &name, "test", "-e", path.to_str().unwrap()];
            path.exists() || alone && docker(&seen).is_some()
        };
        while !there(&loaded) {
            assert!(Instant::now() < end, "never loaded");
            thread::sleep(Duration::from_millis(50));
        }
        Self {
            name,
            inside,
            go,
            alone,
        }
    }
    fn running(&mut self) -> bool {
        self.inside.try_wait().unwrap().is_none()
    }
    fn release(mut self) {
        if self.alone {
            docker(&["exec", &self.name, "touch", self.go.to_str().unwrap()]).unwrap();
        } else {
            fs::write(&self.go, "").unwrap();
        }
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
fn refuses_a_remounted_plugin_in_an_independent_project() {
    if image().is_none() {
        return;
    }
    for group in [our_group(), 0] {
        for run in [Session, Daemon] {
            let f = Fixture::new();
            let before = f.state();
            let mut other = Box::at(
                &f,
                Path::new("/other plugin"),
                (&f.plugin, false),
                (Path::new("/tmp/app"), None),
                (run, group),
            );
            let (refused, _) = f.update(&["--yes"]);
            let stderr = text(&refused.stderr);
            assert_eq!(refused.status.code(), Some(1), "{refused:?}");
            let id = docker(&["inspect", "-f", "{{.Id}}", &other.name]).unwrap();
            assert!(
                stderr.contains(&format!("in container {}", &id[..12])),
                "{stderr}"
            );
            assert!(
                stderr.contains("PID ") && stderr.contains("then retry"),
                "{stderr}"
            );
            assert!(other.running());
            assert_eq!(f.state(), before);
            other.release();
        }
    }
}

#[test]
fn passes_over_a_daemon_of_another_installation_at_an_equal_path() {
    if image().is_none() {
        return;
    }
    let f = Fixture::new();
    let (_repo, app) = project(&f, true);
    assert!(alive(&f));
    let ours = (Daemon, our_group());
    let mut other = Box::new(&f, (&copied(&f), false), (&app, None), ours);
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

/// Its project's path is one of ours: the path decides nothing.
#[test]
fn passes_over_a_hidden_daemon_of_a_container_with_a_disk_of_its_own() {
    if image().is_none() || our_group() == 0 {
        return;
    }
    for runs in [Session, Daemon, Native] {
        let f = Fixture::new();
        let (_repo, app) = project(&f, false);
        let mut other = Box::new(&f, (&copied(&f), true), (&app, None), (runs, 0));
        let (done, _) = f.update(&["--yes"]);
        assert!(done.status.success(), "{done:?}");
        assert!(other.running());
        other.release();
    }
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
fn refuses(ours: bool, runs: Runs, group: u32, served: bool) {
    if image().is_none() {
        return;
    }
    let f = Fixture::new();
    let before = f.state();
    let (_repo, app) = project(&f, served);
    let mut other = if ours {
        let app = Path::new("/tmp/app");
        Box::new(&f, (&f.plugin, false), (app, None), (runs, group))
    } else {
        let files = copied(&f);
        Box::new(&f, (&files, false), (&app, Some(&app)), (runs, group))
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
    refuses(true, Session, our_group(), false);
}

#[test]
fn refuses_beside_a_daemon_of_this_installation_in_a_container() {
    refuses(true, Daemon, our_group(), false);
}

/// It stops nothing first.
#[test]
fn refuses_beside_a_command_in_our_repository_in_a_container() {
    refuses(false, Session, our_group(), true);
}

#[test]
fn refuses_beside_the_only_daemon_of_our_repository_in_a_container() {
    refuses(false, Daemon, our_group(), false);
}

#[test]
fn refuses_beside_hidden_processes_of_this_installation_in_a_container() {
    refuses(true, Session, 0, false);
    refuses(true, Daemon, 0, false);
}

#[test]
fn refuses_beside_hidden_processes_in_our_repository_in_a_container() {
    refuses(false, Session, 0, true);
    refuses(false, Daemon, 0, false);
    refuses(false, Native, 0, false);
}

/// `newgrp docker` gives a shell, and the daemon it starts, another group. Its
/// socket still proves it.
#[test]
fn stops_a_daemon_beside_us_that_another_group_hides() {
    let group = Command::new("sg").args(["docker", "-c", "id -g"]).output();
    let group = group.map(|out| text(&out.stdout).trim().to_owned());
    if group.map_or(true, |id| id.is_empty() || id == our_group().to_string()) {
        eprintln!("skipped: no second group");
        return;
    }
    let f = Fixture::new();
    let (repo, _) = project(&f, false);
    let stable = repo.stable();
    let args = [stable.get_program()].into_iter().chain(stable.get_args());
    let line: Vec<_> = args.map(|a| format!("'{}'", a.display())).collect();
    let line = format!("{} start", line.join(" "));
    ok(repo.cmd("sg").args(["docker", "-c", &line]));
    repo.wait_for_store(|| repo.stable());
    assert!(alive(&f));
    let (done, _) = f.update(&["--yes"]);
    assert!(done.status.success(), "{done:?}");
    assert!(!alive(&f));
}

#[test]
fn explains_a_missing_native_mount_at_session_start_only() {
    let Some(image) = image() else { return };
    let f = Fixture::new();
    fs::write(f.codex.join("dist/session-start.mjs"), HELD).unwrap();
    let (out, _) = f.update(&["--yes"]);
    assert!(out.status.success(), "{out:?}");
    let result = Command::new("docker")
        .args(["run", "--rm", "--pull=never"])
        .args(["-v", &format!("{}:/plugin:ro", f.plugin.display())])
        .args(["-v", &format!("{}:/codex:ro", f.codex.display())])
        .args(["-v", &format!("{}/bin:/cli:ro", f.home().display())])
        .args(["--entrypoint=sh", &image, "-ec", r#"
            /cli/squeal start && exit 1 || test "$?" = 1
            /plugin/hooks/run node dist/session-start.mjs </dev/null
            echo '{"hook_event_name":"SubagentStart"}' | /plugin/hooks/run node dist/session-start.mjs
            /plugin/hooks/run node dist/waiter.mjs
            node /codex/dist/session-start.mjs
            node /codex/dist/stop-slow.mjs
        "#]).output().unwrap();
    assert!(result.status.success(), "{result:?}");
    let stderr = text(&result.stderr);
    assert_eq!(stderr.lines().count(), 1);
    assert!(
        stderr.contains("install Squeal in the container"),
        "{stderr}"
    );
    let stdout = text(&result.stdout);
    assert_eq!(stdout.lines().count(), 2, "{stdout}");
    for line in stdout.lines() {
        let msg = squeal_json::parse(line).unwrap();
        let hook = &msg["hookSpecificOutput"];
        assert_eq!(hook["hookEventName"].as_str(), Some("SessionStart"));
        assert!(
            hook["additionalContext"]
                .as_str()
                .unwrap()
                .contains("same path")
        );
    }
}
