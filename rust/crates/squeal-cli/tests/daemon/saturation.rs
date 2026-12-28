//! 032-1098: one clone with more registered sessions than engine slots.
use super::*;
use std::{io::Write, process::Stdio, thread};

fn invoke(repo: &Repo, n: usize, args: &[&str]) -> (i32, String) {
    let mut cli = repo.cli();
    let root = repo.runtime.join(n.to_string());
    cli.current_dir(&root);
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
        let payload = squeal_json::object! {"cwd"=>".","session_id"=>format!("tree-{n}"),"hook_event_name"=>*event,"source"=>"startup"};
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
    if n == 33 {
        assert!(
            elapsed < Duration::from_millis(1500),
            "{args:?} took {elapsed:?}"
        );
    }
    (out.status.code().unwrap(), text + &error)
}

const OPEN: &[&str] = &["session-start", "SessionStart"];
const TOOL: &[&str] = &["post-tool-use", "PostToolUse"];

#[test]
fn full_registry_answers_once_and_never_blames_the_shared_process() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    for i in 1..=33 {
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
        if i <= 32 {
            invoke(&repo, i, OPEN);
        }
    }
    let (layout, owner) = repo.ready();
    let count = || {
        call(&layout, &owner, Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(count(), 32);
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
        assert_eq!(invoke(&repo, 33, args), (0, String::new()));
    }
    refused(&["start"], 1);
    refused(&["status"], 0);
    refused(&["status", "--wait", "3000"], 0);
    refused(&["status", "--wait", "3000", "x.test.mjs"], 3);
    refused(&["run", "tests", "x.test.mjs"], 1);
    assert_eq!(count(), 32);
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
