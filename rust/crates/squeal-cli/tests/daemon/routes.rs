//! 032-540: a hook stores its session's route under a lock of the clone's `sessions` folder.
//! Behind another session's change it waits its turn; it ended silently after 250 ms.
use super::{Repo, seed, together::tells};
use std::{
    fs::{self, File},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Holds the lock for `hold` from now, in a thread of its own.
fn held(dir: PathBuf, hold: Duration) -> thread::JoinHandle<()> {
    let (tell, locked) = mpsc::channel();
    let holder = thread::spawn(move || {
        let dir = File::open(dir).unwrap();
        dir.try_lock().unwrap();
        tell.send(()).unwrap();
        thread::sleep(hold);
        dir.unlock().unwrap();
    });
    locked.recv().unwrap();
    holder
}

impl Repo {
    /// A daemon that serves, and the folder of routes a first session made.
    fn routed(&self) -> PathBuf {
        seed(&self.root, &self.runtime);
        let setup = self.cli().arg("start").output().unwrap();
        assert!(setup.status.success(), "{setup:?}");
        let start = self.hook("antigravity", "session-start", "SessionStart");
        assert!(start.contains("SQUEAL"), "{start}");
        let dir = self.runtime.join("squeal/sessions");
        assert!(dir.is_dir());
        dir
    }

    fn fails(&self) {
        fs::write(
            self.root.join("x.test.mjs"),
            "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});",
        )
        .unwrap();
        let db = rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0)";
        let until = Instant::now() + Duration::from_secs(30);
        while !db.query_row(sql, [], |row| row.get::<_, bool>(0)).unwrap() {
            assert!(Instant::now() < until, "no automatic failure");
            thread::sleep(Duration::from_millis(50));
        }
    }
}

#[test]
fn sessions_that_start_behind_a_held_route_lock_are_registered_and_told() {
    let repo = Repo::new();
    let dir = repo.routed();
    let holder = held(dir.clone(), Duration::from_millis(400));
    repo.start_together(4);
    holder.join().unwrap();
    repo.fails();
    // Their routes are stored: a later hook needs no lock. This one is held past every hook.
    let holder = held(dir, Duration::from_secs(4));
    let began = Instant::now();
    for out in repo.together(4, "post-tool-use", "PostToolUse") {
        tells(&out, "intentional");
    }
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "waited for the lock"
    );
    holder.join().unwrap();
}

/// The first hook of a session need not be its start: the plugin can come later.
#[test]
fn a_first_hook_without_a_start_stores_its_route_behind_a_held_lock() {
    let repo = Repo::new();
    let dir = repo.routed();
    repo.fails();
    let holder = held(dir.clone(), Duration::from_millis(400));
    let prompts = repo.together(2, "user-prompt-submit", "UserPromptSubmit");
    holder.join().unwrap();
    for out in prompts {
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    }
    let routes = fs::read_dir(dir).unwrap().flatten();
    let stored = routes.filter(|e| e.file_name().to_string_lossy().starts_with("roots-v1-"));
    assert_eq!(stored.count(), 3);
}

/// Its own deadline ends the wait, before the watchdog would and inside the host's 2 s.
#[test]
fn a_lock_that_is_never_free_costs_a_first_hook_its_own_deadline() {
    let repo = Repo::new();
    let dir = repo.routed();
    let holder = held(dir, Duration::from_secs(4));
    let began = Instant::now();
    let out = repo.hook_output("codex", "late", "session-start", "SessionStart", &[]);
    let took = began.elapsed();
    holder.join().unwrap();
    assert!(out.status.success() && out.stdout.is_empty(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "squeal codex session-start hook: hook unavailable\n"
    );
    assert!(took >= Duration::from_millis(1500), "{took:?}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}
