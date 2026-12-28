//! 032-1087: the tests ran in another worktree of the clone, at the same files.
//! Each hook counts them as `squeal status` does, and as if they had run here.
use super::*;
use std::path::Path;

const TESTS: usize = 2;

struct Two {
    repo: Repo,
    peer: PathBuf,
}
impl Two {
    fn new() -> Self {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let peer = repo.runtime.join("peer");
        let two = Self { repo, peer };
        let y = "import test from 'node:test'; test('y',()=>{});";
        fs::write(two.repo.root.join("y.test.mjs"), y).unwrap();
        let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        two.git(&["add", "-A"]);
        two.git(&[&who[..], &["commit", "-qm", "y"]].concat());
        two.git(&["worktree", "add", "--detach", "-q", "../peer"]);
        fs::create_dir(two.peer.join("node_modules")).unwrap();
        two
    }
    fn git(&self, args: &[&str]) {
        let mut git = self.repo.command("git");
        assert!(git.args(args).status().unwrap().success());
    }
    fn cli(&self, at: &Path, args: &[&str]) -> (Option<i32>, String) {
        let out = (self.repo.cli().current_dir(at).args(args)).output();
        let out = out.unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        (out.status.code(), text)
    }
    fn run(&self, at: &Path) {
        let (code, text) = self.cli(at, &["run", "--all", "--wait", "20000"]);
        assert_eq!(code, Some(0), "{text}");
    }
}

/// What each hook says, with the state of the daemon that it met.
fn told(own: bool) -> Vec<(&'static str, String)> {
    let two = Two::new();
    let root = &two.repo.root;
    two.run(if own { root } else { &two.peer });
    assert_eq!(two.cli(root, &["start"]).0, Some(0));
    two.run(root);
    let (_, text) = two.cli(root, &["status", "--full"]);
    let inherited = text.contains(&format!("Inherited from other worktrees: {}", 2 * TESTS));
    assert_eq!(inherited, !own, "{text}");
    let mut said = vec![];
    let mut hooks = |names: [&'static str; 5]| {
        let calls = [
            ("session-start", "SessionStart"),
            ("session-start", "SessionStart"),
            ("post-tool-batch", "PostToolBatch"),
            ("user-prompt-submit", "UserPromptSubmit"),
            ("stop", "Stop"),
        ];
        for (n, (what, (name, event))) in names.into_iter().zip(calls).enumerate() {
            // The second one starts the first one's session again.
            let session = format!("{}{}", names[0], n.max(1));
            let out = (two.repo).hook_output("claude-code", &session, name, event, &[]);
            let text = String::from_utf8(out.stdout).unwrap();
            let error = String::from_utf8(out.stderr).unwrap();
            assert!(out.status.success() && error.is_empty(), "{what}: {error}");
            said.push((what, text));
        }
    };
    hooks(["start", "resume", "tool", "prompt", "end of turn"]);
    assert_eq!(two.cli(root, &["stop"]).0, Some(0));
    hooks([
        "no daemon: start",
        "no daemon: resume",
        "no daemon: tool",
        "no daemon: prompt",
        "no daemon: end of turn",
    ]);
    said
}

#[test]
fn each_hook_counts_a_result_that_another_worktree_made() {
    let [own, taken] = std::thread::scope(|s| {
        [true, false]
            .map(|own| s.spawn(move || told(own)))
            .map(|t| t.join().unwrap())
    });
    let live = format!("all {TESTS} test files are current");
    let recorded = format!("{TESTS} of {TESTS} test files matched recorded inputs");
    for ((what, own), (_, taken)) in own.iter().zip(&taken) {
        assert_eq!(taken, own, "{what}");
        let counts = if what.starts_with("no daemon") {
            &recorded
        } else {
            &live
        };
        assert!(own.is_empty() || own.contains(counts), "{what}: {own}");
    }
    let silent = own.iter().filter(|(_, text)| text.is_empty()).count();
    assert!(silent <= 2, "{own:?}");
}
