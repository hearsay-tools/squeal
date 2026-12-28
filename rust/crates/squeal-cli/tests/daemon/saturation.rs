//! 032-1098: one clone with more registered sessions than engine slots.
use super::*;
use std::{io::Write, process::Stdio, thread};

fn invoke(repo: &Repo, n: usize, args: &[&str]) -> String {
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
    println!(
        "tree {n} {args:?} {:?} exit {:?}: {text:?} stderr {:?}",
        now.elapsed(),
        out.status.code(),
        String::from_utf8(out.stderr).unwrap()
    );
    text
}

const OPEN: &[&str] = &["session-start", "SessionStart"];
const TOOL: &[&str] = &["post-tool-use", "PostToolUse"];

#[test]
fn next_session_is_served() {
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
    thread::sleep(Duration::from_secs(3));
    println!("roots before {}", count());
    let open = invoke(&repo, 33, OPEN);
    fs::write(
        repo.runtime.join("33/x.test.mjs"),
        "import test from 'node:test'; test('broken',()=>{throw Error('tree 33')});",
    )
    .unwrap();
    invoke(&repo, 33, TOOL);
    for args in [
        &["start"][..],
        &["status"],
        &["status", "--wait", "3000"],
        &["status", "--wait", "3000", "x.test.mjs"],
        &["run", "x.test.mjs"],
        &["run", "tests", "x.test.mjs"],
        TOOL,
        &["stop", "Stop"],
    ] {
        invoke(&repo, 33, args);
    }
    invoke(&repo, 1, &["stop"]);
    thread::sleep(Duration::from_secs(3));
    println!("roots after release {}", count());
    invoke(&repo, 33, &["status"]);
    invoke(&repo, 33, TOOL);
    thread::sleep(Duration::from_secs(2));
    println!("roots after tool {}", count());
    invoke(&repo, 33, &["status"]);
    invoke(&repo, 33, TOOL);
    repo.shutdown();
    assert!(open.contains("SQUEAL · registered"));
}
