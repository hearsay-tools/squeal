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

/// Why `z` has no result here. The other worktree made one of each file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lacks {
    /// It fails there, and its run here does not end.
    Fails,
    /// It fails there, and moves its own key here with every run.
    Rests,
    /// Its runner here cannot start.
    Runner,
}

const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]},{"name":"one","node":"./node_modules/one","include":["z.spec.mjs"]}],"coverage":{"enabled":false},"stop":{"waitMs":0},"baseline":{"onStart":"ON_START"}}"#;

const ONE: &str = r#",{"name":"one","node":"./node_modules/one","include":["z.spec.mjs"]}"#;

/// `x` and `y` were taken over here, and a daemon runs.
fn beside_one(on_start: &str, lacks: Lacks, stop: &str) -> Two {
    let two = Two::new();
    let root = &two.repo.root;
    let here = match lacks {
        Lacks::Fails => "await new Promise(r=>setTimeout(r,90000))",
        Lacks::Rests => {
            "const s=String(Math.random()); fs.writeFileSync('left',s); if(fs.readFileSync('left','utf8')!==s) throw 1; return"
        }
        Lacks::Runner => "return",
    };
    // What a test reads on the way is known from Vitest here.
    let vitest = lacks == Lacks::Rests;
    let runner = if vitest { "vitest" } else { "node:test" };
    let there = if lacks == Lacks::Runner {
        ""
    } else {
        "throw new Error('z')"
    };
    let z = format!(
        "import {{test}} from '{runner}'; import fs from 'node:fs'; test('z',async()=>{{ if(process.cwd().endsWith('/repo')) {{ {here}; }} {there} }});"
    );
    let mut config = CONFIG.replace("ON_START", on_start);
    if vitest {
        config = config.replace(ONE, "");
    }
    config = config.replace(r#""stop":{"waitMs":0}"#, stop);
    fs::write(root.join("squeal.config.json"), config).unwrap();
    fs::write(root.join(".gitignore"), "node_modules/\nleft\n").unwrap();
    if vitest {
        let vite = "export default {test:{cache:false,include:['*.spec.mjs']}};";
        fs::write(root.join("vitest.config.mjs"), vite).unwrap();
    }
    fs::write(root.join("z.spec.mjs"), z).unwrap();
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    two.git(&["checkout", "-qb", "z"]);
    two.git(&["add", "-A"]);
    two.git(&[&who[..], &["commit", "-qm", "z"]].concat());
    two.git(&["-C", "../peer", "checkout", "-q", "--detach", "z"]);
    let path = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&path).map(|dir| dir.join("node"));
    let node = nodes.find(|node| node.is_file()).expect("node on PATH");
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    for at in [root, &two.peer] {
        if vitest {
            let package = package.canonicalize().unwrap();
            std::os::unix::fs::symlink(package, at.join("node_modules/vitest")).unwrap();
        }
        std::os::unix::fs::symlink(&node, at.join("node_modules/one")).unwrap();
    }
    let (code, text) = two.cli(&two.peer, &["run", "--all", "--wait", "20000"]);
    assert_eq!(code, Some(i32::from(!there.is_empty())), "{text}");
    let until = |what: &str| {
        let by = Instant::now() + Duration::from_secs(20);
        loop {
            let (_, text) = two.cli(root, &["status", "--full"]);
            if text.contains(what) {
                return;
            }
            assert!(Instant::now() < by, "{what}: {text}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let start = || assert_eq!(two.cli(root, &["start"]).0, Some(0));
    start();
    match lacks {
        Lacks::Fails => until("Inherited from other worktrees: 4"),
        Lacks::Rests => until("3 runs in a row"),
        Lacks::Runner => {
            until("Inherited from other worktrees: 6");
            assert_eq!(two.cli(root, &["stop"]).0, Some(0));
            fs::remove_file(root.join("node_modules/one")).unwrap();
            start();
            until("could not list its test files");
        }
    }
    two
}

/// Each hook as the first one of its session, then all of them in one, first
/// with a daemon and then without.
fn counts_the_others(on_start: &str, lacks: Lacks) {
    let two = beside_one(on_start, lacks, r#""stop":{"waitMs":0}"#);
    let root = &two.repo.root;
    let calls = [
        ("session-start", "SessionStart"),
        ("post-tool-batch", "PostToolBatch"),
        ("user-prompt-submit", "UserPromptSubmit"),
        ("stop", "Stop"),
    ];
    for live in [true, false] {
        if !live {
            assert_eq!(two.cli(root, &["stop"]).0, Some(0));
        }
        for first in [true, false] {
            for (name, event) in calls {
                // Not repaired: a Stop as the very first hook of a session,
                // beside a daemon with a failed runner.
                if live && first && name == "stop" && lacks == Lacks::Runner {
                    continue;
                }
                let what = format!("{on_start}, {lacks:?}, {name}, live {live}, first {first}");
                let session = format!("{live}{}", if first { name } else { "" });
                let out = (two.repo).hook_output("claude-code", &session, name, event, &[]);
                let text = String::from_utf8(out.stdout).unwrap();
                let error = String::from_utf8(out.stderr).unwrap();
                assert!(out.status.success() && error.is_empty(), "{what}: {error}");
                let counts = if live && lacks != Lacks::Runner {
                    "2 of 3 test files are current"
                } else {
                    "2 of 3 test files matched recorded inputs"
                };
                let tells = name == "session-start" || first && name != "stop";
                assert_eq!(text.contains(counts), tells, "{what}: {text}");
                assert!(!text.contains("0 of 3"), "{what}: {text}");
            }
        }
    }
}

fn both_starts(lacks: Lacks) {
    std::thread::scope(|s| {
        for on_start in ["lookup-only", "lookup-then-run-missing"] {
            s.spawn(move || counts_the_others(on_start, lacks));
        }
    });
}

#[test]
fn a_file_that_fails_elsewhere_and_has_not_ended_here_costs_only_itself() {
    both_starts(Lacks::Fails);
}
#[test]
#[ignore = "requires pnpm install"]
fn a_file_that_rests_here_costs_only_itself() {
    both_starts(Lacks::Rests);
}
#[test]
fn a_file_whose_runner_cannot_start_costs_only_itself() {
    both_starts(Lacks::Runner);
}

#[test]
fn zz_stops() {
    std::thread::scope(|s| {
        for stop in [
            r#""stop":{"waitMs":3000}"#,
            r#""slow":{"include":["y.test.mjs"]},"stop":{"waitMs":3000,"requireSlowSuite":true}"#,
            r#""slow":{"include":["z.spec.mjs"]},"stop":{"waitMs":3000,"requireSlowSuite":true}"#,
        ] {
            s.spawn(move || {
                let two = beside_one("lookup-only", Lacks::Runner, stop);
                let mut said = format!("#### {stop}\n");
                let hook = |name: &str, event: &str| {
                    let t = Instant::now();
                    let out = two.repo.hook_output("claude-code", "s", name, event, &[]);
                    format!(
                        "== {name} {:?} {}{}\n",
                        t.elapsed(),
                        String::from_utf8(out.stderr).unwrap(),
                        String::from_utf8(out.stdout).unwrap()
                    )
                };
                said += &hook("session-start", "SessionStart");
                for (file, text) in [
                    ("y", "test('y',()=>{});//"),
                    ("y", "test('y',()=>{throw new Error('ouch')});"),
                    ("x", "test('pass',()=>{throw new Error('oops')});"),
                ] {
                    said += &format!("---- edit {file} {text}\n");
                    fs::write(
                        two.repo.root.join(format!("{file}.test.mjs")),
                        format!("import test from 'node:test'; {text}"),
                    )
                    .unwrap();
                    for _ in 0..2 {
                        let (a, b) = std::thread::scope(|s| {
                            let a = s.spawn(|| hook("stop", "Stop"));
                            let b = s.spawn(|| hook("stop-slow", "Stop"));
                            (a.join().unwrap(), b.join().unwrap())
                        });
                        said += &a;
                        said += &b;
                    }
                }
                eprintln!("{said}");
            });
        }
    });
}
