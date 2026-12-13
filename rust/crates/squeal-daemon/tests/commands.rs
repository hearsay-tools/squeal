use squeal_daemon::{commands::Source, scratch::Scratch};
use squeal_hooks::{Event, Harness, before::Plan};
use squeal_json::{Value, parse};
use squeal_text::views::TestFileRef;
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .current_dir(&root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    fs::create_dir_all(root.join("svc/.venv")).unwrap();
    fs::create_dir(root.join("web")).unwrap();
    for (name, contents) in [
        (
            "squeal.config.json",
            r#"{"testCommand":{"denyWhenCurrent":true},"nodeTest":[{"name":"unit","argv":["--import","tsx"],"include":["*.js"]}],"pytest":[{"name":"svc","cwd":"svc","args":["-p","plug"],"include":["*.py"]}],"jest":[{"name":"web","config":"web/jest.config.ts"}]}"#,
        ),
        (
            "package.json",
            r#"{"scripts":{"test":"npx vitest run","fast":"vitest run math","bad":"vitest run","prebad":"echo","both":"vitest run && test"}}"#,
        ),
        ("web/package.json", r#"{"scripts":{"test":"jest --ci"}}"#),
        ("web/jest.config.ts", "throw Error('not loaded')"),
        ("svc/.venv/pyvenv.cfg", ""),
    ] {
        fs::write(root.join(name), contents).unwrap();
    }
    (tmp, scratch)
}
fn env(root: &Path, node: Option<PathBuf>, locale: &str) -> WorktreeEnv {
    let root = root.canonicalize().unwrap();
    WorktreeEnv::new(
        root.clone(),
        root.clone(),
        root,
        "/usr/bin/git".into(),
        node,
        [
            ("LANG".into(), locale.into()),
            ("NODE_OPTIONS".into(), "--require=./forbidden.cjs".into()),
        ]
        .into(),
    )
    .unwrap()
}
fn event(cwd: &str, s: &str) -> Event {
    Event::Before {
        tool: "Bash".into(),
        command: Some(s.into()),
        cwd: cwd.into(),
    }
}
fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
fn files() -> Vec<TestFileRef> {
    let header = parse(GOLDEN.lines().next().unwrap()).unwrap();
    header["listing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| TestFileRef::decode(r, "file").unwrap())
        .collect()
}
const GOLDEN: &str = include_str!("../../../../test/contracts/hooks-before/vectors.jsonl");
#[test]
fn explicit_pytest_without_node_or_shell() {
    let (tmp, _scratch) = fixture();
    let env = env(tmp.path(), None, "tr_TR");
    let files = files();
    for (s, yes) in [
        ("pytest -p plug test_b.py::test", true),
        (".venv/bin/python -m pytest -p plug test_b.py", true),
        ("pytest -p plug", false),
        ("pytest -p plug .", false),
        ("pytest -p plug test_b.py; touch ran", false),
        ("pytest -p plug $(touch ran)", false),
    ] {
        let event = event("svc", s);
        let src = Source::read(&env, env.root(), Harness::ClaudeCode, &event).unwrap();
        assert_eq!(
            src.select(&files, None, end())
                .map(|s| s.indices().to_vec()),
            yes.then(|| vec![6])
        );
    }
    assert!(!tmp.path().join("svc/ran").exists());
}

#[test]
#[ignore = "requires explicit SQUEAL_NODE"]
fn ts_selections_with_real_session_matchers() {
    let (tmp, _scratch) = fixture();
    let program = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let environment = env(tmp.path(), Some(program.clone()), "en_US.UTF-8");
    let root = environment.root();
    let files = files();
    let mut count = 0;
    for row in GOLDEN
        .lines()
        .map(|line| parse(line).unwrap())
        .filter(|r| !r["here"].is_null())
    {
        count += 1;
        let cwd = match row["here"].as_str().unwrap() {
            "root" => ".",
            here => here,
        };
        let text = row["text"]
            .as_str()
            .unwrap()
            .replace("/repo/", &format!("{}/", root.display()));
        let event = event(cwd, &text);
        let src = Source::read(&environment, root, Harness::ClaudeCode, &event).unwrap();
        assert_eq!(
            src.plan(|p| Some(matches!(p, Plan::Test { .. }))),
            Some(!row["command"].is_null()),
            "grammar {count}"
        );
        let selection = src.select(&files, row["omitted"].as_i64().map(|n| n as usize), end());
        assert_eq!(
            selection
                .map(|s| Value::from(s.indices().iter().map(|&v| v as i64).collect::<Vec<_>>()))
                .unwrap_or(Value::Null),
            row["selected"],
            "selection {count}"
        );
    }
    assert_eq!(count, 94);
    let event = event(".", "vitest run i.");
    let files = [TestFileRef {
        project: "".into(),
        path: "İ.ts".into(),
    }];
    for (locale, matches) in [("tr_TR.UTF-8", true), ("en_US.UTF-8", false)] {
        let env = env(root, Some(program.clone()), locale);
        let src = Source::read(&env, root, Harness::ClaudeCode, &event).unwrap();
        assert_eq!(src.select(&files, Some(0), end()).is_some(), matches);
    }
}

#[path = "commands/evidence.rs"]
mod evidence;
#[path = "results/fixture.rs"]
#[allow(dead_code)]
mod results_fixture;

#[test]
fn unverified_matcher_and_deadline_do_not_supply_answers() {
    let (tmp, _scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let fake = root.join("not-node");
    fs::write(
        &fake,
        "#!/bin/sh\ntouch_arg=started; : > \"$touch_arg\"; printf '[\"i.ts\",\"i\",\"i\"]'\n",
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let env = env(&root, Some(fake.clone()), "en");
    let files = [TestFileRef {
        project: "".into(),
        path: "I.ts".into(),
    }];
    let call = event(".", "vitest run i");
    let src = Source::read(&env, &root, Harness::ClaudeCode, &call).unwrap();
    assert!(src.select(&files, Some(0), Instant::now()).is_none());
    assert!(src.select(&files, None, end()).is_none());
    assert!(src.select(&files, Some(1), end()).is_none());
    assert!(
        src.select(&vec![files[0].clone(); 2049], Some(0), end())
            .is_none()
    );
    let plain = event(".", "vitest run");
    assert!(
        Source::read(&env, &root, Harness::ClaudeCode, &plain)
            .unwrap()
            .select(&files, Some(0), end())
            .is_some()
    );
    assert!(!root.join("started").exists());
    assert!(src.select(&files, Some(0), end()).is_none());
    assert!(root.join("started").exists());
    fs::write(&fake, "#!/bin/sh\nexec /bin/sleep 10\n").unwrap();
    let start = Instant::now();
    assert!(
        src.select(&files, Some(0), start + Duration::from_millis(100))
            .is_none()
    );
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn real_cwd_ambiguous_jest_and_project_scripts_are_not_executed() {
    let (tmp, _scratch) = fixture();
    let env = env(tmp.path(), None, "en");
    let root = env.root();
    std::os::unix::fs::symlink("web", root.join("link")).unwrap();
    let recognized = |cwd: &str, command: &str| {
        let event = event(cwd, command);
        Source::read(&env, &root.join("svc"), Harness::ClaudeCode, &event)
            .and_then(|s| s.plan(|p| Some(matches!(p, Plan::Test { .. }))))
            .unwrap_or(false)
    };
    assert!(!recognized(
        "..",
        &format!("vitest run {}", "x".repeat(128 * 1024))
    ));
    assert!(recognized("../link", "jest src/a.ts"));
    assert!(recognized("../link", "npm test"));
    assert!(!recognized("..", "jest src/a.ts"));
    assert!(!recognized("../..", "vitest run"));
    fs::write(root.join("web/jest.config.cjs"), "").unwrap();
    assert!(!recognized("../link", "jest src/a.ts"));
    fs::write(
        root.join("package.json"),
        r#"{"scripts":{"test":"vitest run; touch ran"}}"#,
    )
    .unwrap();
    assert!(!recognized("..", "npm test"));
    assert!(!root.join("ran").exists());
}
