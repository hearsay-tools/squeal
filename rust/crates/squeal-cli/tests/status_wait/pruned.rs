//! 032-764: the clean-up of a stable daemon takes the runs behind a worktree's
//! results, after another worktree has run the same state. Its hooks still
//! tell each failure and each fix once, without a restart. Real daemon, hooks,
//! runners and clean-up.
use super::*;
use rusqlite::Connection;
use std::{os::unix::fs::symlink, path::Path};

pub(super) mod python;
mod restarted;

pub(super) fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

impl Repo {
    pub(super) fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        let out = self.cmd("git").args(who).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?} {out:?}");
    }
    /// Vitest, as an install puts it here.
    pub(super) fn modules(&self) {
        let modules = self.root.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        let vitest = crates().join("node_modules/vitest").canonicalize().unwrap();
        symlink(vitest, modules.join("vitest")).unwrap();
    }
    pub(super) fn store(&self) -> Connection {
        let db = Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db
    }
    pub(super) fn count(&self, sql: &str) -> i64 {
        self.store().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// The second look at a new failure (032-904) has its result, nothing else
    /// is open, and worktrees with the same content have the same keys. Each
    /// worktree has a result at its key, and its own where the file fails: a
    /// failure of another worktree runs here as well, and no row says so before
    /// that run is queued. No wait waits for all that, so a count of runs has to.
    pub(super) fn looked_again(&self) {
        let open = "SELECT count(pending)+count(DISTINCT path||key)-count(DISTINCT path)
            +(SELECT count(*) FROM meta WHERE key LIKE 'reruns:%' AND value LIKE '%\"pending\":true%')
            +(SELECT count(*) FROM test_file_keys k WHERE NOT EXISTS (SELECT 1 FROM meta m
              WHERE m.key='dev.results.'||json_array(k.worktree_id,k.project,k.path)
              AND instr(m.value,'\"key\":\"'||k.key||'\"')
              AND (NOT instr(m.value,'\"producer\":') OR NOT EXISTS (SELECT 1 FROM results r
                JOIN checks c ON c.id=r.check_id WHERE r.key=k.key AND r.outcome='fail'
                AND c.project=k.project AND c.test_path=k.path))))
            FROM test_file_keys";
        let end = Instant::now() + Duration::from_secs(20);
        while self.count(open) > 0 {
            assert!(Instant::now() < end, "no second look");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Another worktree of the clone, on the same daemon.
    pub(super) fn peer(&self) -> Self {
        let root = self.home.join("peer");
        self.git(&["worktree", "add", "-q", "--detach", root.to_str().unwrap()]);
        let modules = self.root.join("node_modules").canonicalize().unwrap();
        symlink(modules, root.join("node_modules")).unwrap();
        Self {
            _dir: tempfile::tempdir_in("/tmp").unwrap(),
            home: self.home.clone(),
            root,
        }
    }

    fn hook(&self, session: &str, name: &str, event: &str) -> String {
        let payload = squeal_json::object! {
            "cwd" => self.root.to_str().unwrap(),
            "session_id" => session,
            "hook_event_name" => event, "source" => "startup", "prompt" => "go on",
            "tool_calls" => squeal_json::array![], "stop_hook_active" => false
        };
        let input = self.home.join(format!("{session}.json"));
        fs::write(&input, squeal_json::to_string(&payload)).unwrap();
        let mut cmd = self.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .args(["hook", "claude-code", name])
            .stdin(fs::File::open(input).unwrap())
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn begin(&self, session: &str) {
        self.hook(session, "session-start", "SessionStart");
        self.hook(session, "user-prompt-submit", "UserPromptSubmit");
    }

    fn after_tools(&self, session: &str) -> String {
        self.hook(session, "post-tool-batch", "PostToolBatch")
    }

    fn at_end(&self, session: &str) -> String {
        let text = self.hook(session, "stop", "Stop");
        self.hook(session, "user-prompt-submit", "UserPromptSubmit") + &text
    }

    /// Asks with nothing but hooks, `first` of the two until it tells `change`.
    /// It comes once.
    fn told_once(&self, session: &str, first: fn(&Self, &str) -> String, change: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        let mut text = String::new();
        while !text.contains(change) {
            assert!(Instant::now() < end, "{session}: no {change} in {text:?}");
            std::thread::sleep(Duration::from_millis(100));
            text += &first(self, session);
        }
        text += &self.after_tools(session);
        text += &self.at_end(session);
        assert_eq!(text.matches(change).count(), 1, "{session}: {text}");
    }
}

fn put(root: &Path, name: &str, text: &str) {
    fs::write(root.join(name), text).unwrap();
}

const LIB: [&str; 3] = [
    "lib.mjs",
    "export const good=false;",
    "export const good=true;",
];

/// The main worktree and another one, at one state.
fn bed(runner: &str) -> (Repo, Repo) {
    let main = Repo::new();
    let lane = match runner {
        "vitest" => "",
        _ => r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#,
    };
    let rest = r#""coverage":{"enabled":false},"complexity":{"enabled":false}"#;
    put(
        &main.root,
        "squeal.config.json",
        &format!("{{{lane}{rest}}}"),
    );
    if runner == "vitest" {
        let config = "export default {test:{include:['*.test.mjs']}};";
        put(&main.root, "vitest.config.mjs", config);
        main.modules();
    }
    put(&main.root, LIB[0], LIB[2]);
    let uses = format!(
        "import {{test}} from '{runner}';import {{good}} from './lib.mjs';
         test('uses',()=>{{if(!good)throw Error('red')}});"
    );
    put(&main.root, "x.test.mjs", &uses);
    // The edits below leave this one current, with a result that lost its run.
    let alone = format!("import {{test}} from '{runner}';test('alone',()=>{{}});");
    put(&main.root, "z.test.mjs", &alone);
    put(&main.root, ".gitignore", "node_modules\n");
    main.git(&["add", "-A"]);
    main.git(&["commit", "-qm", "tests"]);
    let peer = main.peer();
    (main, peer)
}

fn runs(repo: &Repo) -> String {
    let id = squeal_store::layout::worktree_id_for(&repo.root).unwrap();
    format!("FROM runs WHERE worktree_id='{id}'")
}

/// `main` runs the same state, and the clean-up takes the runs that `of` had.
fn cleaned(main: &Repo, of: &Repo) {
    let ids = format!("SELECT group_concat(quote(id)) {}", runs(of));
    let ids: String = main.store().query_row(&ids, [], |r| r.get(0)).unwrap();
    main.run(&["run", "--all", "--force", "--wait"], 0);
    let prune = crates().join("rust/crates/squeal-daemon/tests/registration/crossings/prune.mjs");
    let store = main.root.join(".git/squeal/store.sqlite");
    let args = [prune.to_str().unwrap(), store.to_str().unwrap(), "8"];
    let out = main.cmd("node").args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let left = format!("SELECT count(*) FROM runs WHERE id IN ({ids})");
    assert_eq!(main.count(&left), 0);
}

/// `taken`: what the clean-up takes is a pass that the worktree took over.
/// `lib`: a file that a test imports, its broken text and its good one.
fn told_after_the_clean_up((main, peer): (Repo, Repo), lib: [&str; 3], taken: bool) {
    let mut child = main.start();
    let before = if taken { &main } else { &peer };
    before.run(&["run", "--all", "--force", "--wait"], 0);
    peer.run(&["run", "--all", "--wait"], 0);
    let own = main.count(&format!("SELECT count(*) {}", runs(&peer)));
    assert_eq!(own == 0, taken);
    peer.begin("old");
    peer.after_tools("old");
    cleaned(&main, before);

    peer.begin("new");
    peer.begin("at the end");
    let [name, bad, good] = lib;
    for (text, change) in [(bad, "PASS -> FAIL"), (good, "FAIL -> PASS")] {
        put(&peer.root, name, text);
        peer.told_once("old", Repo::after_tools, change);
        peer.told_once("new", Repo::after_tools, change);
        peer.told_once("at the end", Repo::at_end, change);
    }
    main.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn hooks_tell_node_tests_after_the_clean_up_took_the_runs() {
    told_after_the_clean_up(bed("node:test"), LIB, false);
}

#[test]
#[ignore = "requires pnpm install"]
fn hooks_tell_vitest_after_the_clean_up_took_the_runs() {
    told_after_the_clean_up(bed("vitest"), LIB, false);
}

/// The state stays the same, so what the first clean-up owed is of this key.
#[test]
#[ignore = "requires pnpm install"]
fn each_clean_up_at_one_state_is_answered() {
    for runner in ["node:test", "vitest"] {
        let (main, peer) = bed(runner);
        let mut child = main.start();
        peer.run(&["run", "--all", "--force", "--wait"], 0);
        for round in 0..3 {
            cleaned(&main, &peer);
            peer.run(&["run", "--all", "--wait"], 0);
            let s = peer.status(&[], 0);
            let current = s["testFileCounts"]["current"].as_i64();
            assert_eq!(current, Some(2), "{runner} {round}: {s:?}");
        }
        main.stop();
        assert!(child.wait().unwrap().success());
    }
}

#[test]
fn node_in_a_container_keeps_the_test_output_on_the_host() {
    let r = Repo::new();
    python::docker(&r.home, &[&r.root]);
    fs::write(
        r.home.join("js"),
        format!("{}\n", std::env::var("PATH").unwrap()),
    )
    .unwrap();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["*.test.mjs"],"container":"backend"}],
        "containers":{"backend":{"image":"demo","keyMode":"image-id"}},
        "coverage":{"enabled":false}}"#,
    )
    .unwrap();
    let mut child = r.start();
    r.run(&["run", "--all", "--wait=15000"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    let sql = "SELECT log_dir FROM runs ORDER BY rowid DESC LIMIT 1";
    let dir: String = r.store().query_row(sql, [], |row| row.get(0)).unwrap();
    let logs = Path::new(&dir).join("node-test/app");
    assert!(logs.join("events-0.ndjson").is_file(), "{logs:?}");
    assert!(logs.join("run.json").is_file());
}
