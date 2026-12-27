//! 032-1057: a file whose saved result still counts runs once more, because
//! somebody forced it or asked for a retry, or by itself after a new failure.
//! Its row stays current up to the new result. The hooks beside that run still
//! have the news of all files, and a fix waits for its end.
use super::{Repo, repairs::until};
use squeal_json::{object, to_string};
use std::{
    fs,
    io::Write as _,
    process::{Child, Stdio},
    time::{Duration, Instant},
};

mod guards;

const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],
    "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
const BROKEN: &str = "PASS -> FAIL";
const FIXED: &str = "FAIL -> PASS";

/// Each asks in a session of its own, named like this.
const HOOKS: [&str; 6] = ["edit", "read", "prompt", "stop", "codex-tool", "codex-stop"];

struct Bed(Repo);

impl Bed {
    /// `x` and `y` pass, and all sessions have heard their start.
    fn new() -> Self {
        Self::with(CONFIG)
    }

    fn with(config: &str) -> Self {
        let r = Repo::new();
        for file in fs::read_dir(&r.root).unwrap().map(|f| f.unwrap().path()) {
            if file.to_str().unwrap().ends_with(".test.mjs") {
                fs::remove_file(file).unwrap();
            }
        }
        r.put("squeal.config.json", config);
        let b = Self(r);
        for name in ["x", "y"] {
            b.write(name, "");
        }
        b.0.cli(&["run", "--all", "--wait", "30000"], 0);
        for who in HOOKS {
            assert!(b.starts(who).contains("SQUEAL · registered"), "{who}");
        }
        b
    }

    /// Counts its runs since this edit with a byte each.
    fn write(&self, name: &str, body: &str) {
        fs::remove_file(self.path("runs", name, 0)).ok();
        let text = "import test from 'node:test';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
appendFileSync('../runs-NAME-0','x');
const n=readFileSync('../runs-NAME-0','utf8').length;
test('works',async()=>{
 while(existsSync('../hold-NAME-'+n))await new Promise(r=>setTimeout(r,10));
 BODY
});";
        let text = text.replace("NAME", name).replace("BODY", body);
        self.0.put(&format!("{name}.test.mjs"), &text);
    }

    fn path(&self, what: &str, name: &str, n: usize) -> std::path::PathBuf {
        self.0.root.join(format!("../{what}-{name}-{n}"))
    }

    /// Run `n` of `name` since its last edit does not end until `release`.
    fn hold(&self, name: &str, n: usize) {
        fs::write(self.path("hold", name, n), "").unwrap();
    }

    #[track_caller]
    fn began(&self, name: &str, n: usize) {
        until(|| self.runs(name) == n);
    }

    /// How often it ran since its last edit.
    fn runs(&self, name: &str) -> usize {
        fs::read(self.path("runs", name, 0)).map_or(0, |b| b.len())
    }

    /// The store has this result, as a current one.
    #[track_caller]
    fn saved(&self, name: &str, outcome: &str) {
        let sql = "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE c.kind='test' AND c.test_path=? AND s.outcome=? AND s.validity='current'";
        let path = format!("{name}.test.mjs");
        until(|| self.0.db().query_row(sql, [&*path, outcome], |r| r.get(0)) == Ok(1));
    }

    /// No run is open, and none starts.
    fn rests(&self) {
        let sql = "SELECT count(*) FROM runs WHERE ended_at IS NULL";
        for _ in 0..4 {
            until(|| self.0.db().query_row(sql, [], |r| r.get(0)) == Ok(0));
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// It fails, and has had its second run.
    fn breaks(&self, name: &str) {
        self.write(name, "throw Error('red');");
        self.began(name, 2);
        self.saved(name, "fail");
        self.rests();
    }

    fn call(&self, harness: &str, entry: &str, event: &str, who: &str) -> String {
        let tool = if who == "edit" { "Edit" } else { "Read" };
        let input = to_string(&object! {
            "session_id" => who, "hook_event_name" => event, "cwd" => self.0.root.to_str().unwrap(),
            "source" => "startup", "prompt" => "go on", "stop_hook_active" => false,
            "tool_name" => tool, "tool_calls" => vec![object! {"tool_name" => tool}]
        });
        let mut cmd = self.0.cmd(env!("CARGO_BIN_EXE_squeal"));
        let (stdin, out) = (Stdio::piped(), Stdio::piped());
        let began = Instant::now();
        let mut hook = (cmd.args(["hook", harness, entry]).stdin(stdin).stdout(out))
            .spawn()
            .unwrap();
        let mut pipe = hook.stdin.take().unwrap();
        pipe.write_all(input.as_bytes()).unwrap();
        drop(pipe);
        let out = hook.wait_with_output().unwrap();
        assert!(out.status.success(), "{who}: {out:?}");
        assert!(began.elapsed() < Duration::from_secs(2), "{who}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn starts(&self, who: &str) -> String {
        let harness = if who.starts_with("codex") {
            "codex"
        } else {
            "claude-code"
        };
        self.call(harness, "session-start", "SessionStart", who)
    }

    fn hook(&self, who: &str) -> String {
        let (harness, entry, event) = match who {
            "prompt" => ("claude-code", "user-prompt-submit", "UserPromptSubmit"),
            who if who.starts_with("stop") => ("claude-code", "stop", "Stop"),
            who if who.starts_with("codex-stop") => ("codex", "stop", "Stop"),
            "codex-tool" => ("codex", "post-tool-use", "PostToolUse"),
            _ => ("claude-code", "post-tool-batch", "PostToolBatch"),
        };
        self.call(harness, entry, event, who)
    }

    /// Each hook tells these changes, `what` of each file, and then no more.
    /// Answers how many of them were told as pending.
    #[track_caller]
    fn told(&self, what: &str, files: &[&str]) -> usize {
        let (mut wrong, mut pending) = (vec![], 0);
        for who in HOOKS {
            let text = self.hook(who);
            let right = text.matches(what).count() == files.len()
                && text.matches("-> ").count() == files.len()
                && (files.iter()).all(|name| text.contains(&format!("{name}.test.mjs")));
            pending += text.split("revision ").filter(|t| unsure(t)).count();
            if !right {
                wrong.push(format!("{who}: {text:?}"));
            }
        }
        assert!(wrong.is_empty(), "{what} {files:?}: {wrong:#?}");
        self.silent();
        pending
    }

    #[track_caller]
    fn silent(&self) {
        let news = HOOKS.map(|who| (who, self.hook(who)));
        let news: Vec<_> = news
            .iter()
            .filter(|(_, text)| text.contains("-> "))
            .collect();
        assert!(news.is_empty(), "{news:#?}");
    }

    /// A session that starts beside the run hears both failures, and is known.
    #[track_caller]
    fn new_session(&self) {
        let text = self.starts("new");
        for name in ["x", "y"] {
            let failure = format!("FAIL  [app] {name}.test.mjs");
            assert!(text.contains(&failure), "{text:?}");
        }
        assert!(!self.hook("new").contains("-> "));
    }

    /// All run again, and only run `n` of `x` is held.
    #[track_caller]
    fn forced(&self, n: usize) -> Child {
        let mut cmd = self.0.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.args(["run", "--all", "--force", "--wait", "30000"]);
        let before = self.runs("y");
        let run = cmd.stdout(Stdio::null()).spawn().unwrap();
        self.alone(n, before);
        run
    }

    /// `y` has run again too, and only this run of `x` is open. A file whose
    /// run ends while a hook reads is news for the next hook (032-584).
    #[track_caller]
    fn alone(&self, n: usize, y: usize) {
        self.began("x", n);
        self.began("y", y + 1);
        let sql = "SELECT count(*) FROM test_file_keys WHERE pending IS NOT NULL";
        for _ in 0..3 {
            until(|| self.0.db().query_row(sql, [], |r| r.get(0)) == Ok(1));
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Run `n` of `x` ends. Its result is the same, so it is no news.
    fn release(&self, n: usize) {
        fs::remove_file(self.path("hold", "x", n)).unwrap();
        self.rests();
    }
}

/// Of the text after "revision ": it is "N pending".
fn unsure(text: &str) -> bool {
    let text = text.trim_start_matches(|c: char| c.is_ascii_digit());
    text.starts_with(" pending")
}

#[test]
fn failures_are_told_beside_a_forced_run() {
    let b = Bed::new();
    b.breaks("y");
    b.breaks("x");
    b.hold("x", 3);
    let mut run = b.forced(3);
    assert_eq!(b.told(BROKEN, &["x", "y"]), HOOKS.len());
    b.new_session();
    b.release(3);
    run.wait().unwrap();
    b.silent();
    // Its start beside the run has registered the new session.
    b.write("x", "");
    b.saved("x", "pass");
    b.rests();
    assert!(b.hook("new").contains(FIXED));
}

#[test]
fn failures_are_told_beside_a_retry() {
    let b = Bed::new();
    b.breaks("y");
    b.breaks("x");
    b.hold("x", 3);
    b.0.cli(&["retry", "x.test.mjs", "--reason", "environment"], 0);
    b.began("x", 3);
    assert_eq!(b.told(BROKEN, &["x", "y"]), HOOKS.len());
    b.new_session();
    b.release(3);
    b.silent();
}

/// What every new failure does, for as long as its file takes to run.
#[test]
fn failures_are_told_beside_the_second_run_of_a_new_one() {
    let b = Bed::new();
    b.breaks("y");
    b.hold("x", 2);
    b.write("x", "throw Error('red');");
    b.saved("x", "fail");
    b.began("x", 2);
    b.told(BROKEN, &["x", "y"]);
    b.new_session();
    b.release(2);
    b.silent();
}

/// The fix is not told as long as a run of its file is open. The new failure of
/// another file is.
#[test]
fn a_fix_is_told_once_after_the_run_that_is_open() {
    let b = Bed::new();
    b.breaks("x");
    b.told(BROKEN, &["x"]);
    b.write("x", "// repaired");
    b.saved("x", "pass");
    b.breaks("y");
    b.hold("x", 2);
    let mut run = b.forced(2);
    b.told(BROKEN, &["y"]);
    b.release(2);
    run.wait().unwrap();
    b.told(FIXED, &["x"]);
}
