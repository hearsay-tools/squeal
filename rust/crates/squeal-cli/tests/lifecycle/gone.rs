//! 032-589: the clone is deleted under its daemon, and maybe cloned again at
//! the same path. The daemon leaves, and the new clone gets its own.
use super::*;
use std::{io::Write, process::Stdio, thread};

/// Stable 0.1.812 ends within 10 s.
const LEAVES: Duration = Duration::from_secs(10);

fn cloned(r: &Repo) {
    fs::create_dir(&r.root).unwrap();
    r.git(&["init", "-q"]);
    let config =
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    let test = "import t from 'node:test'; t('x', () => {});";
    fs::write(r.root.join("x.test.mjs"), test).unwrap();
}

fn deleted(r: &Repo) {
    // The daemon can still make a file while the tree goes.
    let end = Instant::now() + Duration::from_secs(5);
    while fs::remove_dir_all(&r.root).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
        assert!(Instant::now() < end);
    }
}

/// A clone whose daemon has run its test.
fn served() -> (Repo, Old) {
    let r = Repo::new();
    deleted(&r);
    cloned(&r);
    r.run(&["start"], 0);
    passes(&r);
    let lock = r.layout().unwrap().lifetime_lock().unwrap();
    let old = Old {
        name: owner(&r),
        lock: fs::File::open(lock).unwrap(),
    };
    (r, old)
}
struct Old {
    name: String,
    /// The daemon holds it until its process ends, whatever is at the path.
    lock: fs::File,
}
impl Old {
    fn leaves(&self) {
        let end = Instant::now() + LEAVES;
        while self.lock.try_lock().is_err() {
            assert!(
                Instant::now() < end,
                "the daemon of the deleted clone stays"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}
fn passes(r: &Repo) {
    let out = r.run(&["status", "--wait", "40000", "x.test.mjs"], 0);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("each with a current result"), "{text}");
}
/// Who answers at the clone's path now.
fn owner(r: &Repo) -> String {
    let s = r.layout().unwrap();
    let owner = socket::ping(&s, Instant::now() + LEAVES).unwrap();
    owner.incarnation
}
fn socket_of(r: &Repo) -> PathBuf {
    let id = squeal_store::layout::clone_id_of(r.root.join(".git").to_str().unwrap());
    r.temp.path().join(format!("squeal/squeal-{id}.sock"))
}

#[test]
fn a_daemon_leaves_a_deleted_clone_and_a_new_one_untouched() {
    let (r, old) = served();
    assert!(socket_of(&r).exists());
    deleted(&r);
    cloned(&r);
    old.leaves();
    assert!(!r.dir.exists(), "it wrote into the new clone");
    assert!(!socket_of(&r).exists());
}

#[test]
fn a_new_clone_at_the_path_gets_its_own_daemon_at_once() {
    for args in [&["start"][..], &["run", "--all", "--wait", "40000"]] {
        let (r, old) = served();
        deleted(&r);
        cloned(&r);
        r.run(args, 0);
        assert_ne!(owner(&r), old.name, "{args:?}");
        passes(&r);
        // Nor does the old one take the new one's socket with it.
        old.leaves();
        passes(&r);
    }
}

#[test]
fn a_hook_in_a_new_clone_at_the_path_starts_its_daemon() {
    let (r, old) = served();
    deleted(&r);
    cloned(&r);
    let mut hook = r
        .cli()
        .args(["hook", "claude-code", "session-start"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let input = squeal_json::object! {
        "hook_event_name" => "SessionStart", "source" => "startup",
        "session_id" => "s",
        "cwd" => r.root.to_str().unwrap()
    };
    let input = squeal_json::to_string(&input);
    hook.stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    assert!(hook.wait().unwrap().success());
    assert_ne!(owner(&r), old.name);
    passes(&r);
}
