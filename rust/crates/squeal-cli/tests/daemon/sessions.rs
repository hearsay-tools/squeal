use super::{Repo, Request, call, seed};
use squeal_json::{Value, object, parse, to_string};
use std::{fs, io::Write, process::Stdio};

impl Repo {
    pub(super) fn hook_output(
        &self,
        h: &str,
        session: &str,
        name: &str,
        event: &str,
        env: &[(&str, &str)],
    ) -> std::process::Output {
        let child = self.hook_child(h, session, name, event, env);
        child.wait_with_output().unwrap()
    }

    /// As the registration after an install: a write to its output fails.
    pub(super) fn hook_unheard(
        &self,
        h: &str,
        session: &str,
        name: &str,
        event: &str,
        env: &[(&str, &str)],
    ) {
        let closed = fs::File::open("/dev/null").unwrap();
        let mut child = self.hook_to(closed.into(), [h, session, name, event], env);
        assert!(child.wait().unwrap().success(), "{h}/{session}/{name}");
    }

    pub(super) fn hook_child(
        &self,
        h: &str,
        session: &str,
        name: &str,
        event: &str,
        env: &[(&str, &str)],
    ) -> std::process::Child {
        self.hook_to(Stdio::piped(), [h, session, name, event], env)
    }

    fn hook_to(
        &self,
        out: Stdio,
        [h, session, name, event]: [&str; 4],
        env: &[(&str, &str)],
    ) -> std::process::Child {
        let payload = if h == "antigravity" {
            squeal_json::object! {
                "cwd" => ".",
                "conversationId" => session,
                "hookEventName" => event,
            }
        } else {
            squeal_json::object! {
                "cwd" => ".",
                "session_id" => session,
                "hook_event_name" => event,
                "source" => "startup",
            }
        };
        let mut command = self.cli();
        if h == "claude-code" {
            command
                .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
                .env("SQUEAL_WAITER_TIMEOUT_MS", "50");
        }
        let mut child = command
            .args(["hook", h, name])
            .env("SQUEAL_HOOK_DEBUG", "1")
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(out)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(squeal_json::to_string(&payload).as_bytes())
            .unwrap();
        child
    }
}

#[test]
fn launcher_sessions_share_one_registration_but_validation_settings_must_match() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    // An explicitly keyed launcher variable is a validation input too.
    let path = repo.root.join("squeal.config.json");
    let Value::Object(mut config) = parse(&fs::read_to_string(&path).unwrap()).unwrap() else {
        unreachable!()
    };
    config.insert(
        "env",
        object! {"allowlist" => squeal_json::array!["NODE_ENV", "PLUGIN_DATA", "CODEX_PROJECT_INPUT", "MALLOC_ARENA_MAX", "NODE_COMPILE_CACHE"]},
    );
    fs::write(path, to_string(&Value::Object(config))).unwrap();

    let mut first = None;
    let mut check_registration = || {
        let (layout, owner) = repo.ready();
        let stats = call(&layout, &owner, Request::Stats);
        let roots = stats["roots"].as_array().unwrap();
        assert_eq!(roots.len(), 1, "{stats:?}");
        let registration = roots[0]["registration"].as_str().unwrap().to_owned();
        let current = (owner, registration);
        assert_eq!(first.get_or_insert_with(|| current.clone()), &current);
    };
    let thread = ("CODEX_THREAD_ID", "thread-a");
    let proxy = ("NODE_USE_ENV_PROXY", "0");
    for (harness, session, env) in [
        ("codex", "a", &[thread, proxy][..]),
        ("codex", "b", &[("CODEX_THREAD_ID", "thread-b"), proxy]),
        (
            "claude-code",
            "c",
            &[
                ("CLAUDE_CODE_SESSION_ID", "session-c"),
                ("CLAUDE_PID", "123"),
                ("CLAUDECODE", "1"),
                ("CLAUDE_PLUGIN_ROOT", "/plugin"),
                ("SQUEAL_CARRIED_NODE_USE_ENV_PROXY", "0"),
                ("SQUEAL_ARENA_CAP", "1"),
                ("MALLOC_ARENA_MAX", "2"),
                ("SQUEAL_OWN_COMPILE_CACHE", "1"),
                ("NODE_COMPILE_CACHE", "/cache"),
            ],
        ),
    ] {
        for (name, event) in [
            ("session-start", "SessionStart"),
            ("post-tool-use", "PostToolUse"),
            ("stop", "Stop"),
        ] {
            let output = repo.hook_output(harness, session, name, event, env);
            assert!(
                output.status.success() && output.stderr.is_empty(),
                "{harness}/{session}/{name}: {output:?}"
            );
            if name == "session-start" {
                assert!(
                    String::from_utf8_lossy(&output.stdout)
                        .contains("SQUEAL · registered at revision"),
                    "{output:?}"
                );
            }
            check_registration();
        }
    }
    for changed in [
        ("CI", "true"),
        ("NODE_ENV", "production"),
        ("CODEX_PROJECT_INPUT", "changed"),
        ("MALLOC_ARENA_MAX", "2"),
        ("PLUGIN_DATA", "/other"),
        ("NODE_COMPILE_CACHE", "/cache"),
    ] {
        // Each session hears once which variable it is, and no value. A start
        // that could not print it has not told it.
        let env = [thread, proxy, changed];
        let hook = |name, event| repo.hook_output("codex", changed.0, name, event, &env);
        repo.hook_unheard("codex", changed.0, "session-start", "SessionStart", &env);
        let refused = hook("session-start", "SessionStart");
        let said = String::from_utf8_lossy(&refused.stdout);
        let line = format!(
            "SQUEAL · No results in this session: `{}` differs here",
            changed.0
        );
        assert!(
            refused.status.success() && said.contains(&line) && !said.contains("production"),
            "{changed:?}: {refused:?}"
        );
        for (name, event) in [
            ("session-start", "SessionStart"),
            ("post-tool-use", "PostToolUse"),
            ("stop", "Stop"),
        ] {
            let again = hook(name, event);
            assert!(
                again.status.success() && again.stdout.is_empty(),
                "{changed:?}/{name}: {again:?}"
            );
        }
        check_registration();
    }
    // A refusal must not poison the session or replace the engine.
    let admitted = repo.hook_output(
        "codex",
        "d",
        "session-start",
        "SessionStart",
        &[
            thread,
            proxy,
            ("CODEX_MANAGED_BY_NPM", "1"),
            ("CODEX_MANAGED_PACKAGE_ROOT", "/package"),
            ("PLUGIN_ROOT", "/runtime"),
            ("SQUEAL_ADAPTER_ROOT", "/adapter"),
        ],
    );
    assert!(
        admitted.status.success()
            && admitted.stderr.is_empty()
            && String::from_utf8_lossy(&admitted.stdout)
                .contains("SQUEAL · registered at revision"),
        "{admitted:?}"
    );
    check_registration();
}

#[test]
fn setup_and_agent_can_have_different_launch_environments() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let setup = repo
        .cli()
        .env("HSQ_PROJECT_ROOT", "/project")
        .arg("start")
        .output()
        .unwrap();
    assert!(setup.status.success(), "{setup:?}");
    let (layout, owner) = repo.ready();
    let stats = || call(&layout, &owner, Request::Stats);
    let before = stats();
    for harness in ["claude-code", "antigravity", "codex"] {
        let env = [("HSQ_HANDOFF_FILE", "fixture"), ("HSQ_TASK_ID", harness)];
        let start = repo.hook_output(harness, harness, "session-start", "SessionStart", &env);
        assert!(
            start.status.success()
                && String::from_utf8_lossy(&start.stdout).contains("SQUEAL · registered"),
            "{harness}: {start:?}"
        );
        let stop = repo.hook_output(harness, harness, "stop", "Stop", &env);
        assert!(
            stop.status.success() && stop.stderr.is_empty(),
            "{harness}: {stop:?}"
        );
        assert_eq!(
            before["roots"][0]["registration"],
            stats()["roots"][0]["registration"]
        );
    }
}
