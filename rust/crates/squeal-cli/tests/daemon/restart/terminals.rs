//! 032-986: after an ordinary `squeal stop`, a session of another terminal hears
//! what the first one hears. Two terminals never have the same environment, and
//! `codex exec` changes it at every run. The second session had no answer at all:
//! no start text, and no word about its own failing edit.
use super::*;

/// Differs in every terminal, and in no test's result.
const TAB: &str = "TERM_SESSION_ID";
const HARNESSES: [&str; 2] = ["claude-code", "codex"];

#[derive(Clone, Copy)]
struct Terminal<'a> {
    repo: &'a Repo,
    harness: &'a str,
    session: &'a str,
    env: &'a [(&'a str, &'a str)],
}

impl Terminal<'_> {
    fn hook(self, name: &str, event: &str, extra: Value) -> Output {
        let mut payload = object! {
            "cwd" => ".",
            "session_id" => self.session,
            "hook_event_name" => event,
            "source" => "startup",
            "prompt" => "go"
        };
        if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
            for (k, v) in e.iter() {
                p.insert(k.clone(), v.clone());
            }
        }
        let mut child = self
            .repo
            .cli()
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .env("SQUEAL_HOOK_DEBUG", "1")
            .envs(self.env.iter().copied())
            .args(["hook", self.harness, name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(to_string(&payload).as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{name}: {output:?}");
        output
    }

    fn start(self) -> Output {
        self.hook("session-start", "SessionStart", object! {})
    }

    fn prompt(self) -> Output {
        self.hook("user-prompt-submit", "UserPromptSubmit", object! {})
    }

    /// The tool hook after an edit or any other call.
    fn tool(self, agent: Option<&str>) -> Output {
        let mut extra =
            object! {"tool_name" => "Edit", "tool_calls" => vec![object! {"tool_name" => "Edit"}]};
        if let (Some(id), Value::Object(e)) = (agent, &mut extra) {
            e.insert("agent_id", id);
            e.insert("agent_type", "general");
        }
        match self.harness {
            "codex" => self.hook("post-tool-use", "PostToolUse", extra),
            _ => self.hook("post-tool-batch", "PostToolBatch", extra),
        }
    }

    /// The first hook of a subagent that says something. Claude Code has none at its start.
    fn child(self) -> Output {
        if self.harness == "codex" {
            let who = object! {"agent_id" => "child", "agent_type" => "general"};
            return self.hook("subagent-start", "SubagentStart", who);
        }
        self.tool(Some("child"))
    }

    /// A start can be left without an answer: a slow machine gives it no time, or
    /// another session of the worktree starts at that moment. Its next hook says it.
    fn hears(self) -> String {
        let by = Instant::now() + Duration::from_secs(20);
        let mut out = self.start();
        while !stopped(&String::from_utf8_lossy(&out.stdout)) && Instant::now() < by {
            assert!(!differs(&out, ""), "{}: {out:?}", self.session);
            out = self.prompt();
        }
        let said = text(&out);
        assert!(stopped(&said), "{}/{}: {out:?}", self.harness, self.session);
        said
    }
}

fn stopped(said: &str) -> bool {
    said.contains("stopped by request") && said.contains("squeal start")
}

/// A start that this variable keeps out.
fn differs(out: &Output, name: &str) -> bool {
    let said = String::from_utf8_lossy(&out.stdout);
    said.contains(&format!("SQUEAL · No results in this session: `{name}"))
}

fn stopped_repo() -> Fixture {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    stop(&repo, &[]);
    repo
}

/// Each terminal once, the main session and a subagent, and then the edit of the second.
fn second_terminal(harness: &str) {
    let repo = stopped_repo();
    let at = |session, env| Terminal {
        repo: &repo,
        harness,
        session,
        env,
    };
    let (a, b) = (at("a", &[(TAB, "1")]), at("b", &[(TAB, "2")]));
    assert_eq!(a.hears(), b.hears());
    let (first, second) = (text(&a.child()), text(&b.child()));
    assert!(!first.is_empty());
    assert_eq!(first, second, "a subagent of each");
    for t in [a, b] {
        assert_eq!(text(&t.prompt()), "", "{} told twice", t.session);
    }
    for other in HARNESSES {
        let t = Terminal {
            harness: other,
            ..at(other, &[(TAB, "3")])
        };
        t.hears();
    }

    assert!(!registered(&repo));
    fs::write(repo.root.join("x.test.mjs"), FAILING).unwrap();
    let mut told = 0;
    let mut said = vec![];
    until("the failure of the second terminal's edit", &repo, || {
        let out = b.tool(None);
        told += text(&out).matches("intentional").count();
        said.push(out);
        told > 0
    });
    assert!(registered(&repo));
    told += text(&b.tool(None)).matches("intentional").count();
    assert_eq!(told, 1, "{said:?}");
}

#[test]
fn claude_code_in_a_second_terminal_hears_the_stop_and_its_failing_edit() {
    second_terminal("claude-code");
}

#[test]
fn codex_in_a_second_terminal_hears_the_stop_and_its_failing_edit() {
    second_terminal("codex");
}

/// The first session after each start of the daemon sets what the next ones are compared with.
#[test]
fn a_new_daemon_tells_both_terminals_too_also_when_they_start_together() {
    let repo = stopped_repo();
    let (one, two) = ([(TAB, "1")], [(TAB, "2")]);
    for round in 0..4 {
        let names = [0, 1].map(|i| format!("{round}-{i}"));
        let [a, b] = [(0, &one), (1, &two)].map(|(i, env)| Terminal {
            repo: &repo,
            harness: HARNESSES[(round / 2 + i) % 2],
            session: &names[i],
            env,
        });
        if round % 2 == 0 {
            b.hears();
            a.hears();
        } else {
            thread::scope(|s| {
                let calls = [a, b].map(|t| s.spawn(move || t.hears()));
                for call in calls {
                    call.join().unwrap();
                }
            });
        }
        repo.shutdown();
        until("the daemon's end", &repo, || !serving(&repo));
    }
}

/// As with a daemon that validates: what a result depends on must be the same.
#[test]
fn a_variable_that_changes_results_still_counts_while_stopped() {
    let repo = repo(None, ORIGINAL);
    let path = repo.root.join("squeal.config.json");
    let Value::Object(mut config) = parse(&fs::read_to_string(&path).unwrap()).unwrap() else {
        unreachable!()
    };
    config.insert(
        "env",
        object! {"allowlist" => squeal_json::array!["FLAVOR"]},
    );
    fs::write(&path, to_string(&Value::Object(config))).unwrap();
    register(&repo);
    saved(&repo);
    stop(&repo, &[]);
    let at = |harness, session, env| Terminal {
        repo: &repo,
        harness,
        session,
        env,
    };
    at("claude-code", "a", &[(TAB, "1"), ("FLAVOR", "sweet")]).hears();
    for harness in HARNESSES {
        for (session, name, env) in [
            ("sour", "FLAVOR", &[(TAB, "2"), ("FLAVOR", "sour")][..]),
            ("none", "FLAVOR", &[(TAB, "2")]),
            (
                "ci",
                "CI",
                &[(TAB, "2"), ("FLAVOR", "sweet"), ("CI", "true")],
            ),
        ] {
            let session = format!("{harness}-{session}");
            let sour = Terminal {
                repo: &repo,
                harness,
                session: &session,
                env,
            };
            let out = sour.start();
            assert!(differs(&out, name), "{env:?}: {out:?}");
        }
        // The refusal leaves nothing behind.
        at(harness, harness, &[(TAB, "2"), ("FLAVOR", "sweet")]).hears();
    }
}
