use super::*;
use squeal_json::{Value, array, object, to_string};
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, symlink},
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");

fn hook(root: &Path, settings: &Path, name: &str, payload: Value) -> String {
    let mut cmd = Command::new(DEV);
    cmd.current_dir(root)
        .env_clear()
        .env("HOME", root.parent().unwrap())
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args(["hook", "--scratch"])
        .arg(settings)
        .args(["claude-code", name]);
    let (exit, text) = fixture::run(&mut cmd, &to_string(&payload));
    assert_eq!(exit, 0);
    text
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn think_pauses_keep_vitest_warm_and_deliver_both_transitions() {
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    let base = path.parent().unwrap();
    let home = base.to_str().unwrap();
    let sessions = base.join("sessions");
    fs::DirBuilder::new().mode(0o700).create(&sessions).unwrap();
    fs::create_dir(path.join("node_modules")).unwrap();
    symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        path.join("node_modules/vitest"),
    )
    .unwrap();
    fs::write(path.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(path.join("package.json"), r#"{"type":"module"}"#).unwrap();
    fs::write(path.join("squeal.config.json"),r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"complexity":{"enabled":false}}"#).unwrap();
    fs::write(path.join("x.test.mjs"),"import {it} from 'vitest';import ok from './helper.mjs';it('linked',()=>{if(!ok) throw Error('bad')});").unwrap();
    let helper = path.join("helper.mjs");
    fs::write(&helper, "export default true;").unwrap();
    let d = Daemon::init(&path);
    let node = std::env::var("SQUEAL_NODE").unwrap();
    let bin = format!(
        "{}:/usr/bin:/bin",
        Path::new(&node).parent().unwrap().display()
    );
    let bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    );
    let entry = object! {
        "anchor"=>root, "root"=>root, "home"=>home, "git"=>"/usr/bin/git",
        "node"=>&node, "bundle"=>bundle,
        "env"=>object!{"PATH"=>&bin,"HOME"=>home,"GIT_NO_REPLACE_OBJECTS"=>"1"}
    };
    let facts = object! {
        "version"=>squeal_daemon::VERSION, "cwd"=>root, "sessions"=>sessions.to_str().unwrap(),
        "dev"=>DEV, "command"=>"squeal", "skill"=>Value::Null,
        "process"=>array![i64::from(std::process::id())],
        "env"=>object!{"CLAUDE_CODE_SESSION_ATTENDED"=>"1"}, "roots"=>array![entry]
    };
    let mut file = tempfile::NamedTempFile::new_in(base).unwrap();
    file.write_all(to_string(&facts).as_bytes()).unwrap();
    let reg = client(
        &path,
        "register",
        &[&d.server, root, home, "/usr/bin/git", &node, bundle],
        &format!("PATH={bin}\0HOME={home}\0GIT_NO_REPLACE_OBJECTS=1\0"),
    );
    let id = reg["registration"].as_str().unwrap();
    let status = || d.call("status", &[root, id, "files"]);
    let settled = |rev: i64| {
        wait(|| {
            let s = status();
            s["observation"]["revision"] == rev && s["files"][0]["current"].as_bool() == Some(true)
        })
    };
    settled(0);
    let pid = status()["hostPids"][0].as_i64().unwrap();
    let start = hook(
        &path,
        file.path(),
        "session-start",
        object! {
            "session_id" => "warm",
            "hook_event_name" => "SessionStart",
            "cwd" => root,
            "source" => "startup",
        },
    );
    assert!(start.contains("registered"), "{start}");
    for (rev, body, transition) in [
        (1, "export default false;", "PASS -> FAIL"),
        (2, "export default true; // fixed", "FAIL -> PASS"),
    ] {
        fs::write(&helper, body).unwrap();
        settled(rev);
        std::thread::sleep(Duration::from_secs(4));
        let s = status();
        assert_eq!(s["observation"]["quiet"].as_bool(), Some(false));
        assert_eq!(s["hostPids"][0], pid);
        let now = Instant::now();
        let text = hook(
            &path,
            file.path(),
            "post-tool-batch",
            object! {
                "session_id" => "warm",
                "hook_event_name" => "PostToolBatch",
                "cwd" => root,
                "tool_calls" => array![object! {"tool_name" => "Edit"}],
            },
        );
        let elapsed = now.elapsed();
        eprintln!("{transition}: {elapsed:?}");
        assert!(
            elapsed < Duration::from_secs(2) && text.contains(transition),
            "{elapsed:?} {text}"
        );
        assert_eq!(status()["hostPids"][0], pid);
    }
    d.shutdown();
}
