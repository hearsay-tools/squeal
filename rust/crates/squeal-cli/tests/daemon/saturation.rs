//! 032-1098: one clone with more registered sessions than engine slots.
use super::*;
use std::{io::Write, process::Stdio, thread};

fn invoke(repo: &Repo, n: usize, args: &[&str]) -> (i32, String) {
    let mut cli = repo.cli();
    let root = repo.runtime.join(n.to_string());
    cli.current_dir(&root);
    cli.env("SQUEAL_PROBE_MISS", repo.runtime.join("probe-miss"));
    let now = Instant::now();
    let out = if let [name, event] = args
        && event.starts_with(char::is_uppercase)
    {
        let mut child = cli
            .args(["hook", "codex", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let session = format!("tree-{n}");
        let payload = squeal_json::object! {
            "cwd"=>".","hook_event_name"=>*event,"source"=>"startup",
            "session_id"=>session
        };
        child
            .stdin
            .take()
            .unwrap()
            .write_all(squeal_json::to_string(&payload).as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    } else {
        cli.args(args).output().unwrap()
    };
    let text = String::from_utf8(out.stdout).unwrap();
    let elapsed = now.elapsed();
    let error = String::from_utf8(out.stderr).unwrap();
    println!(
        "tree {n} {args:?} {:?} exit {:?}: {text:?} stderr {:?}",
        elapsed,
        out.status.code(),
        error
    );
    if n == 33 && !args.contains(&"20000") && args != TOOL {
        assert!(
            elapsed < Duration::from_millis(1500),
            "{args:?} took {elapsed:?}"
        );
    }
    (out.status.code().unwrap(), text + &error)
}

// These fixtures fill a clone. Keep their peaks apart on small CI machines.
pub(super) static CLONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
const OPEN: &[&str] = &["session-start", "SessionStart"];
const TOOL: &[&str] = &["post-tool-use", "PostToolUse"];

#[test]
fn full_registry_answers_once_and_never_blames_the_shared_process() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let _turn = CLONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let repo = trees();
    let mut holds = vec![];
    for i in 1..=32 {
        start(&repo, i);
        // Each worktree has a command in progress and an edit waiting for it.
        holds.push(
            repo.cli()
                .current_dir(repo.runtime.join(i.to_string()))
                .args(["hold", "--", "cat"])
                .stdin(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    let (layout, owner) = repo.ready();
    let count = || {
        call(&layout, &owner, Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .len()
    };
    until(|| {
        call(&layout, &owner, Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["observation"]["held"].as_bool() == Some(true))
            .count()
            == 32
    });
    for i in 1..=32 {
        edit(&repo, i);
    }
    let refused = |args: &[&str], code| {
        let (exit, text) = invoke(&repo, 33, args);
        assert_eq!(exit, code, "{text}");
        assert!(
            text.contains("32 worktrees") && text.contains("squeal stop"),
            "{text}"
        );
        assert!(!text.contains("end that process"), "{text}");
    };
    refused(OPEN, 0);
    for args in [TOOL, TOOL, &["stop", "Stop"]] {
        let began = Instant::now();
        assert_eq!(invoke(&repo, 33, args), (0, String::new()));
        assert!(began.elapsed() < Duration::from_millis(1500));
    }
    refused(&["start"], 1);
    refused(&["status"], 0);
    refused(&["status", "--wait", "3000"], 0);
    refused(&["status", "--wait", "3000", "x.test.mjs"], 3);
    refused(&["run", "tests", "x.test.mjs"], 1);
    assert_eq!(count(), 32);
    for hold in &mut holds {
        drop(hold.stdin.take());
    }
    for mut hold in holds {
        assert!(hold.wait().unwrap().success());
    }
    assert_eq!(invoke(&repo, 1, &["stop"]).0, 0);
    let by = end();
    while count() == 32 && Instant::now() < by {
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(count(), 31);
    assert!(invoke(&repo, 33, TOOL).1.contains("SQUEAL · registered"));
    assert_eq!(count(), 32);
    repo.shutdown();
}

fn trees() -> Repo {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    for i in 1..=34 {
        let root = repo.runtime.join(i.to_string());
        assert!(
            repo.command("git")
                .args(["worktree", "add", "--detach", "-q"])
                .arg(&root)
                .status()
                .unwrap()
                .success()
        );
        fs::create_dir(root.join("node_modules")).unwrap();
    }
    repo
}
fn until(mut ready: impl FnMut() -> bool) {
    let by = Instant::now() + Duration::from_secs(30);
    while !ready() {
        assert!(Instant::now() < by, "did not settle");
        thread::sleep(Duration::from_millis(100));
    }
}
fn start(repo: &Repo, i: usize) {
    let (exit, msg) = invoke(repo, i, OPEN);
    assert_eq!(exit, 0);
    if !msg.contains("SQUEAL · registered") {
        let why = fs::read_to_string(repo.runtime.join("probe-miss")).unwrap_or_default();
        println!("PROBE MISSES of tree {i}:\n{why}PROBE END");
        println!("PROBE again: {:?}", invoke(repo, i, OPEN));
    }
    assert!(msg.contains("SQUEAL · registered"), "{i}: {msg}");
}
fn edit(repo: &Repo, i: usize) {
    let js = format!(
        "import test from 'node:test'; test('broken',()=>{{throw Error('tree-{i}-broken')}});"
    );
    fs::write(repo.runtime.join(format!("{i}/x.test.mjs")), js).unwrap();
}
fn served(repo: &Repo, i: usize) -> bool {
    let (layout, owner) = repo.ready();
    let root = repo.runtime.join(i.to_string());
    let id = squeal_store::layout::worktree_id_for(&root).unwrap();
    let stats = call(&layout, &owner, Request::Stats);
    let roots = stats["roots"].as_array().unwrap();
    assert!(roots.len() <= 32);
    roots.iter().any(|r| r["worktree"].as_str() == Some(&id))
}
const WAIT: &[&str] = &["status", "--wait", "20000", "x.test.mjs"];
fn failure(repo: &Repo, i: usize) {
    let (code, text) = invoke(repo, i, WAIT);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains(&format!("tree-{i}-broken")), "{text}");
}
fn once(repo: &Repo, i: usize) {
    let told = || {
        invoke(repo, i, TOOL)
            .1
            .contains(&format!("tree-{i}-broken"))
    };
    if i == 2 {
        assert!(told(), "the first hook must deliver the stored failure");
    } else {
        until(told);
    }
    for _ in 0..3 {
        assert!(!told(), "tree {i}: duplicate");
    }
}

#[test]
fn resting_trees_return_with_their_ledger_and_receipts() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let _turn = CLONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let repo = trees();
    // Two known failures. Only the first session has heard its news.
    for i in 1..=3 {
        start(&repo, i);
        assert_eq!(
            invoke(&repo, i, &["run", "tests", "x.test.mjs", "--wait", "20000"]).0,
            0
        );
        if i != 3 {
            edit(&repo, i);
            failure(&repo, i);
            if i == 1 {
                once(&repo, i);
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    for i in 4..=32 {
        start(&repo, i);
    }
    start(&repo, 33);
    assert!(!served(&repo, 1));
    invoke(&repo, 33, &["status", "--wait", "20000"]);
    edit(&repo, 33);
    failure(&repo, 33);
    once(&repo, 33);
    let msg = invoke(&repo, 1, TOOL).1;
    assert!(served(&repo, 1));
    assert!(!msg.contains("tree-1-broken"), "{msg}");
    assert!(
        invoke(&repo, 1, &["status"])
            .1
            .contains("Known failures: 1")
    );
    assert!(!served(&repo, 2));
    once(&repo, 2);
    assert!(served(&repo, 2));
    assert!(!served(&repo, 3));
    // No hook, watcher or explicit run. Plain status must discover the edit.
    edit(&repo, 3);
    let status = invoke(&repo, 3, &["status"]).1;
    assert!(
        !status.contains("1 passed")
            && (!status.contains("1 test file current") || status.contains("Known failures: 1")),
        "{status}"
    );
    assert!(served(&repo, 3));
    failure(&repo, 3);
    once(&repo, 3);
    for _ in 0..3 {
        assert!(!invoke(&repo, 1, TOOL).1.contains("tree-1-broken"));
    }
    let absent = || (4..=32).find(|&i| !served(&repo, i)).unwrap();
    // A hook can be first, too. No status or run between the edit and the news.
    let peer = absent();
    // Two roots want a place at once. Neither may displace the other.
    thread::scope(|s| {
        s.spawn(|| start(&repo, 34));
        edit(&repo, peer);
        once(&repo, peer);
    });
    assert!(served(&repo, peer) && served(&repo, 34));
    let stopped = absent();
    let lost = (4..=32)
        .find(|&i| i != stopped && !served(&repo, i))
        .unwrap();
    repo.shutdown();
    let lock = fs::File::open(repo.root.join(".git/squeal/daemon-lifetime.lock")).unwrap();
    until(|| lock.try_lock().is_ok());
    drop(lock);
    edit(&repo, lost);
    let stored = invoke(&repo, lost, &["status"]).1;
    assert!(
        stored.contains("No verdict")
            && stored.contains("comparison")
            && !stored.contains("1 passed"),
        "{stored}"
    );
    let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).unwrap();
    assert!(socket::ping(&layout, end()).is_err());
    assert_eq!(invoke(&repo, 1, &["start"]).0, 0);
    assert_eq!(invoke(&repo, stopped, &["stop", "--until-start"]).0, 0);
    invoke(&repo, stopped, &["status"]);
    assert!(!served(&repo, stopped));
    failure(&repo, lost);
    once(&repo, lost);
    repo.shutdown();
}
