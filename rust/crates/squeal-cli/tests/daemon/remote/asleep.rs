//! 032-759. A pass on a remote that went to sleep is not a dormant listing.
use super::*;

fn project(mixed: bool) -> Repo {
    let repo = Repo::new();
    let python = repo
        .command("python3")
        .args(["-c", "import pytest,sys; print(sys.executable)"])
        .output()
        .unwrap();
    assert!(python.status.success(), "{python:?}");
    let python = std::str::from_utf8(&python.stdout).unwrap().trim();
    let config = object! {
        "pytest"=>array![object!{"name"=>"py","python"=>python,"include"=>array!["test_sample.py"]}],
        "coverage"=>object!{"enabled"=>false},"baseline"=>object!{"onStart"=>"lookup-only"}
    };
    fs::write(repo.root.join("squeal.config.json"), to_string(&config)).unwrap();
    fs::write(
        repo.root.join("test_sample.py"),
        "def test_sample(): assert True\n",
    )
    .unwrap();
    if mixed {
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
        fs::write(repo.root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(
            repo.root.join("vitest.config.mjs"),
            "export default {test:{include:['a.test.mjs']}};",
        )
        .unwrap();
        fs::write(
            repo.root.join("a.test.mjs"),
            "import {it} from 'vitest';it('ok',()=>{});",
        )
        .unwrap();
        fs::create_dir(repo.root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(
            modules.join("vitest").canonicalize().unwrap(),
            repo.root.join("node_modules/vitest"),
        )
        .unwrap();
    }
    commit(&repo, ".");
    let path = configure(&repo.root, &repo.runtime, "remote");
    let acquire = r#"echo wake >> "$HOME/wakes"; echo '{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}'"#;
    let remote = object! {
        "provider"=>"command", "providerConfig"=>object!{
            "acquire"=>array!["/bin/sh","-c",acquire],"wake"=>array!["/bin/sh","-c","echo resume >> \"$HOME/wakes\""],
            "sleep"=>array!["/bin/sh","-c","touch \"$HOME/asleep\""]
        },
        "runners"=>array!["pytest"], "lanes"=>"all", "planning"=>"remote", "environmentMode"=>"remote-key",
        "whenLost"=>"not-run", "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>remote}};
    fs::write(
        repo.runtime.join(".config/squeal/pools.json"),
        to_string(&settings),
    )
    .unwrap();
    let start = repo.cli().env("PATH", path).arg("start").output().unwrap();
    assert!(start.status.success(), "{start:?}");
    let run = repo
        .cli()
        .args(["run", "tests", "--wait", "30000"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(
        snapshot(&repo)["testFileCounts"]["current"].as_i64(),
        Some(if mixed { 2 } else { 1 }),
        "{run:?}"
    );
    repo
}

fn turns(mixed: bool) {
    let repo = project(mixed);
    let hook = |name, event| repo.hook("codex", name, event);
    assert!(hook("session-start", "SessionStart").contains("registered"));
    let wakes = || {
        fs::read_to_string(repo.runtime.join("wakes"))
            .unwrap()
            .lines()
            .count()
    };
    let before = wakes();
    assert!(before > 0);
    let sleep = repo.cli().args(["pools", "sleep"]).output().unwrap();
    assert!(
        sleep.status.success() && repo.runtime.join("asleep").exists(),
        "{sleep:?}"
    );
    for _ in 0..3 {
        for (name, event) in [
            ("user-prompt-submit", "UserPromptSubmit"),
            ("post-tool-use", "PostToolUse"),
            ("stop", "Stop"),
        ] {
            let text = repo.hook_output("codex", "codex", name, event, &[]);
            std::thread::sleep(Duration::from_millis(250));
            assert_eq!(wakes(), before, "{name}: {text:?}");
            assert!(
                text.status.success() && text.stderr.is_empty() && text.stdout.is_empty(),
                "{name}: {text:?}"
            );
        }
    }
    fs::write(
        repo.root.join("test_sample.py"),
        "def test_sample(): assert False, 'broken-after-sleep'\n",
    )
    .unwrap();
    let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0)",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    {
        assert!(
            Instant::now() < until,
            "no automatic failure, wakes: {}",
            wakes()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(wakes(), before + 1);
    let text = hook("stop", "Stop");
    assert!(
        text.contains("FAIL") && text.contains("broken-after-sleep"),
        "{text}"
    );
    assert!(!hook("stop", "Stop").contains("broken-after-sleep"));
}

#[test]
#[ignore = "requires python3 with pytest and Node"]
fn idle_pytest() {
    turns(false);
}

#[test]
#[ignore = "requires python3 with pytest, Node and installed Vitest"]
fn idle_pytest_with_vitest() {
    turns(true);
}
