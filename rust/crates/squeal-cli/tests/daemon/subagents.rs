//! 032-1179: tool and stop hooks can run in the parent's worktree.
use super::{Connection, Repo, fs, seed};
use squeal_json::{Value, parse, to_string};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
};

struct Host<'a> {
    repo: &'a Repo,
    harness: &'a str,
}

impl Host<'_> {
    fn hook(&self, at: &Path, event: &str, agent: Option<&str>) -> String {
        let codex = self.harness == "codex";
        let samples = if codex {
            "fixtures/codex-hooks/exec"
        } else {
            "harness/recorded"
        };
        let name = match event {
            "tool" if codex => "post-tool-use",
            "tool" => "post-tool-batch",
            "resume" | "compact" => "session-start",
            _ => event,
        };
        let prefix = if agent.is_some() && event == "tool" {
            "subagent-"
        } else {
            ""
        };
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../test/{samples}/{prefix}{name}.json"));
        let Value::Object(mut input) = parse(&fs::read_to_string(sample).unwrap()).unwrap() else {
            unreachable!()
        };
        input.insert("cwd", at.to_str().unwrap());
        input.insert("session_id", "session");
        input.insert(
            stringify!(transcript_path),
            format!("rollout-{}.jsonl", agent.unwrap_or("session")),
        );
        if let Some(id) = agent {
            input.insert("agent_id", id);
        }
        if matches!(event, "resume" | "compact") {
            input.insert("source", event);
        }
        let entry = match name {
            "subagent-start" if !codex => "session-start",
            "subagent-stop" if !codex => "stop",
            _ => name,
        };
        let mut hook = self
            .repo
            .cli()
            .current_dir(at)
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .env("SQUEAL_WAITER_TIMEOUT_MS", "50")
            .args(["hook", self.harness, entry])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        hook.stdin
            .take()
            .unwrap()
            .write_all(to_string(&Value::Object(input)).as_bytes())
            .unwrap();
        let out = hook.wait_with_output().unwrap();
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{event}: {out:?}"
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn routes(&self, expected: &[(&str, &str)]) {
        let db = Connection::open(self.repo.root.join(".git/squeal/store.sqlite")).unwrap();
        let mut q = db
            .prepare(
                "SELECT agent_id,root FROM consumers c JOIN worktrees w
            ON w.id=c.worktree_id ORDER BY agent_id,root",
            )
            .unwrap();
        let got: Vec<(String, PathBuf)> = q
            .query_map([], |r| {
                Ok((r.get(0)?, PathBuf::from(r.get::<_, String>(1)?)))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let want: Vec<_> = expected
            .iter()
            .map(|(agent, root)| (agent.to_string(), self.repo.runtime.join(root)))
            .collect();
        assert_eq!(got, want);
    }

    fn start(&self, dir: &Path) {
        let out = self
            .repo
            .cli()
            .current_dir(dir)
            .args(["start"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }

    fn linked(&self, name: &str) -> PathBuf {
        let dir = self.repo.runtime.join(name);
        assert!(
            self.repo
                .command("git")
                .args(["worktree", "add", "-q", "--detach"])
                .arg(&dir)
                .status()
                .unwrap()
                .success()
        );
        self.start(&dir);
        dir
    }
}

fn isolated(harness: &str) {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let h = Host {
        repo: &repo,
        harness,
    };
    let parent = &repo.root;
    h.start(parent);
    assert!(h.hook(parent, "session-start", None).contains("registered"));
    let a = h.linked("a");
    assert!(
        h.hook(&a, "subagent-start", Some("child"))
            .contains("registered")
    );
    h.routes(&[("child", "a"), ("main", "repo")]);
    fs::write(
        a.join("x.test.mjs"),
        "import test from 'node:test';test('CHILD',()=>{throw Error('CHILD_FAIL')});",
    )
    .unwrap();
    let result = repo
        .cli()
        .current_dir(&a)
        .args(["status", "--wait", "10000", "x.test.mjs"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let b = h.linked("b");
    h.hook(&b, "subagent-start", Some("other"));
    h.hook(parent, "subagent-start", Some("shared"));
    let told = h.hook(parent, "tool", Some("child"));
    assert!(told.contains("CHILD_FAIL"), "{told}");
    assert!(!h.hook(parent, "tool", Some("child")).contains("CHILD_FAIL"));
    assert!(!h.hook(&a, "tool", None).contains("CHILD_FAIL"));
    for id in ["other", "shared"] {
        assert!(!h.hook(&a, "tool", Some(id)).contains("CHILD_FAIL"));
    }
    h.routes(&[
        ("child", "a"),
        ("main", "repo"),
        ("other", "b"),
        ("shared", "repo"),
    ]);
    h.hook(&b, "subagent-stop", Some("child"));
    h.routes(&[("main", "repo"), ("other", "b"), ("shared", "repo")]);
    h.hook(parent, "subagent-stop", Some("other"));
    h.hook(parent, "subagent-stop", Some("shared"));
    h.routes(&[("main", "repo")]);

    // Without a start, inherit the parent even from a sibling cwd.
    assert!(!h.hook(&a, "tool", Some("implicit")).contains("CHILD_FAIL"));
    h.routes(&[("implicit", "repo"), ("main", "repo")]);
    h.hook(&b, "subagent-stop", Some("implicit"));
    // Resume rebinds. Compact and the next tool do not.
    assert!(h.hook(&a, "resume", None).contains("CHILD_FAIL"));
    assert!(!h.hook(parent, "compact", None).contains("CHILD_FAIL"));
    assert!(!h.hook(parent, "tool", None).contains("CHILD_FAIL"));
    h.routes(&[("main", "a")]);
    h.hook(parent, "session-end", None);
    h.routes(&[]);
}

#[test]
fn codex_child_hears_its_own_failure_once() {
    isolated("codex");
}

#[test]
fn claude_child_hears_its_own_failure_once() {
    isolated("claude-code");
}

#[test]
fn a_removed_child_is_not_registered_in_the_parent_or_recreated_on_stop() {
    for harness in ["codex", "claude-code"] {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let h = Host {
            repo: &repo,
            harness,
        };
        let parent = &repo.root;
        h.start(parent);
        h.hook(parent, "session-start", None);
        let gone = h.linked("gone");
        h.hook(&gone, "subagent-start", Some("lost"));
        h.routes(&[("lost", "gone"), ("main", "repo")]);
        assert!(
            repo.cli()
                .current_dir(&gone)
                .arg("stop")
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(
            repo.command("git")
                .args(["worktree", "remove", "--force"])
                .arg(&gone)
                .status()
                .unwrap()
                .success()
        );
        assert!(h.hook(parent, "subagent-stop", Some("lost")).is_empty());
        assert!(!gone.exists());
        // As in stable, SessionEnd sweeps consumers even for deleted roots.
        h.hook(parent, "session-end", None);
        h.routes(&[]);
    }
}

#[test]
fn an_unregistered_child_stop_does_not_create_the_store() {
    for harness in ["codex", "claude-code"] {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let h = Host {
            repo: &repo,
            harness,
        };
        assert!(
            h.hook(&repo.root, "subagent-stop", Some("child"))
                .is_empty()
        );
        assert!(!repo.root.join(".git/squeal/store.sqlite").exists());
    }
}

#[test]
fn codex_start_names_the_executable_without_a_plugin_environment() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let h = Host {
        repo: &repo,
        harness: "codex",
    };
    h.start(&repo.root);
    let said = h.hook(&repo.root, "session-start", None);
    assert!(said.contains(env!("CARGO_BIN_EXE_squeal")), "{said}");
}
