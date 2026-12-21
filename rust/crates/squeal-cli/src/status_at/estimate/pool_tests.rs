//! 032-412: the estimate's pool is the one stable's `readPoolView` reads: `hostSlots` after
//! D11's rules and the repository's `capacity.projects` cap under its normalized key
//! (`resolveCapacity`, `repositoryRootOf`). A file Rust refuses is an error, never a width.
use super::*;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

const CPUS: i64 = 8;

struct Tmp(tempfile::TempDir);
impl Tmp {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        fs::create_dir_all(dir.path().join("home/.config/squeal")).unwrap();
        Self(dir)
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.0.path().canonicalize().unwrap().join(rel)
    }
    fn config(&self) -> PathBuf {
        self.path("home/.config/squeal/config.json")
    }
    fn write(&self, text: &str) {
        fs::write(self.config(), text).unwrap();
    }
    fn env(&self) -> host::HostEnv {
        let home = self.path("home").to_string_lossy().into_owned();
        let var = |name: &str| (name == "HOME").then(|| home.clone());
        host::HostEnv::from_env(&var, &|| home.clone())
    }
    fn git(&self, dir: &str, args: &[&str]) {
        let dir = self.path(dir);
        fs::create_dir_all(&dir).unwrap();
        let ok = Command::new("git")
            .current_dir(dir)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.path("home"))
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }
    /// A repository with a linked worktree, and a submodule's layout with a linked worktree
    /// (`core.worktree` back from its git dir under the superproject's).
    fn layouts(&self) {
        self.git("main", &["init", "-q"]);
        self.git("main", &["commit", "-q", "--allow-empty", "-m", "x"]);
        self.git("main", &["worktree", "add", "-q", "../linked"]);
        self.git("super", &["init", "-q"]);
        fs::create_dir_all(self.path("super/.git/modules")).unwrap();
        self.git(
            "super",
            &["init", "-q", "--separate-git-dir=.git/modules/m", "m"],
        );
        self.git("super/m", &["config", "core.worktree", "../../../m"]);
        self.git("super/m", &["commit", "-q", "--allow-empty", "-m", "x"]);
        self.git("super/m", &["worktree", "add", "-q", "../../sub-linked"]);
    }
    fn read(&self, root: &str, common: &str) -> io::Result<Capacity> {
        capacity(&self.env(), &self.path(root), &self.path(common), CPUS)
    }
    /// The capacity of a worktree with no repository cap, read on another thread: a read that
    /// blocks fails the test instead of hanging it.
    fn bounded(&self) -> io::Result<Capacity> {
        let (env, root) = (self.env(), self.path("home"));
        let (send, got) = mpsc::channel();
        std::thread::spawn(move || send.send(capacity(&env, &root, &root, CPUS)));
        got.recv_timeout(Duration::from_secs(5))
            .expect("the settings read blocked")
    }
}

fn slots(text: &str) -> usize {
    let tmp = Tmp::new();
    tmp.write(text);
    tmp.bounded().unwrap().slots
}

#[test]
fn host_slots_follow_stable_for_every_spelling() {
    let host = |n: &str| slots(&format!(r#"{{"capacity":{{"hostSlots":{n}}}}}"#));
    for (n, want) in [
        ("2", 2),
        ("2.0", 2),
        ("2e0", 2),
        ("20e-1", 2),
        ("1e300", 8),
        ("9007199254740993", 8),
        ("1e400", 7),
        ("\"2\"", 7),
        ("0", 7),
        ("-2", 7),
        ("2.5", 7),
        ("null", 7),
    ] {
        assert_eq!(host(n), want, "hostSlots {n}");
    }
    assert_eq!(slots(r#"{"capacity":"#), 7, "truncated");
    assert_eq!(slots("not json"), 7, "invalid");
    assert_eq!(Tmp::new().bounded().unwrap().slots, 7, "missing");
}

#[test]
fn large_and_deep_settings_keep_their_caps() {
    let pad = "a".repeat(2 << 20);
    assert_eq!(
        slots(&format!(
            r#"{{"pad":"{pad}","capacity":{{"hostSlots":2.0}}}}"#
        )),
        2
    );
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    for depth in [1001, 5000] {
        let text = format!(r#"{{"deep":{},"capacity":{{"hostSlots":2}}}}"#, deep(depth));
        assert_eq!(slots(&text), 2, "depth {depth}");
    }
}

#[test]
fn duplicate_spellings_of_the_repository_keep_the_tighter_cap() {
    let tmp = Tmp::new();
    tmp.layouts();
    let main = tmp.path("main");
    symlink(&main, tmp.path("alias")).unwrap();
    let key = main.to_string_lossy().into_owned();
    let text = squeal_json::object! {"capacity"=>squeal_json::object!{
        "hostSlots"=>4,
        "projects"=>squeal_json::object!{
            format!("{key}/")=>squeal_json::object!{"slots"=>3},
            format!("{key}/x/..")=>squeal_json::object!{"slots"=>5},
            tmp.path("alias").to_string_lossy().into_owned()=>squeal_json::object!{"slots"=>2},
        }
    }};
    tmp.write(&squeal_json::to_string(&text));
    let want = Capacity {
        slots: 4,
        project: Some((key, 2)),
    };
    assert_eq!(
        tmp.read("main", "main/.git").unwrap(),
        want,
        "main worktree"
    );
    assert_eq!(
        tmp.read("linked", "main/.git").unwrap(),
        want,
        "linked worktree"
    );
}

#[test]
fn a_linked_submodule_worktree_with_a_large_common_config_names_its_checkout() {
    let tmp = Tmp::new();
    tmp.layouts();
    let common = tmp.path("super/.git/modules/m");
    let config = fs::read_to_string(common.join("config")).unwrap();
    let mut text: String = config
        .lines()
        .filter(|line| !line.trim_start().starts_with("worktree"))
        .map(|line| format!("{line}\n"))
        .collect();
    let mut n = 0;
    while text.len() <= (1 << 20) + (1 << 18) {
        text.push_str(&format!("[branch \"b-{n:06}\"]\n\tremote = origin\n"));
        n += 1;
    }
    text.push_str("[core]\n\tworktree = ../../../m\n");
    fs::write(common.join("config"), text).unwrap();
    let checkout = tmp.path("super/m").to_string_lossy().into_owned();
    let user = squeal_json::object! {"capacity"=>squeal_json::object!{
        "hostSlots"=>"x",
        "projects"=>squeal_json::object!{checkout.clone()=>squeal_json::object!{"slots"=>1.0}}
    }};
    tmp.write(&squeal_json::to_string(&user));
    let got = tmp.read("sub-linked", "super/.git/modules/m").unwrap();
    assert_eq!(
        got,
        Capacity {
            slots: 7,
            project: Some((checkout, 1))
        }
    );
}

#[test]
fn a_special_settings_file_is_refused_without_blocking() {
    let fifo = Tmp::new();
    let made = Command::new("mkfifo").arg(fifo.config()).status().unwrap();
    assert!(made.success());
    let device = Tmp::new();
    symlink("/dev/null", device.config()).unwrap();
    for (kind, tmp) in [("fifo", fifo), ("device", device)] {
        let error = tmp.bounded().expect_err(kind);
        let text = error.to_string();
        assert!(
            text.contains(tmp.config().to_str().unwrap()),
            "{kind}: {text}"
        );
    }
}
